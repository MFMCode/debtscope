# Tareas: fase 3

Cada tarea sigue el ciclo **rojo → verde → refactor**: primero las pruebas que fallan, después la implementación mínima y, al final, la limpieza. Se cierra con `just check` en verde y, en los módulos nuevos, con `cargo mutants` sin supervivientes (los equivalentes se justifican o se eliminan simplificando). Las pruebas de requisito se llaman `req_NN_descripcion`. Los commits son uno por tarea, en Conventional Commits y sin trailers. El corpus de cada lenguaje se escribe **antes** que su tabla.

Orden: T-01 a T-03 (base), T-04 a T-09 (**hito 3.1**: motor y tres lenguajes), T-10 a T-13 (integración, informe y CLI), T-14 (revisión y punto de control), T-15 a T-18 (**hito 3.2**), T-19 a T-23 (**hito 3.3** y cierre).

Orden de recorte, de primero a último: T-19 (métricas extra), T-16 (Kotlin), T-17 (Swift), T-15 (Java). Si se recorta un lenguaje, se retira de la tabla de F3-SC-22, F3-SC-24 y de la lista de extensiones, y se anota en el informe de verificación.

---

## T-01: Crate `structure` y las gramáticas en los tres sistemas

**Qué.** Crear `crates/structure` con `tree-sitter` y las siete gramáticas (versiones exactas de la propuesta) detrás de sus *features*, todas en `default`. Solo `Grammar` y `Grammar::language()`; ningún motor todavía. Añadir `deny` si hace falta (licencias: todas MIT).

**Aceptación.**
- Una prueba por gramática parsea una muestra válida sin `has_error()` (rojo: el crate no existe).
- `just check` y `just deny` en verde; `rnf_05_*` sigue en verde (`core` no gana dependencias).
- **La CI compila y pasa las pruebas en Linux, macOS y Windows.** Si una gramática no compila en un sistema, se decide aquí (recortar ese lenguaje o resolverlo) antes de seguir.
- Medición del tamaño del binario con todas (13,4 MB esperados).

## T-02: Tipos de complejidad y agregación en `core`

**Qué.** `core::complexity` con `FunctionComplexity`, `FileStructure::from_units`, `ApproxReason`, `Structure`, `FileComplexity`, y `TOP_PER_FILE`.

**Aceptación.**
- Escenario F3-SC-14 con los números exactos (3, 0, 5 y `<module>` = 9; empate gana la primera; `<module>` puede ser `worst`).
- Suma saturada: unidades cercanas a `u64::MAX` no desbordan.
- `top` tiene como mucho 20 elementos, ordenados por valor desc y línea asc; con 0 unidades, `worst` es `None` y `functions` es 0.
- Propiedades: el valor no depende del orden de las unidades; `worst.value` es el máximo.
- Serialización de `FileComplexity` con la forma de la sección 3 de la spec (ambas variantes).

## T-03: Formato de tabla y compilación

**Qué.** `structure::table` (tipos de la sección 3.2 del diseño) y `structure::compile` (tabla → vector por *kind id*, con validación de nombres y campos), con la tabla de Rust vacía de reglas de motor pero completa en datos.

**Aceptación.**
- Escenario F3-SC-23, apartado de nombres: **cada nombre y campo** de la tabla de Rust existe en su gramática; una prueba con una tabla de juguete con un nombre inventado falla con un mensaje que lo nombra.
- Un nombre que existe como nodo con nombre y como *token* anónimo se registra en ambos.
- Prueba de que ni `engine.rs`, ni `compile.rs`, ni `table.rs` contienen nombres de lenguajes o gramáticas (apartado del motor de F3-SC-23).

## T-04: Motor, parte 1: unidades, estructuras y anidamiento (Rust)

**Qué.** `structure::engine::analyze` con el recorrido iterativo, las unidades, las estructuras (`+1 + nivel`) y el nivel. Corpus de Rust.

**Aceptación.**
- Escenarios F3-SC-01, F3-SC-02 y F3-SC-03 (total 9, equivalente a `myMethod`) en Rust.
- Recorrido iterativo: una prueba con 20 000 `if` anidados termina sin desbordar la pila.
- Las funciones de un `impl` y de un `trait` son unidades independientes; una `fn` dentro de otra aporta a la de fuera.
- `<module>` solo aparece si vale más de 0.

## T-05: Motor, parte 2: híbridas, saltos y secuencias lógicas (Rust)

**Qué.** `else if` y `else` (continuación y nivel), saltos con etiqueta, secuencias lógicas, funciones anidadas y cierres, lo que no suma.

**Aceptación.**
- Escenarios F3-SC-04 a F3-SC-10 y F3-SC-12 (total 7) en Rust: `else if` suma 1 sin nivel y su cuerpo sube; `&&`/`||` cuentan por cambios, con paréntesis transparentes y cortes por negación y llamada.
- `let … else` suma como `if`; `?` no suma; el contenido de una macro no suma (D-04).
- Propiedades: añadir un `if` no baja el valor; envolver código en un bloque que sube el nivel no lo baja; reordenar funciones no cambia el total del archivo.

## T-06: Errores de sintaxis y límite de tiempo

**Qué.** `partial` con `has_error`, `Limits`, el control de tiempo en el análisis (`progress_callback`) y en el recorrido, y `Unavailable(Timeout)`.

**Aceptación.**
- Escenario F3-SC-15: función buena de valor 1 más una con llaves sin cerrar da `partial` y al menos 1; prosa y binario con extensión `.rs` terminan sin pánico.
- Escenario F3-SC-16 (apartado de tiempo): con `Limits { per_file: 0 }` el resultado es `Unavailable(Timeout)`; con un límite de 5 s, 1 MiB de `(` y una línea de 1 MiB terminan sin pánico (el resultado es `Parsed` o `Timeout`, y se registra cuál).
- Un `Timeout` descarta todo el archivo (D-07).

## T-07: Python

**Qué.** Corpus y tabla de Python.

**Aceptación.**
- Escenario F3-SC-11 (total 4) y los apartados de Python de F3-SC-03 a F3-SC-10.
- `else` de `for`, `while` y `try` no suma; `elif` y `else` del `if` sí; las comprensiones no suman ni suben el nivel; `lambda` sube el nivel.
- Los saltos con etiqueta no existen en Python y `sumOfPrimes` da 6.
- La prueba de nombres de F3-SC-23 pasa para Python. **El motor no cambia** (si hace falta, se anota por qué).

## T-08: TypeScript, TSX y JavaScript

**Qué.** Corpus y tablas (una para TypeScript y TSX y otra para JavaScript, ver diseño sección 4); asignación por extensión.

**Aceptación.**
- Escenario F3-SC-13 (total 12) y los apartados de TypeScript de F3-SC-03 a F3-SC-10.
- La prueba de nombres de F3-SC-23 se ejecuta contra `typescript`, `tsx` y `javascript`.
- `&&=`, `||=`, `??`, `?.` no suman; los métodos de clase son unidades; las flechas dentro de una función suben el nivel.
- `.ts`, `.mts`, `.cts`, `.tsx`, `.js`, `.mjs`, `.cjs` y `.jsx` usan la gramática de la spec (sección 2): un caso por extensión.

## T-09: Oráculo, completitud y propiedades

**Qué.** El corpus completo de F3-SC-22 y la prueba de completitud de F3-SC-23.

**Aceptación.**
- Totales publicados en Rust, Python y TypeScript: `getWords` 1, `sumOfPrimes` 7 (6 en Python), `myMethod` 9, `myMethod2` 2, secuencias 4 y 3, `overriddenSymbolFrom` 19, `addVersion` 35, `toRegexp` 20 y `save` 20 (TypeScript y JavaScript). Cada reescritura conserva la forma de control sin copiar el texto original (revisión manual registrada en el informe de verificación).
- Prueba de completitud: cada lenguaje tiene un caso para cada etiqueta de regla de la sección 1; añadir un lenguaje sin corpus la hace fallar (se comprueba con una tabla de juguete).
- Prueba de cobertura de extensiones (diseño, sección 5): cada extensión de código de `core` tiene gramática o está en la lista de «sin gramática».
- `cargo mutants` sobre `engine`, `compile` y `complexity` sin supervivientes.

## T-10: Integración en `scan`

**Qué.** `FileOutcome::Analyzed` gana `structure`; `process_file` llama al motor; los archivos de datos no lo reciben.

**Aceptación.**
- Escenario F3-SC-17: Shell, CSS, HTML, `Dockerfile` y `Makefile` → `Unavailable(NoGrammar)`.
- Prueba con `--no-default-features --features rust` (y otra con solo `python`): los demás lenguajes de código dan `FeatureDisabled` y los de la *feature* activa no se ven afectados.
- El resultado no depende del número de hilos ni del orden del recorrido.
- Un archivo ilegible, binario o demasiado grande sigue siendo omitido sin tocar el motor (comportamiento de la fase 1 sin cambios).

## T-11: Informe y esquema versión 3

**Qué.** `FileMetrics.complexity`, `summary.complexity`, `top_functions`, `SCHEMA_VERSION` 3, `docs/report-schema.json`, JSON y terminal.

**Aceptación.**
- Escenarios F3-SC-19, F3-SC-20 y F3-SC-21: porcentajes exactos (3 de 4 = 75,0), los 20 y los 10 primeros con su orden, `--jobs 1` frente a `--jobs 8` idénticos byte a byte, el esquema rechaza las siete deformaciones.
- Instantáneas de la terminal con `insta` (con y sin archivos parciales, con 0 archivos de código).
- El nombre de una función con códigos de escape se imprime sin ellos (`printable()`).
- Instantáneas de la fase 1 y 2 actualizadas solo en `schema_version` y en los campos nuevos.

## T-12: Hotspots con la nueva métrica y CLI de extremo a extremo

**Qué.** `build_history` lee `FileMetrics.complexity`; pruebas e2e de la CLI.

**Aceptación.**
- Escenario F3-SC-18: B (80 líneas, complejidad 40) queda por encima de A (400 líneas, complejidad 3); el motivo termina en `(cognitive complexity)`; un `Approximate` sigue en su grupo.
- Todas las pruebas de la fase 2 siguen en verde; las que dependían de la complejidad aproximada se actualizan con el motivo documentado en el commit.
- Un repositorio sintético con Rust, Python y TypeScript recorre `analyze --format json` y cumple el esquema.
- Añadir REQ-10 y REQ-11 (1 a 3) a `docs/implemented-requirements.txt` con sus pruebas `req_10_*` y `req_11_*`.

## T-13: CI por *feature*

**Qué.** Un trabajo de la CI que compila y prueba cada *feature* de gramática sola y `--no-default-features`.

**Aceptación.**
- El trabajo falla si una *feature* deja de compilar sola (se comprueba rompiendo a propósito una en una rama local).
- `--all-features` en los tres sistemas sigue en el flujo actual.
- Se documenta en el README cómo compilar con menos gramáticas.

## T-14: Revisión del hito 3.1 y punto de control

**Qué.** Revisión de calidad como la de las fases 1 y 2 (errores, condiciones de carrera, desbordes, comentarios, entrada hostil) y cierre del hito.

**Aceptación.**
- Informe de la revisión con los hallazgos corregidos, cada uno con una prueba que falla sin la corrección.
- Mutación sin supervivientes en los módulos nuevos; cobertura ≥ 95 % de líneas en `core::complexity` y en `structure`.
- CI en verde en los tres sistemas.
- Se crea la etiqueta local `fase-3.1`. **El hash de `engine.rs`, `compile.rs` y `table.rs` queda anotado en la bitácora: el hito 3.2 no puede cambiarlos.**

> **Punto de control.** Hasta aquí está la entrega mínima de la fase. Se anota el estado en la bitácora antes de seguir.

## T-15: Java (hito 3.2)

**Qué.** Corpus y tabla de Java.

**Aceptación.**
- Totales de F3-SC-22 en Java y apartados de Java de F3-SC-03 a F3-SC-10 (`catch` real, `synchronized` sin coste, lambdas, clases anónimas).
- La prueba de nombres pasa; se fija si el `switch` de sentencia es `switch_statement` o `switch_expression` (diseño, sección 8).
- `git diff fase-3.1 -- crates/structure/src/{engine,compile,table}.rs` vacío.

## T-16: Kotlin (hito 3.2)

**Qué.** Dar de alta Kotlin en `core::LANGUAGES` (extensiones `kt` y `kts`, comentarios y cadenas; hoy `core` no lo reconoce y sus archivos no llegarían al motor), retirar `kt` y `kts` de `PENDING_IN_CORE` en `tests/extensions.rs`, y escribir el corpus y la tabla de Kotlin.

**Aceptación.**
- Escenario F3-SC-24, apartado de Kotlin (total 5).
- Se resuelve la identificación de `break@etiqueta` (diseño, sección 8): con una fila de tabla, o documentando que no suma (diferencia conocida) y retirándolo del escenario.
- Caso de corpus con la clase en una línea: `partial` y el valor correcto de las funciones.
- Diff de motor vacío (misma comprobación que T-15).

## T-17: Swift (hito 3.2)

**Qué.** Dar de alta Swift en `core::LANGUAGES` (extensión `swift`; hoy `core` no lo reconoce), retirar `swift` de `PENDING_IN_CORE` en `tests/extensions.rs`, y escribir el corpus y la tabla de Swift.

**Aceptación.**
- Escenario F3-SC-24, apartado de Swift (total 7).
- `guard` suma como `if`; `return x` no es un salto con etiqueta pero `break x` sí; `??` y `try` no suman.
- Se resuelve si los paréntesis son transparentes (diseño, sección 8) con el caso de F3-SC-05.
- Diff de motor vacío.

## T-18: Verificación del hito 3.2

**Qué.** Comprobación conjunta de F3-SC-23 y F3-SC-24.

**Aceptación.**
- La prueba de completitud pasa con seis lenguajes.
- El diff del motor frente a `fase-3.1` es de **cero líneas** y queda registrado en `verify-report.md`.
- Mutación en las tablas nuevas (los nombres de la tabla se validan, no se mutan).
- CI en verde en los tres sistemas.

## T-19: Métricas extra (hito 3.3, deseable, recortable)

**Qué.** `lines` y `max_nesting` en `worst` (y en `top_functions`).

**Aceptación.**
- Escenario F3-SC-25: la función de F3-SC-03 da `max_nesting = 3` y sus líneas.
- Ningún `score`, `percentile` ni cuadrante cambia (se prueba con y sin métricas extra).
- El esquema se actualiza dentro de la versión 3 (nada se ha publicado como *release*).
- Si no hay tiempo, se recorta y se anota REQ-12 como parcial.

**Hecho.** `lines` (`None` en `<module>`) y `max_nesting` en `FunctionComplexity` y `TopFunction`; esquema 3 con `max_nesting` obligatorio y `lines` opcional; decisión D-09. Este es el primer cambio de `engine.rs` desde `fase-3.2` (13 líneas de producción). Mutación del motor y de `core` sin supervivientes. La complejidad ciclomática queda fuera de la fase.

## T-20: Tamaño y tiempo de compilación por gramática

**Qué.** Medición con `cargo build --timings` y con cada *feature* sola y todas juntas, en macOS y en la CI (Linux y Windows).

**Aceptación.**
- Tabla con tamaño del binario y tiempo de compilación por gramática, sola y con todas, en los tres sistemas.
- Resultado listo para el ADR-0009 (T-23).

**Hecho en macOS.** `scripts/grammar-sizes.py` (`just sizes`) y el trabajo manual `grammar-sizes.yml` para los tres sistemas. Resultado en `verify-report.md`: el coste de cada gramática es tamaño (Swift +4,1 MiB, Kotlin +3,4, TypeScript +2,9, Rust +1,2, Python, JavaScript y Java +0,5), no tiempo (0 a 2 s en serie cada una, 11 s todas). Linux y Windows medidos en la CI (ejecución manual): mismos tamaños por gramática (±0,1 MiB) y compilación de 37 s y 61 s con todas. El trabajo de macOS del ejecutor se canceló; macOS está medido en local.

## T-21: Recalibración del umbral

**Qué.** `ripgrep`, `tokio` y `cargo` con 0,90 y la complejidad cognitiva (escenario F3-SC-26); medición del efecto de contar el código de pruebas en Rust (D-03).

**Aceptación.**
- Porcentajes de archivos elegibles como hotspot antes (fase 2) y después, por repositorio.
- Si no están entre el 3 % y el 10 %, el valor por defecto se ajusta y se actualiza la spec (sección 4.2), la ayuda de la CLI y el ADR.
- Efecto de los módulos `#[cfg(test)]` sobre el total de cada repositorio, con los dos números.

**Hecho.** El 0,90 se mantiene (5,6 %, 3,3 % y 3,4 % en `ripgrep`, `tokio` y `cargo`; antes 7,4 %, 3,9 % y 6,1 %). Los módulos `#[cfg(test)]` pesan del 0,2 % al 4,3 % del total y `tests/` y `benches/` hasta el 37 % en `tokio`. Detalle en `verify-report.md` y ADR-0006.

## T-22: Rendimiento y comparación informativa

**Qué.** Escenario F3-SC-27 y, si es viable, `rust-code-analysis` como comparación.

**Aceptación.**
- Tiempo y memoria de `ripgrep` y `cargo` con `--jobs 1` y `--jobs 8` frente a la fase 2, en la bitácora. `cargo` con 8 hilos no debería superar los 10 s; si lo supera, se mide `Parser` por archivo frente a `thread_local!` y se decide.
- Comparación con `rust-code-analysis` en Rust (diferencias por archivo y su causa), solo informativa. Si no se puede ejecutar en la versión de Rust del proyecto, se anota y se sigue.
- El resultado del análisis no cambia con el cambio de estrategia de `Parser` (prueba sobre el repositorio propio).

**Hecho.** `cargo` con 8 hilos: 0,44 s (límite 10 s), así que no se midió `thread_local!` ni cambió la estrategia de `Parser`. Comparación con `rust-code-analysis` 0.0.25 hecha (iguales el 84-92 % de los archivos, correlación de rangos ≥ 0,99; la causa principal es que RCA no cuenta `loop`). Hallazgo corregido: las cadenas `let` de Rust no sumaban su `&&`. Detalle en `verify-report.md`.

## T-23: Cierre de la fase

**Qué.** ADR, documentación y verificación.

**Aceptación.**
- **ADR-0009:** complejidad cognitiva con `tree-sitter` (diseño por tablas, diferencias D-01 a D-05, esquema 3), con las mediciones de T-20 y T-21; los ADR anteriores no se reescriben.
- `verify-report.md` con la matriz requisito → prueba → resultado, comprobada contra el código, las diferencias conocidas con SonarSource y los avisos pendientes.
- `docs/implemented-requirements.txt` con REQ-10, REQ-11 y, si se hizo T-19, REQ-12; la CI exige sus pruebas.
- Spec (secciones 4.2, 10 y 11), `docs/report-schema.json` y README (uso, lenguajes, *features*, descripción del informe) al día.
- Entrada de la fase 3 en `docs/bitacora.md`.
- `just check` y `just deny` en verde y la CI en verde en los tres sistemas.
- Revisión final de calidad como la de las fases anteriores.

**Hecho.** ADR-0009, informe de verificación completo (matriz comprobada: los 50 nombres de prueba citados existen), spec (ADR y decisiones 6 y 14), README y bitácora. La revisión final encontró un defecto real (un comentario entre `else` e `if` en Java, Kotlin y Swift), corregido con corpus y mutación. `just check`, `just deny` y la matriz de gramáticas en verde; las cifras de Linux y Windows de T-20 están anotadas.
