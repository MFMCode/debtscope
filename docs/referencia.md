# Referencia de debtscope

Todo lo que hace la herramienta, sus opciones y sus límites. Para empezar, ve al [README](../README.es.md).

## Uso
```sh
debtscope analyze [RUTA] [--format terminal|json] [--jobs N] [--max-file-size BYTES] [--hidden] [--include-tests]
                  [--no-history] [--since AAAA-MM-DD] [--until AAAA-MM-DD] [--max-commits N]
                  [--half-life DÍAS] [--max-files-per-commit N] [--hotspot-threshold P]
                  [--anonymize-authors] [--git-timeout SEGUNDOS]
                  [--git-backend git|gix]
```

| Opción | Efecto |
|---|---|
| `RUTA` | Directorio que se analiza; por defecto, el actual |
| `-f`, `--format` | `terminal` (por defecto) o `json` |
| `-j`, `--jobs` | Número de hilos; por defecto, el paralelismo disponible |
| `--max-file-size` | Los archivos más grandes de estos bytes se omiten; por defecto, 1 MiB |
| `--hidden` | Analiza también archivos y carpetas ocultos |
| `--include-tests` | Busca secretos también en los archivos de pruebas (`tests/`, `*_test.*`, `fixtures/`…), que se omiten por defecto |
| `--no-history` | No lee la historia de Git |
| `--since`, `--until` | Ventana manual de la historia (`AAAA-MM-DD`; `--until` incluye el día entero) |
| `--max-commits` | Máximo de commits, los más recientes; por defecto, 5000 |
| `--half-life` | Días tras los cuales un cambio pesa la mitad; por defecto, 90 |
| `--max-files-per-commit` | Se ignoran los commits que tocan más archivos; por defecto, 50 |
| `--hotspot-threshold` | Percentil desde el que churn y complejidad son «altos» (0 a 1, sin incluirlos); por defecto, 0,90 |
| `--git-timeout` | Segundos que se espera a la lectura de la historia antes de darla por «no disponible» (`timed_out`); por defecto, 120; 0 lo desactiva |
| `--anonymize-authors` | Sustituye los nombres por `author-1`, `author-2`… |
| `--git-backend` | `git` (por defecto) o `gix`, si se compiló con `--features gix` |

Códigos de salida: `0` correcto (aunque haya archivos omitidos o no haya historia), `1` error fatal (por ejemplo, una ruta inexistente) y `2` error de uso.

Ejemplo de salida sobre este repositorio, tal como estaba al cerrar la fase 2 (recortada; las cifras de hoy son mayores):

```
debtscope 0.1.2

Language    Files   Code  Comments  Blank
----------  -----  -----  --------  -----
Rust           86  17486      1030   1595
JSON            3    455         0      1
Python         17    360        38     40
TypeScript     21    349        48     28
Java           14    306        34     21
Kotlin         15    237        41     24
...
Markdown       35      0      3383   1145
----------  -----  -----  --------  -----
Total         236  19813      4668   2927

Markers: 70 TODO, 9 FIXME, 7 HACK
Skipped files: none
Unrecognized files: 7

Cognitive complexity: 96.3 % of code files analyzed structurally (2 partial)
Most complex functions
Value  Location                                                  Function
-----  --------------------------------------------------------  -------------
   63  crates/core/src/analyze.rs:89                             classify_line
   43  crates/structure/src/engine.rs:211                        analyze_with
...
```

Sobre un repositorio de Git, el informe añade la historia (aquí, recortada):

```
History: 2026-12-09 .. 2026-12-11 (whole_history), half-life 90 days
Commits: 80 used, 2 discarded for touching more than 50 files
Quadrants: 8 hotspot, 11 active_simple, 13 complex_stable, 155 stable

Top hotspots by score
File                            Score  Churn  Commits     Complexity  Churn pct  Complexity pct  Quadrant
------------------------------  -----  -----  -------  -------------  ---------  --------------  --------
crates/core/src/analyze.rs      0.957  861.3        8   81 cognitive       0.98            0.98  hotspot
crates/structure/src/engine.rs  0.952  769.7        5   82 cognitive       0.97            0.99  hotspot
...
```

Con `--format json` se obtiene el mismo informe con totales por carpeta y por archivo. El formato está descrito en [`docs/report-schema.json`](report-schema.json), y la salida es idéntica byte a byte con cualquier número de hilos.

## Informe HTML

```sh
debtscope analyze . --format json > report.json
debtscope report report.json -o report.html
```

`report` lee el JSON de `analyze` (esquema 4, hasta 64 MiB; UTF-8 o UTF-16, que es lo que escribe `>` en el PowerShell 5 de Windows) y escribe un único archivo HTML, sin JavaScript ni recursos externos: resumen, *treemap* de las líneas de código coloreado por cuadrante, hotspots, autores, acoplamiento, complejidad, dependencias, secretos (siempre enmascarados) e higiene. Sin `-o` lo escribe por la salida estándar. Cada cuadrante se distingue por un patrón y una letra, no solo por el color.

## Funcionalidades en detalle

**Disponibles (fase 1)**
- Recorrido de un repositorio respetando `.gitignore` e `.ignore`, sin archivos ocultos ni enlaces simbólicos, con límite de tamaño y detección de binarios.
- Conteo de líneas de código, comentarios y en blanco para 16 lenguajes y formatos: Rust, TypeScript, JavaScript, Java, Kotlin, Swift, Python, Shell, Dockerfile, Makefile, YAML, TOML, JSON, HTML, CSS y Markdown.
- Marcadores `TODO`, `FIXME` y `HACK` dentro de comentarios, con archivo y línea.
- Totales por lenguaje, por carpeta y por archivo.
- Análisis en paralelo (`--jobs`) con salida determinista.
- Salida en terminal y en JSON versionado, con [esquema publicado](report-schema.json).
- Un archivo ilegible, binario, demasiado grande o que no es UTF-8 no detiene el análisis: se informa con su motivo.

**Disponibles (fase 2): historia de Git**
- Ventana de análisis `auto`: termina en el **último commit** (no en hoy), cubre 12 meses, se amplía hasta 100 commits y se limita a 5000. El informe indica la ventana y por qué.
- **Hotspots** con churn ponderado por edad (vida media de 90 días), percentiles, `score` y cuadrantes (`hotspot`, `active_simple`, `complex_stable`, `stable`; umbral 0,90), cada uno con su motivo en texto. La complejidad que entra es la cognitiva de la fase 3 (o, en los archivos sin gramática, las líneas de código, marcadas como aproximadas).
- **Autores:** número de autores, proporción del principal y *bus factor* por archivo; respeta `.mailmap`, excluye bots y puede anonimizar nombres. Los emails nunca salen en el informe.
- **Acoplamiento temporal:** archivos que cambian juntos, con las parejas de carpetas distintas destacadas.
- Se ignoran merges, commits que tocan más de 50 archivos, lockfiles, carpetas vendorizadas y archivos generados. Sin historia (no es un repositorio, falta `git`, se agotó el plazo...) el análisis sigue y lo indica.
- Dos adaptadores intercambiables: el programa `git` (por defecto) y la biblioteca `gix` (opcional), con una prueba que exige el mismo resultado ([ADR-0007](adr/0007-acceso-a-git.md)).

**Disponibles (fase 3): complejidad cognitiva con `tree-sitter`**
- **Complejidad cognitiva por función** (la métrica de SonarSource) para Rust, Python, TypeScript/TSX, JavaScript, Java, Kotlin y Swift. Cada archivo de código lleva su valor total y su peor función; el informe lista las 20 funciones más complejas del repositorio, cada una con sus líneas y su anidamiento máximo (estas dos cifras son informativas y no entran en ningún `score`).
- **Estructural o aproximado, nunca una cadena:** un archivo sin gramática (Shell, HTML, CSS, una gramática no compilada...) usa sus líneas de código como estimación y se marca como aproximado, con el motivo. El resumen indica el porcentaje de archivos analizados estructuralmente y cuántos son parciales (con errores de sintaxis: su valor es un mínimo fiable).
- Cada lenguaje es una **tabla de datos** que lee un único motor iterativo, de modo que añadir Java, Kotlin y Swift no tocó el motor ([ADR-0009](adr/0009-complejidad-cognitiva-con-tree-sitter-y-tablas.md)). Los totales publicados por SonarSource se reproducen exactamente; las diferencias deliberadas están en el [informe de verificación](../openspec/changes/fase-3/verify-report.md).
- Entrada no confiable: el análisis es iterativo (sin desbordar la pila con miles de niveles de anidamiento) y tiene un plazo de 5 s por archivo.

**Disponibles (fase 4, hitos 4.1 a 4.3): dependencias, secretos e higiene**
- **Dependencias** de Rust (`Cargo.toml`, `Cargo.lock`), Node (`package.json`, `package-lock.json` v1 a v3, `pnpm-lock.yaml` 6 y 9) y Python (`requirements.txt`, `pyproject.toml`: PEP 621, PEP 735 y Poetry), y, **por mejor esfuerzo** (marcadas `partial`), Gradle (`libs.versions.toml` y coordenadas de `build.gradle(.kts)`) y Swift (`Package.swift` y `Package.resolved`). Solo se lee texto: nunca se ejecuta un gestor de paquetes, un `build.rs`, un `setup.py` ni código del repositorio.
- Por manifiesto: cada dependencia con su tipo, origen, requisito y `pin` (`exact`, `range` o `any`), la versión que fija el lockfile y cuántas están **sin fijar y sin lockfile**; por lockfile, los **paquetes duplicados** con sus versiones. Un manifiesto roto, demasiado grande (más de 16 MiB) o de una versión de lockfile desconocida se informa como error y el análisis sigue. Una URL con credenciales nunca llega al informe.
- El conjunto `(nombre, versión)` de `Cargo.lock` y de `package-lock.json` coincide con `cargo metadata` y `npm ls` en todos los casos probados (`just oracle-deps <ruta>`).
- **Secretos**, siempre enmascarados: ocho formatos de alta confianza con prefijo conocido (AWS, GitHub, Slack, Stripe, Google, npm y PyPI), claves privadas (también en un JSON de una línea) y, con confianza media o baja, asignaciones a nombres como `api_key` o `db_password` de un valor que parece aleatorio. Se leen también los archivos ocultos (`.env`, `.npmrc`, `.github/`) y de cualquier extensión. Se ignoran las plantillas (`.env.example`), los archivos de pruebas (con `--include-tests` se incluyen), los lockfiles, los binarios, los generados y los valores de relleno (`changeme`, `xxxx`).
- **Supresión:** `debtscope:ignore` en la línea o en la anterior, o rutas en un `.debtscope-ignore` (sintaxis de `.gitignore`); los hallazgos suprimidos se cuentan en `suppressed`.
- **El valor de un secreto no sale nunca:** un hallazgo lleva su regla, ruta, línea y un valor enmascarado (`ghp_…[40]`, `RSA PRIVATE KEY block…[26 lines]`); una última barrera sustituye cualquier clave de formato fijo que aparezca en otra parte de la salida (una ruta, un nombre, un comentario, un mensaje de error). Las 8 reglas de alta confianza no dan ningún hallazgo en `ripgrep`, `cargo`, `tokio` ni en este repositorio.

- **Higiene** del repositorio, una lista de nueve comprobaciones de un punto cada una (README, licencia, guía de contribución, política de seguridad, pruebas, CI, `.gitignore`, lockfiles y archivos versionados que no deberían estarlo), con su puntuación `earned / possible` y el desglose: nunca un porcentaje suelto. El `.gitignore` se juzga con las reglas reales de Git (negaciones, anclajes, subcarpetas), no por su texto, y los archivos versionados salen de `git ls-files` con el mismo endurecimiento que el historial.
- **Privacidad:** sin `--online` no se hace ninguna petición de red y el binario por defecto no contiene ningún cliente HTTP (una prueba lo comprueba en el árbol de dependencias); el *stderr* nunca contiene contenido de archivos, manifiestos ni commits, y un texto dirigido a un agente de IA en un nombre de archivo, un commit o un manifiesto roto se trata solo como dato.

**Disponibles (fase 5): informe HTML, distribución y entrega**
- **Informe HTML autocontenido** (`debtscope report report.json -o report.html`): un solo archivo, sin JavaScript, sin recursos externos y con una política de contenido (`default-src 'none'`) que lo prohíbe. Nueve secciones, un *treemap* SVG generado en Rust (algoritmo *squarified*, área = líneas de código, cuadrante por patrón y letra, no solo por color) y listas largas en `<details>`. Todo dato del repositorio pasa por una única función de escape; una prueba mete una cadena hostil en cada campo de texto del esquema y comprueba que no nace ninguna etiqueta ni atributo.
- **Releases** desde una etiqueta `vX.Y.Z` con binarios de macOS arm64, Linux x86_64 y Windows x86_64 y sumas SHA-256 (`scripts/package-release.py`, con pruebas), y una [instalación en tres pasos](../README.es.md#instalación).
- **Integración continua del usuario:** [`examples/github-workflow.yml`](../examples/github-workflow.yml) y un workflow de *dogfooding* que analiza este repositorio, sube el HTML y lo publica en GitHub Pages si está activado.

**Trabajo futuro**
- Consulta opcional a registros con `--online` (REQ-14): se recortó de la fase 4; el binario por defecto no contiene ningún cliente HTTP.
- Firma y notarización de los binarios, y más lectores de dependencias (Go, Maven, NuGet).

## Limitaciones

- El conteo es heurístico y no interpreta lenguajes incrustados: el código de un bloque de Markdown o de un `<script>` se cuenta como parte del archivo que lo contiene.
- Frente a `tokei`, en un árbol real el conteo de JavaScript queda un 3 % por debajo en líneas de código, por errores de `tokei` en *bundles* grandes; el análisis y el método están documentados.
- El rendimiento se midió en una sola máquina y con la caché del sistema caliente.
- El umbral de hotspot por defecto es el percentil 0,90 (entre el 3 % y el 6 % de los archivos en `cargo`, `ripgrep` y `tokio`, medido con la complejidad cognitiva); se cambia con `--hotspot-threshold` ([ADR-0006](adr/0006-definicion-de-hotspot.md)).
- **Complejidad cognitiva:** no cuenta la recursión ni las excepciones del apéndice A de SonarSource; el código de pruebas cuenta (en `tokio`, 9 de sus 27 hotspots son pruebas o *benchmarks*); en Rust no se inspecciona el contenido de las macros; en Kotlin, una expresión con etiqueta (`run@ { }`) cuenta como un salto. Un archivo con errores de sintaxis sale como parcial y su valor es un mínimo. Una limitación de `tree-sitter-rust` (no admite una macro llamada `str!`) deja parciales muchos archivos de `cargo`. El plazo de 5 s por archivo no interrumpe la recuperación de errores al final del archivo; lo acota `--max-file-size` (1 MiB por defecto). Detalle en el [informe de verificación](../openspec/changes/fase-3/verify-report.md).
- **Rendimiento:** con los 2303 archivos de `cargo` (314 000 líneas de código) y sin historia, el análisis tarda 0,44 s con 8 hilos y 1,5 s con uno (la fase 2, 0,20 s y 0,35 s). La lectura de `git` domina el tiempo (en `cargo`, 1,4 s de 24 000 commits) y solo se leen los commits de la ventana ([ADR-0008](adr/0008-lectura-acotada-y-plazo-de-la-historia.md)).
- **Dependencias:** Gradle y Swift se leen por patrón (`partial`): no se resuelven variables, bucles ni `ext`. Un lockfile que no se lee (`yarn.lock`, `bun.lock`, `bun.lockb`, `npm-shrinkwrap.json`, `poetry.lock`, `uv.lock`, `pdm.lock`, `Pipfile.lock`, `gradle.lockfile`) deja sin versión resuelta a sus dependencias. Un `package-lock.json` cerca del límite de 16 MiB cuesta unos 135 MB de memoria por archivo y por hilo.
- **Higiene:** usa las rutas que recorre el análisis, que respeta `.gitignore`, `.ignore` y el ignore global del usuario (el resultado puede variar de una máquina a otra, y con `--hidden` entran las cachés de herramientas); los manifiestos rotos o de carpetas de pruebas no cuentan para `lockfiles`; `yarn.lock` y `bun.lock` cuentan como lockfile de Node aunque no se lean.
- **Secretos:** la regla de entropía solo mira literales entre comillas (`api_key = "…"`) y no se puede ocultar en el texto copiado de un comentario (un `// TODO: api_key = "…"` saldría en `markers`); las reglas de formato fijo sí se ocultan en cualquier parte de la salida. Los archivos con `@generated`, `DO NOT EDIT` o `Code generated` en las diez primeras líneas no se examinan, y los que ignoran `.gitignore`, `.ignore` o el ignore global del usuario tampoco (un `.env` incluido en el `.gitignore` no se mira: no está en el repositorio). Un nombre de archivo que no es UTF-8 se informa como ilegible y no se lee. Las carpetas de caché de herramientas (`.venv`, `.gradle`, `.idea`, `.cache`…) no se recorren sin `--hidden`; con `--hidden` sí, y entonces sus manifiestos y archivos de prueba cuentan también para las dependencias y la higiene.
- **Informe HTML:** es de una sola página y sin JavaScript: no hay filtros ni ordenación (para eso están las listas en `<details>` y el JSON); las tablas largas enseñan 20 filas y hasta 200 en el desplegable; el *treemap* dibuja como mucho 300 archivos y agrupa el resto; el contraste se calculó con la fórmula WCAG sobre la paleta y no se probó con un lector de pantalla; se revisó en Chromium de 360 a 1920 px, pero no en Safari ni Firefox ni en un móvil real. En pantallas estrechas las tablas y el *treemap* se desplazan en horizontal, y los *tooltips* del *treemap* no se ven al tocar. Los binarios no están firmados ni notarizados.
- Los commits que comparten el tiempo del último del tope pueden elegirse de forma distinta según el adaptador.
