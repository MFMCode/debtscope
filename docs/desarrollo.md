# Desarrollo de debtscope

Cómo compilar, probar y orientarse en el código. Antes de proponer un cambio, lee [CONTRIBUTING](../CONTRIBUTING.md).

## Instalación y ejecución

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

## Compilar con menos gramáticas

La complejidad cognitiva usa una gramática de `tree-sitter` por lenguaje, y cada una pesa entre 0,5 y 4,3 MB en el binario. Todas están activas por defecto; se puede elegir cuáles compilar con una *feature* de Cargo por gramática (`rust`, `python`, `typescript`, `javascript`, `java`, `kotlin` y `swift`; `typescript` incluye también TSX):

```sh
# solo Rust y Python
cargo build --release -p debtscope-cli --no-default-features --features rust,python
```

Los archivos de un lenguaje cuya gramática no se compiló no se pierden: se cuentan igual y su complejidad pasa a ser aproximada, con el motivo `feature_disabled` en el informe. La CI prueba cada gramática sola y ninguna; en local, `just grammars` repite esa matriz.

Peso medido (*release* desde cero; `just sizes` lo repite): sin gramáticas el binario ocupa de 2,8 a 3,3 MiB y con las siete, de 15,3 a 15,8 MiB según el sistema (macOS, Linux, Windows). Cada gramática añade Swift 4,1 MiB, Kotlin 3,4, TypeScript con TSX 2,9, Rust 1,2, y Python, JavaScript y Java de 0,5 a 0,6, en los tres sistemas. El tiempo de compilación apenas cambia (en macOS, de 17 s a 19 s con 8 núcleos).

## Stack

Rust (edición 2024, toolchain fijado en [`rust-toolchain.toml`](../rust-toolchain.toml)), `clap`, `ignore`, `rayon`, `serde`, `serde_json` y `anyhow`. `gix` (opcional) para leer la historia sin el programa `git`. `tree-sitter` con una gramática por lenguaje para la complejidad. La justificación está en [ADR-0001](adr/0001-stack-y-entrega.md).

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
  referencia.md                 Opciones, funcionalidades y limitaciones
  desarrollo.md                 Este documento
  calidad.md                    Calidad y trazabilidad requisito → prueba
  guia-del-codigo.md            El código explicado para quien no conoce Rust
  img/                          Imágenes de la documentación
openspec/changes/               Propuesta, especificación, diseño, tareas y verificación de cada fase
.github/workflows/              CI (Ubuntu, macOS y Windows), mutación, tamaño por gramática, release y dogfooding
examples/                       Workflow de ejemplo para repositorios de terceros
scripts/                        grammar-sizes.py, check-verify-report.py y package-release.py (con pruebas)
docs/entrega/                   Estado de la entrega, slides y guion del vídeo
.agents/skills/                 Skills del proyecto para agentes (añadir lenguaje, ecosistema, regla de secreto, ADR)
```

El crate `registry` (consulta opcional a registros) no existe: `--online` se recortó ([ADR-0010](adr/0010-dependencias-secretos-e-higiene.md)).
