# ADR-0009: Complejidad cognitiva con `tree-sitter` y un lenguaje por tabla de datos

**Fecha**: 2026-12-11
**Estado**: Aceptado. Complementa el ADR-0006 (hotspot), que no se modifica.

## Contexto

Las líneas de código correlacionan con el churn e inflan los hotspots (ADR-0006). La fase 3 necesita una complejidad que mire la estructura del código en Rust, Python, TypeScript/JavaScript, Java, Kotlin y Swift, sin que cada lenguaje nuevo obligue a tocar el motor (spec, decisión 6) y con un binario que pueda compilarse sin las gramáticas que no se usan (decisión 14).

## Opciones consideradas

- **Métrica:** (1) seguir con las líneas de código; (2) complejidad ciclomática; (3) complejidad cognitiva de SonarSource.
- **Implementación:** (1) un recorrido escrito a mano por lenguaje; (2) consultas de `tree-sitter`; (3) un motor único que lee una **tabla de datos** por lenguaje.
- **Gramáticas:** (1) todas siempre; (2) una *feature* de Cargo por gramática, todas activas por defecto.

## Decisión

- **Cognitiva (3)**, porque penaliza el anidamiento y su documento publica ejemplos con totales que sirven de oráculo.
- **Un motor iterativo y una tabla por lenguaje (3)**: funciones, estructuras, `else`, saltos con etiqueta, operadores lógicos y nodos transparentes u opacos. El motor no nombra ningún lenguaje (lo vigila una prueba). El iterativo evita desbordar la pila con entradas hostiles (probado con 20 000 a 170 000 niveles en una pila de 256 KiB).
- **Una *feature* por gramática (2)**, todas por defecto. Sin gramática, el archivo es *aproximado* (líneas de código) y se marca así; `Complexity` es un tipo, nunca una cadena. El informe pasa a la versión 3.
- **Diferencias deliberadas con SonarSource:** no cuenta la recursión (D-01), ni las excepciones del apéndice A (D-02); el código de pruebas cuenta (D-03); el contenido de las macros de Rust no se inspecciona (D-04); el nivel sube para todo el subárbol de una estructura, condición incluida (D-05); en Kotlin, una expresión con etiqueta cuenta como un salto (D-08).

## Justificación

**Medido.**
- **Motor.** `engine.rs`, `compile.rs` y `table.rs` suman 674 líneas de producción (365, 237 y 72). Java, Kotlin y Swift se añadieron con **0 líneas cambiadas** en ellos (`git diff fase-3.1 fase-3.2`) y de 56 a 76 líneas de tabla cada uno.
- **Exactitud.** Los totales publicados de SonarSource salen exactos en los lenguajes con ejemplo; contra un recorrido recursivo independiente, el motor coincide en programas aleatorios de los 8 lenguajes. Frente a `rust-code-analysis` coincide en el 84–92 % de los archivos de `ripgrep`, `tokio` y `cargo` (RCA no cuenta `loop`).
- **Peso** (*release* desde cero): el binario pasa de 2,8 MiB sin gramáticas a 15,3 MiB con las siete en macOS (15,8 en Linux y 15,6 en Windows). Cada gramática aporta lo mismo en los tres sistemas, con ±0,1 MiB: Swift +4,1, Kotlin +3,4, TypeScript/TSX +2,9, Rust +1,2, Python, JavaScript y Java de +0,5 a +0,6. El tiempo apenas cambia: en macOS, +11 s sobre 70 s en serie y de 17 a 19 s con 8 núcleos; en la CI, de 32 a 37 s (Linux) y de 52 a 61 s (Windows) con 4. **El coste es de tamaño, no de compilación.** La medición de macOS es local (la del ejecutor de GitHub se canceló).
- **Hotspots.** Con 0,90 salen el 5,6 %, 3,3 % y 3,4 % de los archivos de `ripgrep`, `tokio` y `cargo` (antes 7,4 %, 3,9 % y 6,1 %); el umbral se mantiene.
- **Rendimiento.** `cargo` con 8 hilos, sin historia: 0,44 s (límite 10 s), 2,3 a 4,2 veces la fase 2.

## Consecuencias

**Positivas**
- Un lenguaje nuevo es una tabla y un corpus; el compilador obliga a que toda gramática tenga la suya.
- Con solo Rust y Python el binario ronda los 4,5 MiB.

**Negativas**
- Los 15,3 MiB por defecto son la mayor parte del binario.
- La cobertura depende de cada gramática: `tree-sitter-rust` 0.24.2 no admite una macro llamada `str!`, y en `cargo` eso deja parciales muchos archivos (valor mínimo fiable, no exacto).
- El plazo de 5 s por archivo no interrumpe la recuperación de errores al final del archivo: queda acotado por `--max-file-size` (1 MiB por defecto).
- El código de pruebas cuenta: en `tokio`, 9 de 27 hotspots son pruebas o *benchmarks*.
- Las gramáticas están fijadas con `=`: actualizarlas exige repasar sus tablas.

## Referencias

`openspec/changes/fase-3/` (spec, diseño y `verify-report.md`), ADR-0006, `docs/bitacora.md`, `scripts/grammar-sizes.py`.
