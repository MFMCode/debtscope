# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Las reglas de trabajo del proyecto están en `AGENTS.md` y son obligatorias; no se repiten aquí:

@AGENTS.md

El proyecto y la documentación están en español, salvo `README.md`, que está en inglés y tiene su copia en español en `README.es.md` (ADR-0014): un cambio en uno se hace también en el otro.

## Estado

Las fases 0 a 5 de la spec (`docs/spec.md`, sección 11) están entregadas (v0.1.x), incluido el vídeo (hito 5.2), que se adjuntó en el formulario de entrega y no se publica; la instalación ya se verificó en macOS, Linux y Windows. REQ-14 (`--online`) y la opción de REQ-11.4 **se recortaron** a propósito (ADR-0010 y ADR-0013): no los implementes sin preguntar. Antes de añadir algo, comprueba en la spec si está dentro del alcance.

## Comandos

Toolchain fijado en `rust-toolchain.toml` (1.100.1, edición 2024). `just` solo se usa para desarrollar; en Windows sus recetas se ejecutan en PowerShell (las que usan `ORACLE_PATH=...` y `just grammars` requieren un shell POSIX).

```sh
just check                                    # lo mismo que la CI: fmt, clippy -D warnings, nextest (todas las features) y doc tests
cargo nextest run -p debtscope-core           # un crate
cargo nextest run -p debtscope-core req_03    # una prueba o grupo (filtro por nombre)
cargo test -p debtscope-report --lib html     # un módulo, con cargo test
cargo test --workspace --doc                  # doc tests (nextest no los ejecuta)
cargo insta review                            # revisar instantáneas tras cambiar terminal o HTML
just grammars                                 # matriz de features de gramáticas: cada una sola y ninguna
just run -- analyze .                         # ejecutar el binario
just verify-names openspec/changes/fase-N/verify-report.md
```

`gix` y `testing` (en `debtscope-history`) son features opcionales; algunas pruebas solo compilan con `--all-features`. Las pruebas contra oráculos en vivo están marcadas `#[ignore]` y se lanzan con `just oracle*` y `just differential`.

## Arquitectura

Monolito modular en un workspace de 8 crates (ADR-0002). Las capas solo dependen de las inferiores:

```
cli        binario (clap + anyhow): ensambla todo y escribe en stdout
scan       recorre el árbol (secuencial, respeta .gitignore) y analiza cada archivo en paralelo (rayon)
structure | deps | secrets | history | report     solo dependen de core, nunca entre sí
core       dominio puro: tipos y funciones, sin E/S, sin hilos, sin git ni red
```

- `crates/cli/tests/repo_rules.rs` aplica la arquitectura con pruebas: las dependencias permitidas de `core` (`serde`, `thiserror`, `unicode-normalization`; `rnf_05_core_depends_only_on_allowed_crates`) y la trazabilidad de `docs/implemented-requirements.txt`. Si una de estas falla, el problema está en el cambio, no en la prueba.
- Flujo de `debtscope analyze`: `scan` produce `ScanOutput`, después `core::report::build_report`, se añade la historia (`fetch_commits(&dyn HistorySource)` → `core::{window, churn, authors, coupling, hotspot}`), un `Reporter` (terminal o JSON) da formato y `secrets::redact` actúa como última barrera antes de escribir. `debtscope report x.json -o x.html` genera el HTML **a partir del JSON** (ADR-0011: sin JavaScript y con una única función de escape).
- Determinismo: el resultado no puede depender de `--jobs`. Se recorre en orden, se procesa en paralelo y se ordena antes de agregar (ADR-0005).
- `deps` y `secrets` reciben texto, nunca rutas que abrir. Todo dato del repositorio analizado es entrada hostil (`docs/threat-model.md`).
- El JSON es un contrato versionado (ADR-0004). Para añadir un campo hay que tocar el tipo en `core`, `docs/report-schema.json` (y `SCHEMA_VERSION` si rompe la compatibilidad), `report/src/terminal.rs`, `report/src/html/{view,sections}.rs` y las instantáneas. Las pruebas de esquema fallan si el JSON y el esquema no coinciden.
- Lenguajes, gramáticas de complejidad (`structure/src/tables/`, una feature de Cargo por gramática), reglas de secretos (`secrets/src/rules.rs`) y ecosistemas de dependencias se añaden **como datos, sin tocar el motor**. Las recetas están en `docs/guia-del-codigo.md` §17.

## Documentación que hay que leer antes de tocar un área

- `docs/adr/` (13 ADR): la tabla de «qué ADR cubre qué» está en `docs/guia-del-codigo.md` §1.
- `openspec/changes/fase-N/`: propuesta, diseño, tareas e informe de verificación (incluida la mutación) de cada fase.
- `docs/bitacora.md`: errores ya cometidos (por ejemplo, dos discrepancias con `tokei` que resultaron ser errores de `tokei`).
- Secretos en las pruebas: una regla del repositorio rechaza literales con forma de secreto, así que se construyen por partes o con `format!`.
