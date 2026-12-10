# debtscope

Herramienta de línea de comandos, escrita en Rust, que analiza un repositorio y explica **dónde se concentra su deuda técnica**: hotspots (archivos que cambian mucho y son complejos), propiedad del código, acoplamiento temporal, complejidad cognitiva, dependencias, secretos expuestos e higiene del repositorio. Funciona en local y sin red por defecto.

> **Estado:** fases 0 a 2 completadas. `debtscope analyze` cuenta líneas por lenguaje y, si el directorio es un repositorio de Git, calcula hotspots, autores y acoplamiento temporal; emite el informe en terminal y JSON. Las demás funcionalidades se implementan por fases; ver el plan en [`docs/spec.md`](docs/spec.md), sección 11.

## Funcionalidades

**Disponibles (fase 1)**
- Recorrido de un repositorio respetando `.gitignore` e `.ignore`, sin archivos ocultos ni enlaces simbólicos, con límite de tamaño y detección de binarios.
- Conteo de líneas de código, comentarios y en blanco para 14 lenguajes y formatos: Rust, TypeScript, JavaScript, Java, Python, Shell, Dockerfile, Makefile, YAML, TOML, JSON, HTML, CSS y Markdown.
- Marcadores `TODO`, `FIXME` y `HACK` dentro de comentarios, con archivo y línea.
- Totales por lenguaje, por carpeta y por archivo.
- Análisis en paralelo (`--jobs`) con salida determinista.
- Salida en terminal y en JSON versionado, con [esquema publicado](docs/report-schema.json).
- Un archivo ilegible, binario, demasiado grande o que no es UTF-8 no detiene el análisis: se informa con su motivo.

**Disponibles (fase 2): historia de Git**
- Ventana de análisis `auto`: termina en el **último commit** (no en hoy), cubre 12 meses, se amplía hasta 100 commits y se limita a 5000. El informe indica la ventana y por qué.
- **Hotspots** con churn ponderado por edad (vida media de 90 días), percentiles, `score` y cuadrantes (`hotspot`, `active_simple`, `complex_stable`, `stable`; umbral 0,90), cada uno con su motivo en texto. En esta fase la complejidad es aproximada (líneas de código); la fase 3 añadirá la estructural.
- **Autores:** número de autores, proporción del principal y *bus factor* por archivo; respeta `.mailmap`, excluye bots y puede anonimizar nombres. Los emails nunca salen en el informe.
- **Acoplamiento temporal:** archivos que cambian juntos, con las parejas de carpetas distintas destacadas.
- Se ignoran merges, commits que tocan más de 50 archivos, lockfiles, carpetas vendorizadas y archivos generados. Sin historia (no es un repositorio, falta `git`, se agotó el plazo...) el análisis sigue y lo indica.
- Dos adaptadores intercambiables: el programa `git` (por defecto) y la biblioteca `gix` (opcional), con una prueba que exige el mismo resultado ([ADR-0007](docs/adr/0007-acceso-a-git.md)).

**Previstas (fases 3 a 5)**
- Complejidad cognitiva por función con `tree-sitter`.
- Dependencias, secretos (siempre enmascarados) e higiene.
- Informe HTML autocontenido.

## Uso

```sh
debtscope analyze [RUTA] [--format terminal|json] [--jobs N] [--max-file-size BYTES] [--hidden]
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

Ejemplo de salida sobre este repositorio:

```
debtscope 0.1.0

Language    Files  Code  Comments  Blank
----------  -----  ----  --------  -----
Rust           25  3755       211    385
JSON            3   144         0      1
TOML            8   130         4     23
...
Markdown       14     0      1136    360
----------  -----  ----  --------  -----
Total          64  4120      1387    784

Markers: ...
Skipped files: none
Unrecognized files: 5
```

Sobre un repositorio de Git, el informe añade la historia (aquí, recortada):

```
History: 2026-12-09 .. 2026-12-10 (whole_history), half-life 90 days
Commits: 42 used, 2 discarded for touching more than 50 files
Quadrants: 6 hotspot, 0 active_simple, 0 complex_stable, 50 stable

Top hotspots by score
File                        Score  Churn  Commits  Complexity  Churn pct  Complexity pct  Quadrant
--------------------------  -----  -----  -------  ----------  ---------  --------------  --------
crates/core/src/analyze.rs  0.982  810.4        6     676 loc       0.99            0.99  hotspot
...
```

Con `--format json` se obtiene el mismo informe con totales por carpeta y por archivo. El formato está descrito en [`docs/report-schema.json`](docs/report-schema.json), y la salida es idéntica byte a byte con cualquier número de hilos.

## Stack

Rust (edición 2024, toolchain fijado en [`rust-toolchain.toml`](rust-toolchain.toml)), `clap`, `ignore`, `rayon`, `serde`, `serde_json` y `anyhow`. `gix` (opcional) para leer la historia sin el programa `git`. Más adelante, `tree-sitter` y `askama`. La justificación está en [ADR-0001](docs/adr/0001-stack-y-entrega.md).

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

## Estructura

```
crates/
  core/    Dominio puro (debtscope-core): lenguajes, contador, informe, ventana, churn, hotspots, autores y acoplamiento
  scan/    Recorrido, lectura con límites y paralelismo (debtscope-scan); oráculo y benchmark
  structure/ Complejidad cognitiva con `tree-sitter`, dirigida por tablas por lenguaje (debtscope-structure)
  history/ Adaptadores de historia de Git: `git` CLI y `gix` opcional (debtscope-history)
  report/  Salidas en terminal y JSON (debtscope-report)
  cli/     Binario `debtscope`; contiene también las pruebas de reglas del repositorio
docs/
  spec.md                       Especificación y requisitos
  report-schema.json            Esquema del informe JSON
  adr/                          Decisiones de arquitectura
  implemented-requirements.txt  Requisitos con implementación y prueba obligatoria
  bitacora.md                   Registro del trabajo con agentes de IA
openspec/changes/               Propuesta, especificación, diseño, tareas y verificación de cada fase
.github/workflows/              CI (Ubuntu, macOS y Windows) y mutación
```

Los demás crates (`deps`, `secrets`, `registry`) se crean cuando empieza su fase.

## Calidad

- Formato, `clippy` con avisos como errores y pruebas en Ubuntu, macOS y Windows.
- `cargo-deny`: licencias, avisos de seguridad y fuentes de dependencias.
- Cobertura del 98 % de las líneas, medida con `cargo-llvm-cov` y publicada como artefacto de la CI.
- Mutación (`cargo-mutants`): sin mutantes supervivientes en los cinco crates; en `core`, además, de forma informativa en los pull requests.
- **Oráculo `tokei`:** un corpus de 26 archivos se compara archivo a archivo con la salida de `tokei` 15.0.0, y cada diferencia está documentada y verificada a mano ([`KNOWN_DIFFERENCES.md`](crates/scan/tests/oracle/KNOWN_DIFFERENCES.md)).
- Reglas del repositorio comprobadas como pruebas: dependencias permitidas de `core`, toolchain y lockfile fijados, y trazabilidad requisito → prueba.
- **Oráculos de la historia:** los 10 archivos con más commits se comparan con `git log --name-only`, y los dos adaptadores (`git` y `gix`) con una prueba diferencial que cubre renombrados, merges, binarios, enlaces y submódulos, además de repositorios reales (`ripgrep`, `cargo`).
- Informe de verificación de cada fase, por ejemplo el de la [fase 1](openspec/changes/fase-1/verify-report.md) y el de la [fase 2](openspec/changes/fase-2/verify-report.md).

## Limitaciones

- El conteo es heurístico y no interpreta lenguajes incrustados: el código de un bloque de Markdown o de un `<script>` se cuenta como parte del archivo que lo contiene.
- Frente a `tokei`, en un árbol real el conteo de JavaScript queda un 3 % por debajo en líneas de código, por errores de `tokei` en *bundles* grandes; el análisis y el método están documentados.
- El rendimiento se midió en una sola máquina y con la caché del sistema caliente.
- El umbral de hotspot por defecto es el percentil 0,90 (entre el 4 % y el 7 % de los archivos en `cargo`, `ripgrep` y `tokio`); se cambia con `--hotspot-threshold` y se recalibrará con la complejidad de la fase 3 ([ADR-0006](docs/adr/0006-definicion-de-hotspot.md)).
- En la fase 2 la complejidad es aproximada (líneas de código). La lectura de `git` domina el tiempo (en `cargo`, 1,4 s de 24 000 commits) y solo se leen los commits de la ventana ([ADR-0008](docs/adr/0008-lectura-acotada-y-plazo-de-la-historia.md)).
- Los commits que comparten el tiempo del último del tope pueden elegirse de forma distinta según el adaptador.

## Documentación

- [Especificación](docs/spec.md)
- [ADR-0001: stack y entrega](docs/adr/0001-stack-y-entrega.md)
- [ADR-0002: arquitectura modular y puertos](docs/adr/0002-arquitectura-modular-y-puertos.md)
- [ADR-0003: cómo se cuenta una línea y cómo se valida](docs/adr/0003-conteo-de-lineas-y-oraculo.md)
- [ADR-0004: el informe JSON como contrato versionado](docs/adr/0004-informe-json-como-contrato.md)
- [ADR-0005: recorrido secuencial y análisis en paralelo](docs/adr/0005-recorrido-secuencial-y-analisis-paralelo.md)
- [ADR-0006: definición de hotspot](docs/adr/0006-definicion-de-hotspot.md)
- [ADR-0007: acceso a Git](docs/adr/0007-acceso-a-git.md)
- [ADR-0008: lectura acotada de la historia y plazo](docs/adr/0008-lectura-acotada-y-plazo-de-la-historia.md)
- [Esquema del informe JSON](docs/report-schema.json)
- [Verificación de la fase 1](openspec/changes/fase-1/verify-report.md)
- [Verificación de la fase 2](openspec/changes/fase-2/verify-report.md) y de sus [mejoras](openspec/changes/fase-2-mejoras/verify-report.md)
- [Bitácora del trabajo con agentes de IA](docs/bitacora.md)
- [Reglas para agentes](AGENTS.md)

## Licencia

[MIT](LICENSE)
