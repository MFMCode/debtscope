# Diseño: fase 3

Los nombres de nodo de este documento se han comprobado contra las gramáticas fijadas (propuesta, tabla de versiones) con un programa de prueba descartado. La prueba de la tabla (F3-SC-23) los vuelve a comprobar en cada ejecución.

## 1. Estructura de crates

| Crate | Paquete | Contenido nuevo | Dependencias |
|---|---|---|---|
| `crates/core` | `debtscope-core` | `complexity`: tipos del resultado y su agregación (valor, peor función, `top`), `ApproxReason`; `FileMetrics.complexity`; resumen y `top_functions`; `build_history` lee la complejidad | **sin cambios** (`serde`, `thiserror`, `unicode-normalization`). `tree-sitter` NO entra en `core` (lo vigila `rnf_05`) |
| `crates/structure` (nuevo) | `debtscope-structure` | Motor, formato de tabla, tablas por lenguaje, asignación extensión → gramática | `debtscope-core`, `tree-sitter` y una gramática opcional por *feature* |
| `crates/scan` | `debtscope-scan` | `process_file` llama al motor y guarda el resultado en `FileOutcome::Analyzed` | `debtscope-structure` |
| `crates/report` | `debtscope-report` | Esquema 3 en JSON; línea de porcentaje y tabla de funciones en la terminal | sin cambios |
| `crates/cli` | `debtscope-cli` | Reenvía las *features* de gramática; sin opciones nuevas | `debtscope-structure` (solo *features*) |

El motor no depende de `scan` ni de `report`: recibe un `&str` y una ruta, y devuelve un valor. `core` define el resultado (lo necesitan `report` y `build_history`); `structure` lo construye.

*Features* de `debtscope-structure`: `rust`, `python`, `typescript`, `javascript`, `java`, `kotlin`, `swift`. `typescript` incluye TypeScript y TSX (un solo paquete). Todas están en `default`. El enum `Grammar` y las **tablas son datos siempre compilados** (pesan unos kilobytes); lo que depende de la *feature* es solo la función que devuelve el `tree_sitter::Language`. Así un archivo `.py` con la *feature* desactivada se distingue de un `.sh` sin gramática (`feature_disabled` frente a `no_grammar`).

Tamaño que añade cada gramática (macOS arm64, `release` con `lto = "thin"` y `strip`; base con solo `tree-sitter`: 0,34 MB):

| Gramática | Binario de prueba | Añade |
|---|---|---|
| Rust | 1,55 MB | 1,21 MB |
| Python | 0,87 MB | 0,53 MB |
| TypeScript + TSX | 3,30 MB | 2,96 MB |
| JavaScript | 0,84 MB | 0,50 MB |
| Java | 0,84 MB | 0,50 MB |
| Kotlin | 3,89 MB | 3,55 MB |
| Swift | 4,62 MB | 4,28 MB |
| Hito 3.1 (Rust, Python, TS/TSX, JS) | 5,30 MB | 4,96 MB |
| Todas | 13,39 MB | 13,05 MB |

Kotlin y Swift suman 7,8 de los 8,1 MB del hito 3.2. El tiempo de compilación en frío ronda los 8-10 s en cualquier configuración porque lo domina `tree-sitter` y los archivos C de las gramáticas se compilan en paralelo; el desglose por gramática (`cargo build --timings`) se registra en el ADR de cierre (T-20).

## 2. Tipos de `core` (`core::complexity`)

```rust
pub struct FunctionComplexity {
    pub name: String, pub line: u32, pub value: u64,
    pub lines: Option<u32>,   // REQ-12; None en <module>
    pub max_nesting: u64,     // REQ-12
}

/// Resultado del motor para un archivo. Lo que sale de `structure`.
pub struct FileStructure {
    pub value: u64,                     // suma de unidades, saturada
    pub functions: u32,                 // funciones de nivel superior (sin <module>)
    pub worst: Option<FunctionComplexity>, // None si value == 0
    pub top: Vec<FunctionComplexity>,   // las TOP_PER_FILE (20) mayores, ordenadas
    pub partial: bool,
}

pub enum ApproxReason { NoGrammar, FeatureDisabled, Timeout }

/// Lo que guarda `FileOutcome::Analyzed`.
pub enum Structure { Parsed(FileStructure), Unavailable(ApproxReason) }

/// Lo que se serializa en `files[].complexity`.
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileComplexity {
    Structural { value: u64, functions: u32, worst: Option<FunctionComplexity>, partial: bool },
    Approximate { value: u64, reason: ApproxReason },
}
```

- `FileStructure::from_units(units: impl IntoIterator<Item = Unit>, partial)` agrega: suma saturada; `worst` = mayor valor y, a igualdad, la primera por posición (las unidades llegan en orden de código y se compara con `>` estricto); `top` = las 20 mayores por (valor desc, línea asc, nombre asc), solo con valor mayor que 0; el orden total hace que el resultado no dependa del orden de entrada. Es lógica pura y se prueba sin `tree-sitter` (F3-SC-14).
- `top` acota la memoria: cada archivo aporta como máximo 20 funciones, suficientes para el `top_functions` global de 20. `<module>` es una unidad más: puede ser `worst` y puede aparecer en `top`; no cuenta en `functions`.
- `build_report` convierte `Structure` en `FileComplexity`: `Unavailable(r)` → `Approximate { value: counts.code, reason: r }`. El valor aproximado **se deriva de las líneas** en `core`, no lo calcula el motor. Los archivos de datos (`LanguageKind::Data`) no llevan `complexity`: `FileMetrics.complexity` es `Option` y vale `None` para ellos.
- `Report` gana `summary.complexity` (`structural_files`, `approximate_files`, `structural_percent` redondeado a 1 decimal, `partial_files`) y `top_functions` (selección de las 20 mayores entre los `top` de cada archivo, con ruta; orden valor desc, ruta asc, línea asc). Con 0 archivos de código, el porcentaje es `0.0`.
- `build_history` usa `Complexity::Structural(value)` si el archivo es `Structural` y `Complexity::Approximate(counts.code)` en otro caso. `score_files` y `Complexity` no cambian.
- `SCHEMA_VERSION` pasa a 3.

## 3. Motor (`structure::engine`)

### 3.1 API

```rust
pub struct Limits { pub per_file: Duration }            // 5 s en producción
pub fn analyze(path: &str, source: &str, limits: &Limits) -> Structure
```

`analyze` elige la gramática por extensión (sección 5), parsea, recorre y agrega. Nunca entra en pánico por el contenido. Devuelve `Unavailable(NoGrammar | FeatureDisabled)` sin parsear, o `Unavailable(Timeout)` si se agota el tiempo en el análisis o en el recorrido.

### 3.2 Tabla: formato

Una tabla por gramática, en datos (`&'static`), con **nombres de nodo**, nunca código:

```rust
pub struct Table {
    pub functions: &'static [FnRule],        // { kind, name: &[NameSource] }
    pub structural: &'static [StructRule],   // { kind, requires_field: Option<&str> }
    pub if_like: &'static [&'static str],    // estructurales que admiten else / else if
    pub hybrid: &'static [&'static str],     // else_clause, elif_clause, token `else`
    pub jumps: &'static [JumpRule],          // { kind, keywords, label: LabelRule }
    pub logical: &'static [&'static str],    // nodos binarios lógicos
    pub logical_ops: &'static [&'static str],// "&&", "||", "and", "or"
    pub transparent: &'static [&'static str],// paréntesis
    pub opaque: &'static [&'static str],     // no se recorren (token_tree de Rust)
}
pub enum NameSource { Field(&str), ParentField { parent: &str /*kind del padre*/, field: &str } } // se prueban en orden; sin ninguno: "<anonymous>"
pub enum LabelRule { Field(&str), ChildKind(&str) }
```

Al primer uso se **compila** (`OnceLock`) a un vector indexado por *kind id* (`Language::id_for_node_kind`; un mismo nombre puede existir como nodo con nombre y como *token* anónimo y se registran ambos): cada nodo del recorrido cuesta una indexación, no una comparación de cadenas. La compilación falla (y la prueba de F3-SC-23 con ella) si un nombre de la tabla no existe en la gramática o un campo no existe.

### 3.3 Algoritmo (iterativo, sin recursión)

Una pila explícita de marcos `(nodo, nivel, unidad, in_if, after_else)`; los hijos se apilan en orden inverso, de modo que se desapilan en orden de código. Las unidades se crean por tanto en orden de código.

Para cada marco, según el papel del nodo:

| Papel | Incremento | Nivel de los hijos |
|---|---|---|
| **Función** | Si `unidad = <module>`: abre una unidad nueva (nombre por la primera `NameSource` que dé un texto no vacío, acotado a 100 caracteres; línea de inicio) y los hijos van con nivel 0. Si no: función anidada, sin incremento | nivel + 1 |
| **Estructural** (con `requires_field`, solo si el nodo lo tiene) | `1 + nivel` | nivel + 1 |
| **Continuación de `else if`**: nodo `if_like` cuyo padre es `hybrid` o cuyo hermano anterior es un `hybrid` | `0`; su nivel efectivo es `nivel − 1` (el del `if` original) | el nivel del marco (efectivo + 1) |
| **Híbrido** con padre `if_like` | `1` | sin cambio (ya viene a nivel + 1 desde el `if`) |
| **Salto** con etiqueta | `1` | sin cambio |
| **Lógico** | `1 + cambios de operador` en la secuencia completa (abajo) | cada operando que no es lógico ni transparente se apila con el mismo nivel |
| **Opaco** | `0` | no se recorre |
| Cualquier otro | `0` | sin cambio |

Detalles:

- **Dos banderas en cada marco, sin pedir el padre al árbol.** `in_if` dice que el padre es un condicional (`if_like`) y `after_else` que el nodo es directamente la rama de un `else` (su padre es un híbrido que ya contó, o su hermano anterior lo es; los comentarios, que son *extras* de la gramática, no cuentan como hermano: `else /* nota */ if` sigue siendo un `else if`). Un híbrido solo suma si `in_if`: el `else` de un `for`, de un `try` o de un `guard` no cuenta porque su padre no es `if_like` (`guard` es solo estructural). Un condicional con `after_else` es un `else if`: no suma por su cuenta y conserva el nivel del `if` inicial. Esto cubre `else_clause` de Rust, TypeScript y Python, `elif_clause` de Python y el *token* `else` de Java, Kotlin y Swift.
- **Secuencias lógicas.** Al llegar a un nodo lógico (con un operador de `logical_ops`), se recorre su cadena en orden con una pila local: en cada nodo lógico, primero el hijo izquierdo, luego su operador y luego el derecho; los nodos `transparent` se atraviesan y todo lo demás es un operando que se apila en la pila principal (así una llamada, una negación o un `+` *cortan* la cadena y lo de dentro empieza otra). Las cadenas nunca se recorren dos veces: los nodos internos ya no se desapilan. Se cuenta 1 por el primer operador y 1 por cada cambio entre `&&` y `||`. Un nodo binario cuyo operador no está en `logical_ops` (`+`, `??`, `?:`) es un nodo cualquiera.
- **Saltos.** `JumpRule.keywords` (vacío = cualquiera) limita el nodo a los que empiezan por ese *token* (necesario en Swift, donde `return x` y `break x` comparten nodo) y `label` dice dónde está la etiqueta.
- **Acumulador.** `u64` con `saturating_add`; el nivel es `u64` con `saturating_add`. 20 000 `if` anidados dan 200 millones, lejos del tope, pero el contrato es no desbordar nunca.
- **Memoria.** La pila tiene como mucho un marco por nodo pendiente; con un archivo de 1 MiB (límite de la fase 1) son millones de nodos como máximo, no un riesgo.
- **Errores de sintaxis.** `root.has_error()` fija `partial`. Los nodos `ERROR` y `MISSING` no están en ninguna tabla y se recorren como cualquier otro nodo desconocido, así que lo que sí se entendió se cuenta.

### 3.4 Tiempo

Dos controles contra un mismo *deadline* (`Instant::now() + per_file`):
1. **Análisis:** `parse_with_options` con `ParseOptions::progress_callback`, que devuelve `ControlFlow::Break` al pasar el *deadline* (la API de `tree-sitter` 0.27; `set_timeout_micros` ya no existe).
2. **Recorrido:** cada 4096 marcos se comprueba el reloj.

**Límite conocido (W-08 del informe de verificación):** el control de progreso no se invoca durante la recuperación de errores del final del archivo, que en Swift con miles de niveles sin cerrar es un único paso largo y lineal en el tamaño; con el tamaño máximo por defecto (1 MiB) está acotado, no así con un `--max-file-size` mayor.

Si salta cualquiera, el resultado es `Unavailable(Timeout)` y se descarta lo calculado. `Limits` entra por parámetro para poder probarlo con 0 ms sin depender de un archivo lento.

`Parser` se crea por archivo (no es `Sync`, y rayon reparte archivos entre hilos). Si T-22 muestra que cuesta, se pasa a un `thread_local!` por gramática; el resultado no cambia.

## 4. Tablas por lenguaje (hito 3.1)

Los nombres están comprobados en las gramáticas. Los campos y detalles que dependen del código real se fijan con el corpus de cada tarea; si un valor de esta sección no coincidiera, la prueba de la tabla o el corpus fallan y se corrige la fila, no el motor.

| | Rust | Python | TypeScript / TSX / JavaScript |
|---|---|---|---|
| **Funciones** (nombre) | `function_item` (`name`), `closure_expression` (padre `let_declaration`, campo `pattern`) | `function_definition` (`name`), `lambda` (padre `assignment`, campo `left`) | `function_declaration`, `generator_function_declaration`, `method_definition` (`name`); `function_expression`, `generator_function`, `arrow_function` (padre `variable_declarator` campo `name`; `pair` campo `key`; `public_field_definition` / `field_definition` campo `name`; `assignment_expression` campo `left`) |
| **Estructurales** | `if_expression`, `match_expression`, `for_expression`, `while_expression`, `loop_expression`, `let_declaration` (solo con campo `alternative`: `let … else`) | `if_statement`, `conditional_expression`, `match_statement`, `for_statement`, `while_statement`, `except_clause` | `if_statement`, `ternary_expression`, `switch_statement`, `for_statement`, `for_in_statement`, `while_statement`, `do_statement`, `catch_clause` |
| **`if_like`** | `if_expression` | `if_statement` | `if_statement` |
| **Híbridos** | `else_clause` | `elif_clause`, `else_clause` | `else_clause` |
| **Saltos con etiqueta** | `break_expression`, `continue_expression` (hijo `label`) | — | `break_statement`, `continue_statement` (campo `label`) |
| **Lógicos** | `binary_expression` y `let_chain` (`&&`, `\|\|`) | `boolean_operator` (`and`, `or`) | `binary_expression` (`&&`, `\|\|`) |
| **Transparentes** | `parenthesized_expression` | `parenthesized_expression` | `parenthesized_expression` |
| **Opacos** | `token_tree` | — | — |

Notas por lenguaje:
- **Rust.** `if let` y `while let` son los mismos nodos que `if` y `while` (`let_condition` va dentro de la condición). `async_block`, `unsafe_block`, las guardas de `match_arm` y `try_expression` (`?`) no están en la tabla. `impl_item` y `trait_item` no son funciones: sus `function_item` son unidades independientes. Las funciones de un `mod` de pruebas cuentan (D-03).
- **Python.** `decorated_definition` no está en la tabla: contiene el `function_definition`. El `else_clause` de `for`, `while` y `try` no cuenta porque su padre no es `if_statement`. Las comprensiones y generadores no están en la tabla (`if_clause` y `for_in_clause` no suman).
- **TypeScript y JavaScript.** Tres gramáticas y **dos tablas**: una para TypeScript y TSX (que comparten nodos) y otra para JavaScript. Una tabla única no compila contra las tres, porque los campos de clase son `public_field_definition` con el nombre en `name` en TypeScript y `field_definition` con el nombre en `property` en JavaScript, y la validación de nombres (F3-SC-23) exige que cada nombre exista en su gramática. La prueba de nombres se ejecuta por gramática. Los operadores `&&=`, `||=` y `??=` son `augmented_assignment_expression`, no lógicos. Los métodos de clase son `method_definition` y las flechas dentro de una función suben el nivel.

## 5. Gramática por archivo (`structure::grammar`)

`Grammar::for_path(&str) -> Option<Grammar>` por extensión (sin distinguir mayúsculas):

| Extensiones | `Grammar` |
|---|---|
| `rs` | Rust |
| `py`, `pyi` | Python |
| `ts`, `mts`, `cts` | TypeScript |
| `tsx` | Tsx |
| `js`, `mjs`, `cjs`, `jsx` | JavaScript |
| `java` | Java |
| `kt`, `kts` | Kotlin |
| `swift` | Swift |

Una prueba recorre la tabla de lenguajes de `core` y exige que cada extensión de código tenga gramática o figure en una lista explícita de «sin gramática»: añadir un lenguaje a `core` sin decidir esto falla.

## 6. Integración

- **`scan::process_file`** ya tiene el texto UTF-8 válido y dentro del límite de tamaño. Tras `analyze_text`, si el lenguaje es de código llama a `debtscope_structure::analyze(relative, &text, &Limits::default())` y guarda `Structure` en `FileOutcome::Analyzed { structure, .. }` (en los de datos, `None`). Es función pura por archivo: el resultado no depende del número de hilos (F3-SC-21).
- **`core::build_report`** construye `FileMetrics.complexity`, `summary.complexity` y `top_functions` a partir de los `Analyzed` (sección 2).
- **`build_history`** (fase 2) ya recibe `FileMetrics`; solo cambia de dónde saca `Complexity` (sección 2).
- **`docs/report-schema.json`** pasa a la versión 3 con `complexity` (con `oneOf` por `kind`, `additionalProperties: false`), `summary.complexity` y `top_functions` (`maxItems: 20`). Las deformaciones de F3-SC-21 se cierran con `if/then` del esquema.
- **Terminal.** Sección nueva «Cognitive complexity»:
  ```
  Cognitive complexity: 91.4 % of code files analyzed structurally (3 partial)
  Most complex functions
  Value  Location           Function
  -----  -----------------  --------
     42  src/engine.rs:120  analyze
  ```
  Las 10 primeras; sin archivos de código no se escribe la sección, y sin funciones con valor mayor que 0 dice `Most complex functions: none`. Todo texto de archivo pasa por `printable()` (nombres de función incluidos, como en la fase 2). En la sección de hotspots el motivo termina en `(cognitive complexity)` o `(lines of code, approximate)`, que ya existía.

## 7. Plan de pruebas

| Qué | Cómo | Escenarios |
|---|---|---|
| Agregación | Pruebas unitarias y propiedades de `from_units` (suma saturada, `worst`, `top`, empates, lista de unidades vacía) | F3-SC-14 |
| Tablas | Para cada gramática y cada nombre/campo de su tabla: existe. No hay nombres de lenguaje en el código del motor (lee `engine.rs`, `compile.rs` y `table.rs`) | F3-SC-23 |
| Corpus | `crates/structure/tests/corpus/<lenguaje>/<caso>.<ext>`: la primera línea lleva `expect: <función>=<valor> …` y la segunda `rules: <etiquetas>`. Un único arnés ejecuta todos | F3-SC-01 a 13, 22, 24 |
| Completitud | Cada lenguaje tiene un caso para cada regla de la sección 1; añadir un lenguaje sin corpus falla | F3-SC-23 |
| Propiedades | Monotonía (añadir un `if` nunca baja el valor); envolver en un bloque que sube el nivel nunca baja; el valor de un archivo no cambia al reordenar sus funciones; un `partial` nunca da menos que su parte buena | F3-SC-14, 15 |
| Hostil | 1 MiB de `(`, 20 000 `if` anidados, una línea de 1 MiB, 20 000 corchetes por lenguaje; `Limits` con 0 ms; prosa y binario con extensión de código | F3-SC-15, 16 |
| Mutación | `cargo mutants` por módulo (`complexity`, motor, compilación de tablas); los equivalentes se justifican o se eliminan | todos |
| Integración | `scan` (con `--jobs 1` y `8`), informe JSON contra el esquema, instantáneas de terminal, e2e de la CLI | F3-SC-17 a 21 |
| Características | CI: cada *feature* sola y `--no-default-features` (Linux) y `--all-features` en los tres sistemas | F3-SC-17 |

El corpus es el único sitio donde viven los totales esperados; los ejemplos del documento de SonarSource se reescriben con otro código y su misma estructura, y solo se cita el total.

## 8. Decisiones y riesgos de diseño

| # | Decisión | Motivo |
|---|---|---|
| D-05 | El nivel de anidamiento sube para **todo el subárbol** de una estructura (condición incluida), no solo para su cuerpo | Una sola regla sin campos por lenguaje. Difiere de SonarSource solo si hay una función anónima o una estructura dentro de una condición; el oráculo no lo detecta y se registra en el informe de verificación |
| D-06 | Una unidad sin nombre se llama `<anonymous>`, y `<module>` puede ser `worst` y aparecer en `top_functions` | Es una unidad como las demás; ocultarla escondería complejidad real (scripts Python, JavaScript sin funciones) |
| D-07 | `Unavailable(Timeout)` descarta todo el archivo, aunque haya medio recorrido | Un valor a medias sería engañoso (RNF-06) |
| D-08 | **Kotlin:** cualquier expresión con etiqueta (`run@ { … }`) suma 1 como un salto con etiqueta | En esta gramática `break@a`, `continue@a` y `run@ { … }` son el mismo nodo (`labeled_expression`, con `label` = `break@`) y la tabla no distingue por texto. Es la única forma de que los saltos con etiqueta de Kotlin sumen sin tocar el motor. Las lambdas con etiqueta (`lit@{ … }`) y `return@x` usan otros nodos y no suman. Se fija en el corpus (`labeledLambda`: 3 frente a 2 de SonarSource) |
| D-09 | `lines` y `max_nesting` (REQ-12) se miden en el propio motor y viajan en `FunctionComplexity` y `TopFunction`; no entran en `rank`, en `top` ni en el hotspot | Medirlas aparte exigiría recorrer el árbol dos veces. `max_nesting` es el mayor nivel de hijo que alcanza la unidad (una `if` suelta da 1; `else if` no profundiza; las funciones anidadas y las lambdas sí). `lines` va de la primera a la última línea del nodo de la función; `<module>` no es un bloque contiguo y no lleva `lines` |
| D-10 | `top_functions` excluye los archivos generados y los vendorizados (`generated` o `is_excluded_path`); `files` y `summary.complexity` los conservan | Lo acciona quien refactoriza: un *bundle* minificado con complejidad enorme copaba la lista. Como en los hotspots (ADR-0006). Hallado en la revisión final |

| Riesgo de la gramática | Efecto | Qué se hace |
|---|---|---|
| **Kotlin** (`tree-sitter-kotlin-ng` 1.1.0): una clase con el cuerpo en una sola línea (`class K { fun m() { } }`) da `MISSING _class_member_semi` | El archivo sale `partial: true` aunque la estructura es correcta | **Confirmado en T-16:** el caso `OneLineClass.kt` da `partial = true` y el valor correcto. Si en archivos reales fuera muy frecuente, se recorta Kotlin (primero en el orden de recorte) |
| **Kotlin**: `break@etiqueta` se representa como `labeled_expression` con un hijo `label`, no como un nodo propio | La tabla identifica el salto por el tipo del hijo `label` (`LabelRule::ChildKind`) | **Resuelto en T-16 con una fila de tabla**, a costa de la diferencia D-08 (arriba). Además, `break` y `continue` sin etiqueta son simples `identifier` y los accesores y constructores secundarios no tienen campo de nombre (unidades anónimas) |
| **Swift**: `break`, `continue` y `return` comparten `control_transfer_statement`, y `else` es un nodo con nombre (en Java y Kotlin es un *token*) | `JumpRule.keywords` y el registro de ambos tipos de nodo en la compilación | **Resuelto en T-17 con el formato existente:** la regla exige que el nodo empiece por `break` o `continue` y toma la etiqueta del campo `result`; sin la palabra clave, `return x` contaría como un salto (la prueba de sensibilidad lo comprueba). El `else` del `guard` no suma porque `guard` no es un condicional con `else if` |
| **Swift**: los paréntesis puede que no sean `parenthesized_expression` (podrían ser `tuple_expression`) | `transparent` los atraviesa solo si tienen un único hijo con nombre | **Resuelto en T-17:** son `tuple_expression` y la tabla los declara transparentes sin más (una tupla real `(a, b)` tampoco tiene operadores, así que atravesarla no cambia el resultado). Además `&&` y `||` son nodos distintos (`conjunction_expression` y `disjunction_expression`), que caben en la fila de lógicos |
| **Swift**: las propiedades calculadas y los observadores no son funciones sino bloques (`computed_property` con su getter y su setter dentro, o el cuerpo directo en la forma abreviada y en los `subscript`; `willset_didset_block`) | Si cada accesor fuera una función, quedarían anidados y subirían el nivel | La unidad es el bloque entero, con el nombre de la propiedad: una unidad por propiedad. Es una decisión de modelado, no una diferencia con SonarSource (que no define Swift) |
| **Swift**: las cadenas con almohadillas (`#"…"#`) no están en `core::LANGUAGES` | Una comilla interior cerraría la cadena antes de tiempo en el *conteo de líneas* (no en la complejidad) | Limitación conocida del conteo de la fase 1, igual que en `tokei`; no afecta a los hitos de esta fase |
| **Java**: el nodo de `switch` como sentencia podría ser `switch_expression` y no `switch_statement` | La prueba de nombres lo detecta | **Resuelto en T-15:** la gramática no tiene `switch_statement`; la sentencia y la expresión son `switch_expression`, y esa es la fila de la tabla. Además el `else` es un *token* hijo del `if` (la tabla lo declara como híbrido) y las etiquetas de `break` y `continue` son un hijo `identifier` (`LabelRule::ChildKind`), no un campo. Ningún cambio en el motor |

Las filas de Java, Kotlin y Swift (hito 3.2) se escriben y se validan con su corpus; los nombres de esta sección son el punto de partida. Que el motor no cambie en 3.2 es la condición de F3-SC-24, y si una fila no cabe en el formato se corta ese lenguaje y se documenta, **no** se toca el motor.
