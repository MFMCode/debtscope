# Diseño: fase 1

## 1. Estructura de crates

| Crate | Paquete | Contenido | Dependencias |
|---|---|---|---|
| `crates/core` | `debtscope-core` | Tabla de lenguajes, contador, marcadores, agregación, tipos del informe, puerto `Reporter` | `serde` (derive) y `thiserror` |
| `crates/scan` (nuevo) | `debtscope-scan` | Recorrido, lectura con límites y ejecución en paralelo | `debtscope-core`, `ignore`, `rayon` |
| `crates/report` (nuevo) | `debtscope-report` | `JsonReporter` y `TerminalReporter` | `debtscope-core`, `serde_json` |
| `crates/cli` | `debtscope-cli` | Subcomando `analyze` | `debtscope-core`, `debtscope-scan`, `debtscope-report`, `clap`, `anyhow` |

- La lista de dependencias permitidas de `core` en `rnf_05_core_depends_only_on_allowed_crates` pasa a `["serde", "thiserror"]`. `serde` solo se usa para derivar la serialización de los tipos del informe, sin entrada/salida.
- Todo `Cargo.toml` hereda versión, edición y lints del workspace. Las versiones de las dependencias se añaden con `cargo add` y se comprueban con `cargo deny`.
- `Reporter` ya tiene dos implementaciones reales (JSON y terminal). En la fase 5 se añadirá la de HTML dentro del crate `report`.

## 2. Tabla de lenguajes (datos, no código)

```rust
pub struct LanguageSpec {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
    pub file_names: &'static [&'static str],
    pub line_comments: &'static [&'static str],
    pub block_comments: &'static [BlockComment],   // inicio, fin y si se anida
    pub strings: &'static [StringDelimiter],        // apertura, cierre, escapes y si cruza líneas
    pub raw_hash_strings: bool,                     // r#"..."# (solo Rust)
    pub char_literals: bool,                        // '"' sin confundirlo con un lifetime (solo Rust)
    pub text_is_comment: bool,                      // Markdown: todo texto no vacío es comentario
    pub raw_text_elements: &'static [&'static str], // HTML: `script` y `style`, su contenido es código
}
```

Entradas iniciales y su sintaxis:

| Lenguaje | Comentarios de línea | Bloque | Anidado | Cadenas |
|---|---|---|---|---|
| Rust | `//` | `/* */` | Sí | `"` (multilínea), raw con `#`, literales de carácter |
| TypeScript, JavaScript | `//` | `/* */` | No | `` ` `` (multilínea), `"` y `'` (una línea) |
| Java | `//` | `/* */` | No | `"""` (multilínea), `"` y `'` (una línea) |
| Python | `#` | — | — | `"""` y `'''` (multilínea), `"` y `'` (una línea) |
| Shell, Dockerfile, Makefile | `#` | — | — | `"`, `'` (multilínea) |
| YAML | `#` | — | — | ninguna (ver nota) |
| TOML | `#` | — | — | `"""` y `'''` (multilínea), `"` y `'` (una línea); las `'` sin escapes |
| JSON | — | — | — | ninguna (no tiene comentarios) |
| HTML | — | `<!-- -->` | No | ninguna; el contenido de `<script>` y `<style>` es código |
| CSS | — | `/* */` | No | `"`, `'` (una línea) |
| Markdown | — | — | — | — (`text_is_comment`) |

*Nota:* en YAML no se modelan cadenas porque un apóstrofe en un valor sin comillas (`don't`) abriría una cadena falsa. En TOML sí se modelan: el oráculo mostró que `tokei` cuenta como código el `#` dentro de una cadena multilínea, y en TOML todos los valores de texto van entre comillas, así que no hay ese riesgo.

- **Detección:** `detect_language(relative_path: &str) -> Option<&'static LanguageSpec>`. Primero por nombre de archivo exacto (`Dockerfile`, `Makefile`), después por extensión en minúsculas. Función pura sobre texto.
- **Añadir un lenguaje es añadir una fila.** El contador no contiene condiciones por lenguaje.

## 3. Reglas del contador

Se derivan de comprobar el comportamiento de `tokei` 15.0.0 con un conjunto de casos pequeños.

1. El texto se divide por `\n`; un `\r` final se descarta. Un último salto de línea no genera una línea extra. El BOM inicial de UTF-8 se ignora.
2. El contador es una **máquina de estados** con tres estados: *normal*, *dentro de comentario de bloque* (con profundidad si el lenguaje anida) y *dentro de cadena* (con su delimitador). El estado se conserva entre líneas.
3. Clasificación de una línea:
   - **blank:** solo espacios en blanco y el estado al empezar y terminar es *normal*.
   - **comment:** no contiene código y toca algún comentario, o está *dentro de un comentario de bloque* aunque esté vacía.
   - **code:** el resto. Una línea con código y comentario es código. **Toda línea dentro de una cadena multilínea es código**, incluidas las docstrings de Python y las vacías.
4. Un delimitador de cadena dentro de un comentario no se interpreta, y un delimitador de comentario dentro de una cadena tampoco.
5. En cadenas con escapes, `\` salta el carácter siguiente.
6. Cadenas raw de Rust: `r`, `#`×n, `"` abren y `"`, `#`×n cierran.
7. `text_is_comment`: toda línea no vacía es comentario y las vacías son blancas. Los bloques de código de Markdown **no** se reasignan a su lenguaje: sus líneas cuentan como comentarios de Markdown. Es una diferencia sistemática con `tokei`, que las atribuye al lenguaje incrustado, y queda documentada en el corpus del oráculo.
8. Un comentario de línea que empieza con `#!` se cuenta como comentario (coincide con `tokei`).
9. La función es total: no entra en pánico con ninguna entrada, incluidas líneas muy largas y delimitadores sin cerrar al final del archivo.
10. **Elementos de texto sin formato** (`raw_text_elements`, HTML): tras la etiqueta de apertura de `<script` o `<style` (sin distinguir mayúsculas; el nombre debe terminar en espacio, `>`, `/` o fin de línea) y hasta su etiqueta de cierre, todo el contenido es código, y las líneas solo con espacio son blancas. Dentro no se interpretan comentarios ni cadenas, así que un `<!--` sin cerrar en JavaScript incrustado no convierte el resto del archivo en comentario. No se distingue el lenguaje incrustado: sus comentarios cuentan como código. Una etiqueta de apertura puede ocupar varias líneas, y `<script/>` no abre contenido.

### 3.1 Diferencias conocidas con `tokei`

Medidas con `tokei` 15.0.0 sobre este repositorio y sobre un árbol real de más de 10 000 archivos (JSON, TypeScript, JavaScript, Python, Shell, CSS, YAML, Dockerfile, TOML, HTML y Markdown). En líneas de código coinciden JSON, CSS, Python, Shell, Dockerfile, Makefile y TOML, con diferencia nula; TypeScript (−0,01 %) y YAML (−0,05 %) quedan por debajo del 0,1 %. En el **total de líneas por archivo** coinciden casi todos los lenguajes, incluido JavaScript (0,00 %). JavaScript queda un −3,06 % en líneas de código por **32 archivos de 941 donde `tokei` se equivoca**, según se explica en `crates/scan/tests/oracle/KNOWN_DIFFERENCES.md`. Las diferencias restantes se explican así:

| Caso | `tokei` | `debtscope` | Motivo |
|---|---|---|---|
| Comentarios de documentación de Rust (`///`, `//!`) | Los cuenta como Markdown incrustado | Comentarios de Rust | Sin lenguajes incrustados |
| `///` o `//!` sin texto | Línea en blanco | Comentario | Sigue siendo un comentario |
| Bloques de código en Markdown | Los atribuye al lenguaje incrustado | Comentarios de Markdown | Sin lenguajes incrustados |
| `<script>` y `<style>` en HTML | Los atribuye a JavaScript y CSS, con sus comentarios y blancos | Código HTML; los comentarios de dentro cuentan como código | Sin distinguir el lenguaje incrustado |
| Literal de carácter `'"'` en Rust | Abre una cadena falsa y cuenta como código las líneas en blanco siguientes | Lo trata como carácter | `tokei` se equivoca (con el literal sustituido coincide) |
| Expresión regular con comillas en TypeScript o JavaScript (`/[':"]/`) | Abre una cadena multilínea y cuenta como código las líneas siguientes (en *bundles* de `node_modules`, comentarios y blancos incluidos) | La cadena termina con la línea | `tokei` se equivoca. Un recuento independiente coincide con `debtscope` (ver `KNOWN_DIFFERENCES.md`) |
| `.tsx` y `.jsx` | Lenguajes aparte (TSX, JSX) | TypeScript y JavaScript | Las familias de la spec |
| `.gitignore` fuera de un repositorio Git | No se aplica | Se aplica | `require_git(false)` |

Consecuencia: la tolerancia de ±2 % de líneas de código por lenguaje se exige a los lenguajes **sin contenido incrustado**. Markdown y HTML se comparan por **total de líneas del archivo** (código más comentarios más blancos sumados, incluidos los lenguajes incrustados de `tokei`) y su diferencia de categorización queda documentada.

```rust
pub fn analyze_text(text: &str, spec: &LanguageSpec) -> TextAnalysis; // un solo recorrido
pub struct TextAnalysis { pub counts: LineCounts, pub markers: Vec<Marker> }
```

## 4. Marcadores

- Se buscan en el **texto del comentario** de cada línea (no en el código), de forma insensible a mayúsculas, como palabra completa: `TODO`, `FIXME` y `HACK`.
- `Marker { line: u32, kind: MarkerKind, text: String }` con la línea desde 1 y el texto del comentario recortado a 120 caracteres.
- En Markdown (todo comentario) también se detectan.

## 5. Modelo del informe

```rust
pub struct Report {
    pub schema_version: u32,           // 1
    pub tool: ToolInfo,                // nombre y versión
    pub summary: Summary,              // archivos, totales, omitidos, no reconocidos
    pub languages: Vec<LanguageStats>, // por código descendente y nombre
    pub directories: Vec<DirectoryStats>, // por ruta, con totales del subárbol
    pub files: Vec<FileMetrics>,       // por ruta
    pub markers: Vec<MarkerHit>,       // por ruta y línea
    pub skipped: Vec<SkippedFile>,     // por ruta
}
pub enum SkipReason { Binary, TooLarge, NotUtf8, Unreadable }  // snake_case en JSON
```

- `build_report(outcomes, tool) -> Report` es **pura**: ordena y agrega con `BTreeMap`, nunca con `HashMap`.
- Los contadores son `u64`. No hay marcas de tiempo ni rutas absolutas, por lo que el informe es reproducible.
- Las rutas son relativas a la raíz analizada, con `/` como separador en todos los sistemas, y la raíz se llama `.`.
- `schema_version` solo cambia si se rompe el esquema.

## 6. Recorrido y lectura (`scan`)

```rust
pub struct ScanOptions { pub max_file_size: u64, pub include_hidden: bool, pub jobs: Option<NonZeroUsize> }
pub fn scan_repository(root: &Path, options: &ScanOptions) -> Result<Vec<FileOutcome>, ScanError>;
pub enum FileOutcome { Analyzed { .. }, Skipped(SkippedFile), Unrecognized }
```

1. **Recorrido con `ignore::WalkBuilder`:** respeta `.gitignore`, `.ignore` y los ignores globales de Git; `require_git(false)` para aplicarlos también fuera de un repositorio (`tokei` no lo hace, pero no afecta al corpus, que está dentro de uno); `hidden(!include_hidden)`; `follow_links(false)`; y siempre se excluye `.git`.
2. Se recoge la lista de rutas y se **ordena** antes de procesar. La lista no depende del orden de llegada.
3. Para cada ruta: detectar el lenguaje por nombre; si no hay, `Unrecognized` sin abrir el archivo.
4. Si hay lenguaje: comprobar el tamaño con los metadatos (`TooLarge`), leer los bytes, detectar binario si hay un byte nulo en los primeros 8 KiB (`Binary`), validar UTF-8 (`NotUtf8`) y analizar. Un error de lectura es `Unreadable`.
5. Las entradas del recorrido que fallan (por ejemplo, un directorio sin permisos) se registran como `Unreadable`.
6. Si la raíz no existe o no es un directorio, es un error fatal (`ScanError`).
7. **Paralelismo:** un `rayon::ThreadPool` propio con `jobs` hilos (por defecto, el paralelismo disponible) y `par_iter` sobre las rutas. No se usa el *pool* global, para que `--jobs 1` sea reproducible y medible. El resultado se vuelve a ordenar por ruta.

## 7. Salidas (`report`)

- **JSON:** `serde_json::to_string_pretty`, con los campos en el orden de declaración. Esquema escrito a mano en `docs/report-schema.json` (JSON Schema, borrador 2020-12). Un test valida la salida real contra el esquema con la biblioteca `jsonschema` como dependencia de desarrollo.
- **Terminal:** texto plano, sin colores y con columnas alineadas por la anchura de los datos. Etiquetas en inglés, definidas en un único módulo. Muestra la tabla por lenguaje, los totales, los marcadores por tipo, los omitidos y los no reconocidos. Las carpetas solo se emiten en JSON en esta fase.
- Las pruebas de ambos usan instantáneas con `insta`.

## 8. CLI

```
debtscope analyze [PATH] [-f|--format terminal|json] [-j|--jobs N] [--max-file-size BYTES] [--hidden]
```

- `PATH` por defecto es `.`; `--format` por defecto es `terminal`; `--max-file-size` por defecto es 1 MiB (1 048 576 bytes); `--jobs` por defecto es el paralelismo disponible.
- Salida del informe por la salida estándar. Mensajes de error por la salida de error.
- Códigos de salida: **0** análisis correcto, aunque haya archivos omitidos; **1** error fatal (raíz inexistente, no es una carpeta, fallo de escritura); **2** error de uso (lo gestiona `clap`).
- `anyhow` solo en el binario.

## 9. Estrategia de pruebas

| Nivel | Qué | Dónde |
|---|---|---|
| Unitarias del contador | Un test por regla de la sección 3 y por escenario F1-SC-01 a 06 | `core` |
| Propiedades (`proptest`) | El contador no entra en pánico; `code + comments + blank` es el número de líneas del texto; cambiar `LF` por `CRLF` no altera el resultado; añadir líneas en blanco al final no cambia `code` ni `comments` | `core` |
| Integración del recorrido | Directorios temporales con `.gitignore`, ocultos, binarios, enlaces simbólicos y permisos | `scan` |
| Determinismo | Misma salida con `--jobs 1` y `--jobs 8` sobre un árbol generado | `scan` y `cli` |
| Esquema e instantáneas | JSON contra el esquema; terminal con `insta` | `report` |
| CLI de extremo a extremo | Códigos de salida y formatos | `cli` |
| Oráculo | Corpus de archivos con salida de `tokei` 15.0.0 guardada | `scan` |

- Los nombres siguen `req_NN_` para los requisitos de la spec.
- **Oráculo:** el corpus vive en `crates/scan/tests/corpus/` y la salida de referencia en `crates/scan/tests/corpus/tokei.json`, generada con `tokei 15.0.0`. El test no necesita `tokei` en CI. Las diferencias conocidas son las de la sección 3.1 y se documentan en `crates/scan/tests/corpus/KNOWN_DIFFERENCES.md`. La receta `just oracle <ruta>` ejecuta `tokei` en vivo sobre un repositorio real y muestra la diferencia porcentual por lenguaje. Al comparar con `tokei` hay que **sumar sus lenguajes incrustados** (`blobs`) dentro de cada archivo.
- **Benchmark:** `criterion` en `crates/scan/benches/` compara `--jobs 1` con `--jobs N` sobre un árbol generado, y el resultado se guarda en la bitácora.
- **Windows:** pruebas con `CRLF` y normalización de rutas desde el principio.

## 10. Trazabilidad

Al cerrar la fase se añaden a `docs/implemented-requirements.txt`: REQ-01, REQ-02, REQ-03, REQ-04, REQ-05 y REQ-18. La CI falla si alguno no tiene una prueba `req_NN_*`.

## 11. Decisiones tomadas y por qué

| Decisión | Alternativa descartada | Motivo |
|---|---|---|
| Contador propio con tabla | Usar `tokei` como biblioteca | Más didáctico y demostrable; `tokei` queda como oráculo |
| Una máquina de estados con datos por lenguaje | Un analizador por lenguaje | Añadir lenguajes sin tocar el motor (objetivo de la spec) |
| Docstrings como código | Heurística de docstring | Coincide con `tokei` y evita reglas por lenguaje |
| `rayon` con `ThreadPool` propio | Pool global | `--jobs 1` real y comparable |
| Recorrido secuencial y análisis paralelo | `ignore::WalkParallel` | Salida determinista y diseño más simple. **Medido en T-13:** el recorrido es el 18 % del tiempo con 1 hilo y el 48 % con 8 en un árbol real; queda como mejora futura medida (ver `docs/bitacora.md`) |
| `require_git(false)` | Comportamiento por defecto de `ignore` | `.gitignore` se respeta igual dentro y fuera de un repositorio |
| Instantáneas guardadas del oráculo | Ejecutar `tokei` en CI | La CI no depende de una herramienta externa |
| Esquema JSON escrito a mano y validado | Generarlo desde los tipos | El esquema es un oráculo independiente del código |
