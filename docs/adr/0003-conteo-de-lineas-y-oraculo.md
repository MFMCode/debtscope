# ADR-0003: Cómo se cuenta una línea y cómo se valida el contador

**Fecha**: 2026-12-09
**Estado**: Aceptado

## Contexto

`debtscope` necesita contar líneas de código, comentarios y blancos en varios lenguajes. Los números alimentan todo lo demás (porcentajes, ranking de hotspots) y son fáciles de falsear sin darse cuenta: una cadena que contiene `//`, un comentario anidado o una docstring cambian el resultado. Hay una herramienta de referencia, `tokei`, pero no es una verdad absoluta.

## Opciones consideradas

1. **No validar:** confiar en pruebas escritas a mano. Las pruebas reflejan lo que ya se sabe y no lo que se ignora.
2. **Usar `tokei` como biblioteca.** Cubre más lenguajes, pero no hay nada propio que defender y se hereda cualquier error.
3. **Un analizador sintáctico por lenguaje** (por ejemplo, con `tree-sitter`). Es más preciso pero pesa más, es más lento y exige código por lenguaje.
4. **Contador propio dirigido por una tabla de datos, validado contra `tokei` como oráculo externo.**

## Decisión

Se adopta la opción 4. Una **máquina de estados** única (normal, bloque, cadena, cadena raw, contenido de `<script>` y `<style>`) se alimenta de una tabla por lenguaje: comentarios de línea y de bloque (anidados o no) y delimitadores de cadena. Las reglas son las de `tokei` 15.0.0, comprobadas caso a caso: las docstrings y las cadenas multilínea son código, y una línea vacía dentro de un comentario de bloque es un comentario.

Un **corpus de 26 archivos** se compara archivo a archivo con la salida guardada de `tokei`, sumando sus lenguajes incrustados. Cada diferencia debe estar documentada con su valor verificado a mano, y la prueba falla si una diferencia desaparece. La tolerancia sobre repositorios reales es del ±2 % en líneas de código para los lenguajes sin contenido incrustado, y por total de líneas por archivo para Markdown y HTML.

## Justificación

El oráculo encontró de inmediato un defecto propio (las cadenas multilínea de TOML) y tres suposiciones erróneas. También mostró que el oráculo se equivoca: con el literal `'"'` de Rust, `tokei` da 245 líneas de código y con ese literal sustituido coincide con `debtscope` (236); en JavaScript, 32 de 941 archivos difieren y un recuento independiente coincide con `debtscope` en los 15 verificables, y con `tokei` en ninguno. Por eso las diferencias se documentan en lugar de copiarlas.

## Consecuencias

**Positivas**
- Añadir un lenguaje es añadir una fila, una muestra y un archivo de corpus, sin tocar el motor.
- La mutación y el oráculo vigilan el contador por caminos independientes.

**Negativas**
- El conteo es heurístico y no entiende lenguajes incrustados (bloques de código de Markdown, comentarios dentro de `<script>`).
- La referencia está ligada a la versión 15.0.0 de `tokei` y hay que regenerarla si se cambia.
- Mantener el corpus y la lista de diferencias cuesta trabajo.

## Referencias

- `openspec/changes/fase-1/design.md`, secciones 3 y 3.1.
- `crates/scan/tests/oracle/KNOWN_DIFFERENCES.md`.
- `openspec/changes/fase-1/verify-report.md`.
