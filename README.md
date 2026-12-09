# debtscope

Herramienta de línea de comandos, escrita en Rust, que analiza un repositorio y explica **dónde se concentra su deuda técnica**: hotspots (archivos que cambian mucho y son complejos), propiedad del código, acoplamiento temporal, complejidad cognitiva, dependencias, secretos expuestos e higiene del repositorio. Funciona en local y sin red por defecto.

> **Estado:** fase 0 completada (base del repositorio). Las funcionalidades de análisis se implementan por fases; ver el plan en [`docs/spec.md`](docs/spec.md), sección 11.

## Funcionalidades previstas

- Conteo de líneas por lenguaje, comentarios y TODO/FIXME.
- Hotspots con percentiles, decaimiento temporal y cuadrantes explicables.
- Autores, bus factor y acoplamiento temporal.
- Complejidad cognitiva por función con `tree-sitter`.
- Dependencias, secretos (siempre enmascarados) e higiene.
- Salidas en terminal, JSON versionado e informe HTML autocontenido.

## Stack

Rust (edición 2024, toolchain fijado en [`rust-toolchain.toml`](rust-toolchain.toml)), `clap`, y más adelante `ignore`, `rayon`, `tree-sitter`, `gix` y `askama`. La justificación está en [ADR-0001](docs/adr/0001-stack-y-entrega.md).

## Instalación y ejecución (desarrollo)

Requisitos: [Rust mediante `rustup`](https://rustup.rs). El archivo `rust-toolchain.toml` instala la versión correcta automáticamente. En macOS hacen falta además las herramientas de línea de comandos de Xcode (`xcode-select --install`).

```sh
cargo run -p debtscope-cli -- --version
```

Herramientas opcionales para desarrollar: [`just`](https://github.com/casey/just), `cargo-nextest`, `cargo-deny` y `cargo-llvm-cov`.

| Tarea | Con `just` | Con `cargo` |
|---|---|---|
| Comprobar todo | `just check` | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo nextest run --workspace` |
| Pruebas | `just test` | `cargo nextest run --workspace` |
| Licencias y avisos | `just deny` | `cargo deny check` |
| Cobertura | `just coverage` | `cargo llvm-cov nextest --workspace` |

Sin `cargo-nextest` se pueden ejecutar las pruebas con `cargo test --workspace`.

## Estructura

```
crates/
  core/   Dominio puro (debtscope-core): sin entrada/salida
  cli/    Binario `debtscope`; contiene también las pruebas de reglas del repositorio
docs/
  spec.md                       Especificación y requisitos
  adr/                          Decisiones de arquitectura
  implemented-requirements.txt  Requisitos con implementación y prueba obligatoria
  bitacora.md                   Registro del trabajo con agentes de IA
.github/workflows/              CI (Ubuntu, macOS y Windows) y mutación
```

Los demás crates (`scan`, `history`, `structure`, `deps`, `secrets`, `registry`, `report`) se crean cuando empieza su fase.

## Calidad

- Formato, `clippy` con avisos como errores y pruebas en Ubuntu, macOS y Windows.
- `cargo-deny`: licencias, avisos de seguridad y fuentes de dependencias.
- Cobertura con `cargo-llvm-cov`, publicada como artefacto de la CI.
- Mutación (`cargo-mutants`) sobre `core` en los pull requests, de forma informativa.
- Reglas del repositorio comprobadas como pruebas: dependencias permitidas de `core`, toolchain y lockfile fijados, y trazabilidad requisito → prueba.

## Documentación

- [Especificación](docs/spec.md)
- [ADR-0001: stack y entrega](docs/adr/0001-stack-y-entrega.md)
- [ADR-0002: arquitectura modular y puertos](docs/adr/0002-arquitectura-modular-y-puertos.md)
- [Reglas para agentes](AGENTS.md)

## Licencia

[MIT](LICENSE)
