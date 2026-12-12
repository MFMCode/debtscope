---
name: add-language
description: Añadir a debtscope un lenguaje de conteo de líneas (core::language) o de complejidad cognitiva (gramática tree-sitter en structure). Úsala cuando se pida soportar un lenguaje nuevo, una extensión o un nombre de archivo, o calcular la complejidad de un lenguaje que aún no la tiene.
---

# Añadir un lenguaje

Un lenguaje es **una fila o una tabla de datos**. El motor no se toca: `crates/core/src/analyze.rs` (conteo) ni `crates/structure/src/{engine,compile,table}.rs` (complejidad). Si parece que hace falta código específico de un lenguaje en el motor, **para y pregunta**: el diseño está mal (spec §5.6; ADR-0003 y ADR-0009).

Antes de empezar:
- Comprueba que el lenguaje entra en el alcance (spec §3). Si no, pregunta.
- Aplica TDD: primero la prueba que falla. Las pruebas se llaman `req_02_*` (conteo) o `req_10_*` (complejidad).

## A. Conteo de líneas (REQ-02)

1. Añade la fila en `LANGUAGES` (`crates/core/src/language.rs`) con:
   - extensiones o nombres de archivo;
   - comentarios de línea y de bloque, y si estos se anidan;
   - delimitadores de cadena, con escapes o sin ellos, y si cruzan líneas;
   - su `kind`: código o datos. Los datos (como Markdown, JSON, YAML o TOML) quedan fuera de los hotspots (REQ-11.4).
2. Añade su muestra en `SAMPLES` (`crates/core/src/analyze.rs`). Diséñala para que **quitar cualquier elemento de la fila cambie el resultado**. Una prueba falla si el lenguaje no tiene muestra.
3. Añade un archivo en `crates/scan/tests/oracle/corpus/` y regenera la referencia con `just oracle-refresh` (requiere `tokei` 15.0.0). Una prueba falla si el lenguaje no tiene archivo en el corpus.
4. Si el resultado difiere de `tokei`, **entiende por qué antes de tocar nada**: en dos ocasiones el error era de `tokei`. Solo se documenta como diferencia conocida cuando el error es de `tokei` o se trata de una decisión de diseño. Para documentarla:
   - añádela a `crates/scan/tests/oracle/KNOWN_DIFFERENCES.md`;
   - añade su entrada en `KNOWN` de `crates/scan/tests/oracle.rs`, con el valor verificado a mano.
5. Ejecuta `cargo mutants -p debtscope-core -f crates/core/src/language.rs`: no debe sobrevivir ningún mutante.

## B. Complejidad cognitiva (REQ-10)

1. Comprueba la gramática antes de añadirla (regla 5 de la spec):
   - licencia, mantenimiento y tamaño;
   - que compile en macOS, Linux y Windows contra la versión de `tree-sitter` del workspace.

   Fíjala con `=` y verifica que `cargo deny check` sigue pasando.
2. Añade la *feature* propia, activa por defecto, en `crates/structure/Cargo.toml` y propágala en `crates/scan/Cargo.toml` y en `crates/cli/Cargo.toml`.
3. Añade la variante en `enum Grammar` (`crates/structure/src/grammar.rs`): su extensión, el `#[cfg(feature = ...)]` y la entrada en la lista de gramáticas y *features*.
4. Escribe la tabla en `crates/structure/src/tables/<lenguaje>.rs` con el formato de `table.rs`:
   - nodos de función;
   - estructuras que suman y anidan;
   - `else` y `else if`;
   - saltos con etiqueta;
   - operadores lógicos;
   - nodos transparentes u opacos.

   Son solo nombres de nodos y campos, nunca código. `compile.rs` la valida contra la gramática real.
5. Crea el corpus en `crates/structure/tests/corpus/<lenguaje>/`. Cada archivo empieza con su cabecera:
   - `// expect: total=N functions=M <funcion>=<valor> ...`
   - `// rules: <reglas que ejercita>`

   Usa los ejemplos publicados de SonarSource si los hay. `completeness.rs` exige que **cada fila de la tabla** tenga un ejemplo: la prueba quita una fila cada vez y algo debe fallar.
6. Añade el lenguaje a la matriz `grammars` de `.github/workflows/ci.yml`, a la receta `just grammars` del `justfile` y a `scripts/grammar-sizes.py`. Una prueba de `crates/cli/tests/repo_rules.rs` comprueba que la lista de la CI está completa.
7. Comprueba que el motor no se ha tocado:
   - `git diff --stat -- crates/structure/src/engine.rs crates/structure/src/compile.rs crates/structure/src/table.rs` debe salir vacío;
   - `req_10_engine_source_names_no_language` falla si el motor nombra un lenguaje.

## Cierre

- Ejecuta `just check` y, en Unix, `just grammars`.
- Si es un lenguaje de complejidad, ejecuta `cargo mutants -p debtscope-structure` limitado a lo que cambió.
- Si la gramática es nueva:
  - mide el tamaño del binario y el tiempo de compilación (`just sizes`);
  - registra la medición en el ADR-0009 o, si cambia una decisión, en un ADR nuevo (skill `adr-writer`).
- Actualiza el README (lista de lenguajes) y `docs/bitacora.md`.
