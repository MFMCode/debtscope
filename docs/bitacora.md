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

## Ciclo 1 (parcial): núcleo de la fase 1 (T-01 a T-05)

**Pedido.** Implementar con TDD el núcleo de `core`: tabla de lenguajes, contador de líneas, marcadores e informe agregado, siguiendo `openspec/changes/fase-1/`.

**Resultado.** 5 commits (uno por tarea). 42 pruebas en `core`, con propiedades (`proptest`) para el contador y para el informe.

**Verificación.**
- **Mutación con `cargo-mutants` sobre todo `core`:** 182 mutantes, 142 detectados, 21 por *timeout* (bucles infinitos) y 19 no compilables. Una primera pasada dejó **30 mutantes supervivientes** que mostraban huecos reales: la sintaxis de TypeScript, Java, Shell, CSS, Dockerfile, Makefile y TOML no estaba ejercitada, y faltaban casos de anidamiento profundo, cadenas raw fuera del inicio de línea y literales de carácter. Se añadieron pruebas (una muestra por lenguaje, con una comprobación de que cada lenguaje nuevo exige la suya) y la segunda pasada terminó con **cero supervivientes**.
- **Comparación con `tokei` 15.0.0** sobre este repositorio y sobre un árbol real de más de 10 000 archivos, con un programa desechable fuera del repositorio. Coincidencia exacta en JSON, CSS, JavaScript, Python, Shell, Dockerfile y TOML; −0,04 % en TypeScript y −0,05 % en YAML. Las diferencias restantes están catalogadas en `openspec/changes/fase-1/design.md`, sección 3.1.

**Lecciones.**
- Tres suposiciones mías eran incorrectas y las corrigió el oráculo: `tokei` cuenta las docstrings de Python como código, no como comentarios; trata los comentarios de documentación de Rust como Markdown incrustado; y las líneas en blanco dentro de un comentario de bloque son comentarios.
- En dos casos el error es de `tokei` (el literal `'"'` de Rust y las expresiones regulares con comillas en TypeScript). Un oráculo no es una verdad absoluta: hay que entender cada diferencia antes de "arreglar" el código.
- Una de mis pruebas estaba mal y la implementación correcta. Ante un fallo se revisa primero qué afirma la prueba.
- En T-02 las pruebas y la implementación se escribieron a la vez, sin ver el rojo; el análisis de mutación lo compensó.
- La tolerancia de ±2 % exigida a todos los lenguajes era inalcanzable en HTML y Markdown sin lenguajes incrustados; se corrigió el criterio con la evidencia a la vista.
- Un `<!--` sin cerrar dentro de JavaScript incrustado convertía 4792 líneas de un `stats.html` en comentarios. Se decidió tratar el contenido de `<script>` y `<style>` como código: pasó a 0 comentarios y 4242 líneas de código (`tokei`: 4263). La mutación señaló además 7 supervivientes en el código nuevo; tres eran **equivalentes** (cambiar cuánto se avanza al abrir la etiqueta no altera nada porque el estado siguiente reprocesa esos caracteres) y se eliminaron simplificando el código en lugar de ignorarlos.
