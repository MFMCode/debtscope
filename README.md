# debtscope

Herramienta de línea de comandos, escrita en Rust, que analiza un repositorio y explica **dónde se concentra su deuda técnica**: hotspots (archivos que cambian mucho y son complejos), propiedad del código, acoplamiento temporal, complejidad cognitiva, dependencias, secretos expuestos e higiene del repositorio. Funciona en local y sin red por defecto.

> **Estado:** fases 0 y 1 completadas. Ya se puede ejecutar `debtscope analyze`, que cuenta líneas por lenguaje y emite el informe en terminal y JSON. Las demás funcionalidades se implementan por fases; ver el plan en [`docs/spec.md`](docs/spec.md), sección 11.

## Funcionalidades

**Disponibles (fase 1)**
- Recorrido de un repositorio respetando `.gitignore` e `.ignore`, sin archivos ocultos ni enlaces simbólicos, con límite de tamaño y detección de binarios.
- Conteo de líneas de código, comentarios y en blanco para 14 lenguajes y formatos: Rust, TypeScript, JavaScript, Java, Python, Shell, Dockerfile, Makefile, YAML, TOML, JSON, HTML, CSS y Markdown.
- Marcadores `TODO`, `FIXME` y `HACK` dentro de comentarios, con archivo y línea.
- Totales por lenguaje, por carpeta y por archivo.
- Análisis en paralelo (`--jobs`) con salida determinista.
- Salida en terminal y en JSON versionado, con [esquema publicado](docs/report-schema.json).
- Un archivo ilegible, binario, demasiado grande o que no es UTF-8 no detiene el análisis: se informa con su motivo.

**Previstas (fases 2 a 5)**
- Hotspots con percentiles, decaimiento temporal y cuadrantes explicables.
- Autores, bus factor y acoplamiento temporal.
- Complejidad cognitiva por función con `tree-sitter`.
- Dependencias, secretos (siempre enmascarados) e higiene.
- Informe HTML autocontenido.

## Uso

```sh
debtscope analyze [RUTA] [--format terminal|json] [--jobs N] [--max-file-size BYTES] [--hidden]
```

| Opción | Efecto |
|---|---|
| `RUTA` | Directorio que se analiza; por defecto, el actual |
| `-f`, `--format` | `terminal` (por defecto) o `json` |
| `-j`, `--jobs` | Número de hilos; por defecto, el paralelismo disponible |
| `--max-file-size` | Los archivos más grandes de estos bytes se omiten; por defecto, 1 MiB |
| `--hidden` | Analiza también archivos y carpetas ocultos |

Códigos de salida: `0` correcto (aunque haya archivos omitidos), `1` error fatal (por ejemplo, una ruta inexistente) y `2` error de uso.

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

Con `--format json` se obtiene el mismo informe con totales por carpeta y por archivo. El formato está descrito en [`docs/report-schema.json`](docs/report-schema.json), y la salida es idéntica byte a byte con cualquier número de hilos.

## Stack

Rust (edición 2024, toolchain fijado en [`rust-toolchain.toml`](rust-toolchain.toml)), `clap`, `ignore`, `rayon`, `serde`, `serde_json` y `anyhow`. Más adelante, `tree-sitter`, `gix` y `askama`. La justificación está en [ADR-0001](docs/adr/0001-stack-y-entrega.md).

## Instalación y ejecución (desarrollo)

Requisitos: [Rust mediante `rustup`](https://rustup.rs). El archivo `rust-toolchain.toml` instala la versión correcta automáticamente. En macOS hacen falta además las herramientas de línea de comandos de Xcode (`xcode-select --install`).

```sh
cargo run --release -p debtscope-cli -- analyze .
```

Herramientas opcionales para desarrollar: [`just`](https://github.com/casey/just), `cargo-nextest`, `cargo-deny`, `cargo-llvm-cov` y, para comparar con el oráculo, [`tokei`](https://github.com/XAMPPRocky/tokei) 15.0.0.

| Tarea | Con `just` | Con `cargo` |
|---|---|---|
| Comprobar todo | `just check` | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo nextest run --workspace` |
| Pruebas | `just test` | `cargo nextest run --workspace` |
| Licencias y avisos | `just deny` | `cargo deny check` |
| Cobertura | `just coverage` | `cargo llvm-cov nextest --workspace` |
| Benchmark | `just bench` | `cargo bench -p debtscope-scan` |
| Comparar con `tokei` | `just oracle <ruta>` | `ORACLE_PATH=<ruta> cargo test -p debtscope-scan --test oracle live_comparison_with_tokei -- --ignored --nocapture` |

Sin `cargo-nextest` se pueden ejecutar las pruebas con `cargo test --workspace`.

## Estructura

```
crates/
  core/    Dominio puro (debtscope-core): tabla de lenguajes, contador, marcadores e informe
  scan/    Recorrido, lectura con límites y paralelismo (debtscope-scan); oráculo y benchmark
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

Los demás crates (`history`, `structure`, `deps`, `secrets`, `registry`) se crean cuando empieza su fase.

## Calidad

- Formato, `clippy` con avisos como errores y pruebas en Ubuntu, macOS y Windows.
- `cargo-deny`: licencias, avisos de seguridad y fuentes de dependencias.
- Cobertura del 97 % de las líneas, medida con `cargo-llvm-cov` y publicada como artefacto de la CI.
- Mutación (`cargo-mutants`): sin mutantes supervivientes en los cuatro crates; en `core`, además, de forma informativa en los pull requests.
- **Oráculo `tokei`:** un corpus de 26 archivos se compara archivo a archivo con la salida de `tokei` 15.0.0, y cada diferencia está documentada y verificada a mano ([`KNOWN_DIFFERENCES.md`](crates/scan/tests/oracle/KNOWN_DIFFERENCES.md)).
- Reglas del repositorio comprobadas como pruebas: dependencias permitidas de `core`, toolchain y lockfile fijados, y trazabilidad requisito → prueba.
- Informe de verificación de cada fase, por ejemplo el de la [fase 1](openspec/changes/fase-1/verify-report.md).

## Limitaciones

- El conteo es heurístico y no interpreta lenguajes incrustados: el código de un bloque de Markdown o de un `<script>` se cuenta como parte del archivo que lo contiene.
- Frente a `tokei`, en un árbol real el conteo de JavaScript queda un 3 % por debajo en líneas de código, por errores de `tokei` en *bundles* grandes; el análisis y el método están documentados.
- El rendimiento se midió en una sola máquina y con la caché del sistema caliente.

## Documentación

- [Especificación](docs/spec.md)
- [ADR-0001: stack y entrega](docs/adr/0001-stack-y-entrega.md)
- [ADR-0002: arquitectura modular y puertos](docs/adr/0002-arquitectura-modular-y-puertos.md)
- [ADR-0003: cómo se cuenta una línea y cómo se valida](docs/adr/0003-conteo-de-lineas-y-oraculo.md)
- [ADR-0004: el informe JSON como contrato versionado](docs/adr/0004-informe-json-como-contrato.md)
- [ADR-0005: recorrido secuencial y análisis en paralelo](docs/adr/0005-recorrido-secuencial-y-analisis-paralelo.md)
- [Esquema del informe JSON](docs/report-schema.json)
- [Verificación de la fase 1](openspec/changes/fase-1/verify-report.md)
- [Bitácora del trabajo con agentes de IA](docs/bitacora.md)
- [Reglas para agentes](AGENTS.md)

## Licencia

[MIT](LICENSE)
