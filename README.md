# debtscope

Herramienta de línea de comandos, escrita en Rust, que analiza un repositorio y explica **dónde se concentra su deuda técnica**: hotspots (archivos que cambian mucho y son complejos), propiedad del código, acoplamiento temporal, complejidad cognitiva, dependencias, secretos expuestos e higiene del repositorio. Funciona en local y sin red por defecto.

> **Estado:** fases 0 a 5 completadas (la consulta a registros, `--online`, se recortó). `debtscope analyze` cuenta líneas por lenguaje, calcula la complejidad cognitiva de cada función en Rust, Python, TypeScript/JavaScript, Java, Kotlin y Swift, lee las dependencias, busca secretos (siempre enmascarados), puntúa la higiene del repositorio y, si el directorio es un repositorio de Git, calcula hotspots, autores y acoplamiento temporal; emite el informe en terminal y JSON, y `debtscope report` lo convierte en un HTML autocontenido. Enlaces a las [slides](docs/entrega/slides.md), al [guion del vídeo](docs/entrega/guion-video.md) y a la [demo](#entrega) más abajo.

## Funcionalidades

**Disponibles (fase 1)**
- Recorrido de un repositorio respetando `.gitignore` e `.ignore`, sin archivos ocultos ni enlaces simbólicos, con límite de tamaño y detección de binarios.
- Conteo de líneas de código, comentarios y en blanco para 16 lenguajes y formatos: Rust, TypeScript, JavaScript, Java, Kotlin, Swift, Python, Shell, Dockerfile, Makefile, YAML, TOML, JSON, HTML, CSS y Markdown.
- Marcadores `TODO`, `FIXME` y `HACK` dentro de comentarios, con archivo y línea.
- Totales por lenguaje, por carpeta y por archivo.
- Análisis en paralelo (`--jobs`) con salida determinista.
- Salida en terminal y en JSON versionado, con [esquema publicado](docs/report-schema.json).
- Un archivo ilegible, binario, demasiado grande o que no es UTF-8 no detiene el análisis: se informa con su motivo.

**Disponibles (fase 2): historia de Git**
- Ventana de análisis `auto`: termina en el **último commit** (no en hoy), cubre 12 meses, se amplía hasta 100 commits y se limita a 5000. El informe indica la ventana y por qué.
- **Hotspots** con churn ponderado por edad (vida media de 90 días), percentiles, `score` y cuadrantes (`hotspot`, `active_simple`, `complex_stable`, `stable`; umbral 0,90), cada uno con su motivo en texto. La complejidad que entra es la cognitiva de la fase 3 (o, en los archivos sin gramática, las líneas de código, marcadas como aproximadas).
- **Autores:** número de autores, proporción del principal y *bus factor* por archivo; respeta `.mailmap`, excluye bots y puede anonimizar nombres. Los emails nunca salen en el informe.
- **Acoplamiento temporal:** archivos que cambian juntos, con las parejas de carpetas distintas destacadas.
- Se ignoran merges, commits que tocan más de 50 archivos, lockfiles, carpetas vendorizadas y archivos generados. Sin historia (no es un repositorio, falta `git`, se agotó el plazo...) el análisis sigue y lo indica.
- Dos adaptadores intercambiables: el programa `git` (por defecto) y la biblioteca `gix` (opcional), con una prueba que exige el mismo resultado ([ADR-0007](docs/adr/0007-acceso-a-git.md)).

**Disponibles (fase 3): complejidad cognitiva con `tree-sitter`**
- **Complejidad cognitiva por función** (la métrica de SonarSource) para Rust, Python, TypeScript/TSX, JavaScript, Java, Kotlin y Swift. Cada archivo de código lleva su valor total y su peor función; el informe lista las 20 funciones más complejas del repositorio, cada una con sus líneas y su anidamiento máximo (estas dos cifras son informativas y no entran en ningún `score`).
- **Estructural o aproximado, nunca una cadena:** un archivo sin gramática (Shell, HTML, CSS, una gramática no compilada...) usa sus líneas de código como estimación y se marca como aproximado, con el motivo. El resumen indica el porcentaje de archivos analizados estructuralmente y cuántos son parciales (con errores de sintaxis: su valor es un mínimo fiable).
- Cada lenguaje es una **tabla de datos** que lee un único motor iterativo, de modo que añadir Java, Kotlin y Swift no tocó el motor ([ADR-0009](docs/adr/0009-complejidad-cognitiva-con-tree-sitter-y-tablas.md)). Los totales publicados por SonarSource se reproducen exactamente; las diferencias deliberadas están en el [informe de verificación](openspec/changes/fase-3/verify-report.md).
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
- **Releases** desde una etiqueta `vX.Y.Z` con binarios de macOS arm64, Linux x86_64 y Windows x86_64 y sumas SHA-256 (`scripts/package-release.py`, con pruebas), y una [instalación en tres pasos](#instalación).
- **Integración continua del usuario:** [`examples/github-workflow.yml`](examples/github-workflow.yml) y un workflow de *dogfooding* que analiza este repositorio, sube el HTML y lo publica en GitHub Pages si está activado.

**Trabajo futuro**
- Consulta opcional a registros con `--online` (REQ-14): se recortó de la fase 4; el binario por defecto no contiene ningún cliente HTTP.
- Firma y notarización de los binarios, y más lectores de dependencias (Go, Maven, NuGet).

## Instalación

Con un binario de la [página de releases](https://github.com/MFMCode/debtscope/releases) (macOS arm64, Linux x86_64, Windows x86_64):

1. Descarga `debtscope-<versión>-<destino>.tar.gz` (`.zip` en Windows) y el archivo `SHA256SUMS` de la misma release.
2. Comprueba la suma: `shasum -a 256 -c SHA256SUMS --ignore-missing` (en Linux, `sha256sum -c SHA256SUMS --ignore-missing`; en Windows, `Get-FileHash` y compara con la línea del archivo).
3. Descomprime (`tar -xzf debtscope-<versión>-<destino>.tar.gz`, que crea una carpeta con el mismo nombre), entra en ella y ejecuta `./debtscope analyze .`; mueve el binario a una carpeta de tu `PATH` si quieres usarlo desde cualquier sitio.

Los binarios no están firmados ni notarizados. En macOS, si Gatekeeper bloquea la primera ejecución: `xattr -d com.apple.quarantine ./debtscope` (dentro de esa carpeta).

Desde el código, con [Rust](https://rustup.rs) 1.100 o superior (y, en macOS, las Xcode Command Line Tools): `cargo install --git https://github.com/MFMCode/debtscope --locked debtscope-cli`.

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

Con `--format json` se obtiene el mismo informe con totales por carpeta y por archivo. El formato está descrito en [`docs/report-schema.json`](docs/report-schema.json), y la salida es idéntica byte a byte con cualquier número de hilos.

### Informe HTML

```sh
debtscope analyze . --format json > report.json
debtscope report report.json -o report.html
```

`report` lee el JSON de `analyze` (esquema 4, hasta 64 MiB; UTF-8 o UTF-16, que es lo que escribe `>` en el PowerShell 5 de Windows) y escribe un único archivo HTML, sin JavaScript ni recursos externos: resumen, *treemap* de las líneas de código coloreado por cuadrante, hotspots, autores, acoplamiento, complejidad, dependencias, secretos (siempre enmascarados) e higiene. Sin `-o` lo escribe por la salida estándar. Cada cuadrante se distingue por un patrón y una letra, no solo por el color.

## Stack

Rust (edición 2024, toolchain fijado en [`rust-toolchain.toml`](rust-toolchain.toml)), `clap`, `ignore`, `rayon`, `serde`, `serde_json` y `anyhow`. `gix` (opcional) para leer la historia sin el programa `git`. `tree-sitter` con una gramática por lenguaje para la complejidad. La justificación está en [ADR-0001](docs/adr/0001-stack-y-entrega.md).

## Instalación y ejecución (desarrollo)

Requisitos: [Rust mediante `rustup`](https://rustup.rs) y `git` (para leer la historia; sin él el análisis funciona, sin historia). El archivo `rust-toolchain.toml` instala la versión correcta automáticamente. En macOS hacen falta además las herramientas de línea de comandos de Xcode (`xcode-select --install`).

```sh
cargo run --release -p debtscope-cli -- analyze .
```

Herramientas opcionales para desarrollar: [`just`](https://github.com/casey/just), `cargo-nextest`, `cargo-deny`, `cargo-llvm-cov` y, para comparar con el oráculo, [`tokei`](https://github.com/XAMPPRocky/tokei) 15.0.0.

| Tarea | Con `just` | Con `cargo` |
|---|---|---|
| Comprobar todo | `just check` | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo nextest run --workspace --all-features` |
| Pruebas | `just test` | `cargo nextest run --workspace` |
| Licencias y avisos | `just deny` | `cargo deny check` |
| Cobertura | `just coverage` | `cargo llvm-cov nextest --workspace` |
| Benchmark | `just bench` | `cargo bench -p debtscope-scan` y `cargo bench -p debtscope-core --bench history` |
| Comparar con `tokei` | `just oracle <ruta>` | `ORACLE_PATH=<ruta> cargo test -p debtscope-scan --test oracle live_comparison_with_tokei -- --ignored --nocapture` |
| Comparar la historia con `git log --name-only` | `just oracle-history <ruta>` | `ORACLE_PATH=<ruta> cargo test -p debtscope-cli --test history_oracle live_history_comparison -- --ignored --nocapture` |
| Comparar los adaptadores `git` y `gix` | `just differential <ruta>` | `ORACLE_PATH=<ruta> cargo test -p debtscope-history --features gix,testing --test differential live_differential_comparison --release -- --ignored --nocapture` |

Sin `cargo-nextest` se pueden ejecutar las pruebas con `cargo test --workspace`.

### Compilar con menos gramáticas

La complejidad cognitiva usa una gramática de `tree-sitter` por lenguaje, y cada una pesa entre 0,5 y 4,3 MB en el binario. Todas están activas por defecto; se puede elegir cuáles compilar con una *feature* de Cargo por gramática (`rust`, `python`, `typescript`, `javascript`, `java`, `kotlin` y `swift`; `typescript` incluye también TSX):

```sh
# solo Rust y Python
cargo build --release -p debtscope-cli --no-default-features --features rust,python
```

Los archivos de un lenguaje cuya gramática no se compiló no se pierden: se cuentan igual y su complejidad pasa a ser aproximada, con el motivo `feature_disabled` en el informe. La CI prueba cada gramática sola y ninguna; en local, `just grammars` repite esa matriz.

Peso medido (*release* desde cero; `just sizes` lo repite): sin gramáticas el binario ocupa de 2,8 a 3,3 MiB y con las siete, de 15,3 a 15,8 MiB según el sistema (macOS, Linux, Windows). Cada gramática añade Swift 4,1 MiB, Kotlin 3,4, TypeScript con TSX 2,9, Rust 1,2, y Python, JavaScript y Java de 0,5 a 0,6, en los tres sistemas. El tiempo de compilación apenas cambia (en macOS, de 17 s a 19 s con 8 núcleos).

## Estructura

```
crates/
  core/    Dominio puro (debtscope-core): lenguajes, contador, informe, ventana, churn, hotspots, autores y acoplamiento
  scan/    Recorrido, lectura con límites y paralelismo (debtscope-scan); oráculo y benchmark
  structure/ Complejidad cognitiva con `tree-sitter`, dirigida por tablas por lenguaje (debtscope-structure)
  deps/    Lectores de manifiestos y lockfiles: Rust, Node, Python, Gradle y Swift (debtscope-deps)
  secrets/ Reglas de secretos, relleno, entropía y ocultación de la salida (debtscope-secrets)
  history/ Adaptadores de historia de Git: `git` CLI y `gix` opcional (debtscope-history)
  report/  Salidas en terminal, JSON y HTML autocontenido con *treemap* SVG (debtscope-report)
  cli/     Binario `debtscope`; contiene también las pruebas de reglas del repositorio
docs/
  spec.md                       Especificación y requisitos
  report-schema.json            Esquema del informe JSON
  adr/                          Decisiones de arquitectura
  implemented-requirements.txt  Requisitos con implementación y prueba obligatoria
  bitacora.md                   Registro del trabajo con agentes de IA
openspec/changes/               Propuesta, especificación, diseño, tareas y verificación de cada fase
.github/workflows/              CI (Ubuntu, macOS y Windows), mutación, tamaño por gramática, release y dogfooding
examples/                       Workflow de ejemplo para repositorios de terceros
scripts/                        grammar-sizes.py, check-verify-report.py y package-release.py (con pruebas)
docs/entrega/                   Slides y guion del vídeo
.agents/skills/                 Skills del proyecto para agentes (añadir lenguaje, ecosistema, regla de secreto, ADR)
```

El crate `registry` (consulta opcional a registros) no existe: `--online` se recortó ([ADR-0010](docs/adr/0010-dependencias-secretos-e-higiene.md)).

## Calidad

- Formato, `clippy` con avisos como errores y pruebas en Ubuntu, macOS y Windows.
- `cargo-deny`: licencias, avisos de seguridad y fuentes de dependencias.
- Cobertura del 98 % de las líneas, medida con `cargo-llvm-cov` y publicada como artefacto de la CI.
- Mutación (`cargo-mutants`): sin mutantes supervivientes en las pasadas de cada fase (ver sus informes de verificación); en `core`, además, de forma informativa en los pull requests.
- **Oráculo `tokei`:** un corpus de 26 archivos se compara archivo a archivo con la salida de `tokei` 15.0.0, y cada diferencia está documentada y verificada a mano ([`KNOWN_DIFFERENCES.md`](crates/scan/tests/oracle/KNOWN_DIFFERENCES.md)).
- Reglas del repositorio comprobadas como pruebas: dependencias permitidas de `core`, toolchain y lockfile fijados, y trazabilidad requisito → prueba.
- **Oráculos de la historia:** los 10 archivos con más commits se comparan con `git log --name-only`, y los dos adaptadores (`git` y `gix`) con una prueba diferencial que cubre renombrados, merges, binarios, enlaces y submódulos, además de repositorios reales (`ripgrep`, `cargo`).
- **Oráculos de la complejidad:** los totales publicados por SonarSource, un recorrido recursivo independiente contra el que se comparan programas aleatorios de los 8 lenguajes, y una comparación informativa con `rust-code-analysis` (coinciden el 84–92 % de los archivos Rust de `ripgrep`, `tokio` y `cargo`). Las tablas de lenguaje se prueban quitando una fila cada vez: si ninguna prueba falla, la fila sobra.
- Informe de verificación de cada fase, por ejemplo el de la [fase 1](openspec/changes/fase-1/verify-report.md), el de la [fase 2](openspec/changes/fase-2/verify-report.md) y el de la [fase 3](openspec/changes/fase-3/verify-report.md).

## Comparación con otras herramientas

| Herramienta | Qué hace bien | Qué no hace (y debtscope sí) |
|---|---|---|
| [`tokei`](https://github.com/XAMPPRocky/tokei), [`scc`](https://github.com/boyter/scc), [`cloc`](https://github.com/AlDanial/cloc) | Contar líneas por lenguaje, muy deprisa y con muchos más lenguajes | Complejidad cognitiva por función, historia, secretos, dependencias ni higiene. `tokei` es el oráculo del conteo de líneas de debtscope |
| [`rust-code-analysis`](https://github.com/mozilla/rust-code-analysis) | Métricas por función (cognitiva, ciclomática, Halstead…) con `tree-sitter` | Cruzarlas con la historia para decir *dónde* duele, ni el resto de bloques. Se usa como comparación informativa (coinciden el 84–92 % de los archivos Rust) |
| [`gitleaks`](https://github.com/gitleaks/gitleaks) | Buscar secretos, también en **toda la historia** de Git, con cientos de reglas | debtscope solo mira el árbol de trabajo y con pocas reglas; a cambio enmascara siempre el valor (y lo vuelve a ocultar en la salida) y lo une al resto del informe |
| CodeScene, `code-maat` | Hotspots y acoplamiento temporal a partir de la historia | debtscope es local, de código abierto y calcula además complejidad por función, dependencias, secretos e higiene en un único binario |

La contribución de debtscope no es ningún bloque aislado, sino **juntar en una sola pasada, sin red y con salida determinista**, la composición, los hotspots, la complejidad, las dependencias, los secretos y la higiene.

## Trazabilidad requisito → prueba

Cada requisito implementado de [`docs/spec.md`](docs/spec.md) tiene pruebas cuyo nombre empieza por su identificador (`req_NN_…`); una prueba de integración comprueba que ninguno se quede sin ellas. Recuento a la entrega:

| Requisito | Pruebas | Una de ellas |
|---|---:|---|
| REQ-01 Recorrido del repositorio | 19 | `req_01_a_missing_root_is_a_fatal_error` |
| REQ-02 Conteo de líneas | 39 | `req_02_aggregates_totals_by_language_and_by_directory` |
| REQ-03 TODO, FIXME y HACK | 8 | `req_03_finds_markers_after_code_and_inside_block_comments` |
| REQ-04 Salidas | 27 | `req_04_an_empty_report_says_so_and_reports_zero_everything_else` |
| REQ-05 Paralelismo | 3 | `req_05_results_do_not_depend_on_the_number_of_threads_and_follow_path_order` |
| REQ-06 Historia Git y ventana dinámica | 117 | `req_06_a_commit_with_files_is_parsed_with_author_time_and_counts` |
| REQ-07 Churn y hotspots | 60 | `req_07_a_commit_after_the_window_end_is_not_given_extra_weight` |
| REQ-08 Autores y propiedad | 19 | `req_08_a_file_reports_authors_top_share_and_bus_factor_ignoring_bots` |
| REQ-09 Acoplamiento temporal | 15 | `req_09_a_pair_with_fewer_than_five_shared_commits_is_not_reported` |
| REQ-10 Complejidad cognitiva | 81 | `req_10_a_disabled_grammar_is_reported_as_such_for_its_files_only` |
| REQ-11 Estructural frente a aproximado | 33 | `req_11_a_parsed_structure_is_structural_and_drops_the_top_list` |
| REQ-12 Métricas extra por función | 13 | `req_12_a_flat_function_has_nesting_one_and_methods_are_measured_apart` |
| REQ-13 Dependencias | 237 | `req_13_a_bare_dependency_with_several_versions_in_the_lockfile_is_not_resolved` |
| REQ-15 Secretos | 88 | `req_15_a_block_kind_is_only_uppercase_letters_and_spaces` |
| REQ-16 Higiene del repositorio | 49 | `req_16_a_failed_listing_is_a_fail_not_a_not_applicable` |
| REQ-17 Informe HTML | 87 | `req_17_hostile_text_in_every_field_stays_inert` |
| REQ-18 Robustez | 51 | `req_18_a_cap_reached_before_the_deadline_is_not_a_timeout` |
| REQ-19 Privacidad y red | 6 | `req_19_text_aimed_at_an_agent_is_only_data_and_changes_no_behavior` |
| REQ-20 Distribución | 2 | `req_20_the_release_workflow_builds_three_targets_and_only_publish_can_write` |
| REQ-21 Workflows de usuario y *dogfooding* | 1 | `req_21_the_example_and_the_dogfooding_workflows_analyze_with_full_history` |

REQ-14 (`--online`) no está implementado: se recortó. Los requisitos no funcionales RNF-05 (dependencias permitidas de `core`) y RNF-07 (toolchain y lockfile fijados) también son pruebas. Las decisiones están en los [ADR](#documentación).

## Entrega

| Entregable | Estado |
|---|---|
| Repositorio público | <https://github.com/MFMCode/debtscope> |
| Slides | [PDF](docs/entrega/slides.pdf) (fuente en Markdown para [Marp](https://marp.app/): [`docs/entrega/slides.md`](docs/entrega/slides.md)) |
| Guion del vídeo (5–8 min) | [`docs/entrega/guion-video.md`](docs/entrega/guion-video.md) |
| Vídeo | Adjuntado en el formulario de entrega del TFM (no se publica) |
| Demo (informe HTML de este repositorio) | <https://mfmcode.github.io/debtscope/> (publicada por el workflow de *dogfooding* tras cada release) |
| Release con binarios | [`v0.1.2`](https://github.com/MFMCode/debtscope/releases/tag/v0.1.2): macOS arm64, Linux x86_64 y Windows x86_64, con `SHA256SUMS` |

## Limitaciones

- El conteo es heurístico y no interpreta lenguajes incrustados: el código de un bloque de Markdown o de un `<script>` se cuenta como parte del archivo que lo contiene.
- Frente a `tokei`, en un árbol real el conteo de JavaScript queda un 3 % por debajo en líneas de código, por errores de `tokei` en *bundles* grandes; el análisis y el método están documentados.
- El rendimiento se midió en una sola máquina y con la caché del sistema caliente.
- El umbral de hotspot por defecto es el percentil 0,90 (entre el 3 % y el 6 % de los archivos en `cargo`, `ripgrep` y `tokio`, medido con la complejidad cognitiva); se cambia con `--hotspot-threshold` ([ADR-0006](docs/adr/0006-definicion-de-hotspot.md)).
- **Complejidad cognitiva:** no cuenta la recursión ni las excepciones del apéndice A de SonarSource; el código de pruebas cuenta (en `tokio`, 9 de sus 27 hotspots son pruebas o *benchmarks*); en Rust no se inspecciona el contenido de las macros; en Kotlin, una expresión con etiqueta (`run@ { }`) cuenta como un salto. Un archivo con errores de sintaxis sale como parcial y su valor es un mínimo. Una limitación de `tree-sitter-rust` (no admite una macro llamada `str!`) deja parciales muchos archivos de `cargo`. El plazo de 5 s por archivo no interrumpe la recuperación de errores al final del archivo; lo acota `--max-file-size` (1 MiB por defecto). Detalle en el [informe de verificación](openspec/changes/fase-3/verify-report.md).
- **Rendimiento:** con los 2303 archivos de `cargo` (314 000 líneas de código) y sin historia, el análisis tarda 0,44 s con 8 hilos y 1,5 s con uno (la fase 2, 0,20 s y 0,35 s). La lectura de `git` domina el tiempo (en `cargo`, 1,4 s de 24 000 commits) y solo se leen los commits de la ventana ([ADR-0008](docs/adr/0008-lectura-acotada-y-plazo-de-la-historia.md)).
- **Dependencias:** Gradle y Swift se leen por patrón (`partial`): no se resuelven variables, bucles ni `ext`. Un lockfile que no se lee (`yarn.lock`, `bun.lock`, `bun.lockb`, `npm-shrinkwrap.json`, `poetry.lock`, `uv.lock`, `pdm.lock`, `Pipfile.lock`, `gradle.lockfile`) deja sin versión resuelta a sus dependencias. Un `package-lock.json` cerca del límite de 16 MiB cuesta unos 135 MB de memoria por archivo y por hilo.
- **Higiene:** usa las rutas que recorre el análisis, que respeta `.gitignore`, `.ignore` y el ignore global del usuario (el resultado puede variar de una máquina a otra, y con `--hidden` entran las cachés de herramientas); los manifiestos rotos o de carpetas de pruebas no cuentan para `lockfiles`; `yarn.lock` y `bun.lock` cuentan como lockfile de Node aunque no se lean.
- **Secretos:** la regla de entropía solo mira literales entre comillas (`api_key = "…"`) y no se puede ocultar en el texto copiado de un comentario (un `// TODO: api_key = "…"` saldría en `markers`); las reglas de formato fijo sí se ocultan en cualquier parte de la salida. Los archivos con `@generated`, `DO NOT EDIT` o `Code generated` en las diez primeras líneas no se examinan, y los que ignoran `.gitignore`, `.ignore` o el ignore global del usuario tampoco (un `.env` incluido en el `.gitignore` no se mira: no está en el repositorio). Un nombre de archivo que no es UTF-8 se informa como ilegible y no se lee. Las carpetas de caché de herramientas (`.venv`, `.gradle`, `.idea`, `.cache`…) no se recorren sin `--hidden`; con `--hidden` sí, y entonces sus manifiestos y archivos de prueba cuentan también para las dependencias y la higiene.
- **Informe HTML:** es de una sola página y sin JavaScript: no hay filtros ni ordenación (para eso están las listas en `<details>` y el JSON); las tablas largas enseñan 20 filas y hasta 200 en el desplegable; el *treemap* dibuja como mucho 300 archivos y agrupa el resto; el contraste se calculó con la fórmula WCAG sobre la paleta y no se probó con un lector de pantalla; se revisó en Chromium de 360 a 1920 px, pero no en Safari ni Firefox ni en un móvil real. En pantallas estrechas las tablas y el *treemap* se desplazan en horizontal, y los *tooltips* del *treemap* no se ven al tocar. Los binarios no están firmados ni notarizados.
- Los commits que comparten el tiempo del último del tope pueden elegirse de forma distinta según el adaptador.

## Documentación

- [Guía del código](docs/guia-del-codigo.md): la estructura del proyecto explicada parte por parte, para quien no conoce Rust
- [Especificación](docs/spec.md)
- [ADR-0001: stack y entrega](docs/adr/0001-stack-y-entrega.md)
- [ADR-0002: arquitectura modular y puertos](docs/adr/0002-arquitectura-modular-y-puertos.md)
- [ADR-0003: cómo se cuenta una línea y cómo se valida](docs/adr/0003-conteo-de-lineas-y-oraculo.md)
- [ADR-0004: el informe JSON como contrato versionado](docs/adr/0004-informe-json-como-contrato.md)
- [ADR-0005: recorrido secuencial y análisis en paralelo](docs/adr/0005-recorrido-secuencial-y-analisis-paralelo.md)
- [ADR-0006: definición de hotspot](docs/adr/0006-definicion-de-hotspot.md)
- [ADR-0007: acceso a Git](docs/adr/0007-acceso-a-git.md)
- [ADR-0008: lectura acotada de la historia y plazo](docs/adr/0008-lectura-acotada-y-plazo-de-la-historia.md)
- [ADR-0009: complejidad cognitiva con `tree-sitter` y tablas por lenguaje](docs/adr/0009-complejidad-cognitiva-con-tree-sitter-y-tablas.md)
- [ADR-0010: dependencias, secretos e higiene](docs/adr/0010-dependencias-secretos-e-higiene.md) y el [modelo de amenazas](docs/threat-model.md)
- [Esquema del informe JSON](docs/report-schema.json)
- [Verificación de la fase 1](openspec/changes/fase-1/verify-report.md)
- [Verificación de la fase 2](openspec/changes/fase-2/verify-report.md) y de sus [mejoras](openspec/changes/fase-2-mejoras/verify-report.md)
- [Verificación de la fase 3](openspec/changes/fase-3/verify-report.md)
- [Verificación de la fase 4](openspec/changes/fase-4/verify-report.md)
- [Verificación de la fase 5](openspec/changes/fase-5/verify-report.md)
- [ADR-0011: informe HTML sin JavaScript generado desde el JSON](docs/adr/0011-informe-html-desde-el-json.md)
- [ADR-0012: estrategia de desarrollo con agentes de IA](docs/adr/0012-estrategia-de-agentes.md)
- [ADR-0013: recortes y desviaciones de la spec al cierre](docs/adr/0013-recortes-y-desviaciones-al-cierre.md)
- [Registro de cambios](CHANGELOG.md)
- Slides ([PDF](docs/entrega/slides.pdf) y [fuente](docs/entrega/slides.md)) y [guion del vídeo](docs/entrega/guion-video.md)
- [Bitácora del trabajo con agentes de IA](docs/bitacora.md)
- [Reglas para agentes](AGENTS.md) y [skills del proyecto](.agents/skills)

## Licencia

[MIT](LICENSE)
