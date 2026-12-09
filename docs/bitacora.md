# Bitácora de trabajo con agentes de IA

Registro por ciclo: qué se pidió al agente, qué se verificó, qué salió mal y qué se aprende. Es evidencia del criterio aplicado (ver `docs/spec.md`, sección 9.4).

## Ciclo 0: base del repositorio

**Pedido.** Crear el esqueleto de la fase 0 a partir de la spec: workspace con `core` y `cli`, lints, CI en tres sistemas operativos, `just`, `cargo-deny`, Dependabot, `AGENTS.md`, ADR 1 y 2 y README mínimo.

**Resultado.**
- Workspace con `debtscope-core` (puro, con `unsafe` prohibido y `unwrap`, `expect` y `panic` denegados) y `debtscope-cli` (binario `debtscope`).
- Toolchain fijado a una versión concreta y `Cargo.lock` versionado.
- CI con formato, clippy, pruebas en Ubuntu, macOS y Windows, `cargo-deny` y cobertura, y un workflow informativo de mutación.
- Reglas del repositorio como pruebas de integración: dependencias permitidas de `core` (RNF-05), toolchain y lockfile fijados (RNF-07) y trazabilidad requisito → prueba.

**Verificación.**
- 9 pruebas en verde con `cargo nextest`.
- Se comprobó **a propósito que las reglas fallan**: añadir `rayon` a `core` rompe RNF-05, y declarar `RNF-03` como implementado sin prueba rompe la trazabilidad. Ambos cambios se revirtieron.
- `cargo deny check` y `actionlint` sin avisos.
- **No verificado:** el workflow de mutación, que todavía no se ha ejecutado (solo actúa en pull requests que cambian `core`).
- **Verificado el 2026-12-09:** la CI remota en GitHub, con las 6 ejecuciones en verde (formato y clippy, pruebas en Ubuntu, macOS y Windows, `deny` y cobertura).

**Decisiones del ciclo.**
- La trazabilidad es una prueba de integración en Rust y no un script externo: no añade dependencias de Python y funciona igual en los tres sistemas operativos.
- Se sustituyó la plantilla de `cargo deny init` (239 líneas casi todo comentarios) por una configuración mínima.
- La lista de requisitos "implementados" es explícita (`docs/implemented-requirements.txt`) y crece con cada fase, en lugar de exigir pruebas de requisitos que aún no existen.
- Los nombres de las pruebas de requisito siguen `req_NN_` y `rnf_NN_`. Las pruebas auxiliares no llevan esos prefijos.

**Lección.** Una regla automática solo es fiable si se ha visto fallar. Conviene probar siempre el caso negativo.
