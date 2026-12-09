# Diferencias conocidas con `tokei`

La referencia (`tokei.json`) se generó con **tokei 15.0.0** sobre el corpus de esta carpeta
(`just oracle-refresh`). La prueba `req_02_the_counter_matches_tokei_on_the_corpus_*` exige
coincidencia exacta archivo a archivo, salvo los archivos de esta lista, de los que se
comprueba además el valor esperado, verificado a mano.

Al comparar se **suman los lenguajes incrustados** que `tokei` informa dentro de cada archivo.

| Archivo | `debtscope` (código, comentarios, blancas) | Motivo |
|---|---|---|
| `rust/doc_comments.rs` | 1, 6, 1 | `tokei` cuenta `///` y `//!` como Markdown incrustado, y las líneas de documentación sin texto como blancas. `debtscope` las cuenta como comentarios de Rust. |
| `rust/char_quote.rs` | 4, 1, 2 | `tokei` toma el literal de carácter `'"'` como el inicio de una cadena y cuenta como código las líneas siguientes. `debtscope` lo reconoce como un carácter. |
| `typescript/regex_quote.ts` | 2, 1, 2 | `tokei` toma una comilla dentro de una expresión regular como el inicio de una cadena multilínea. En `debtscope` la cadena termina con la línea. |
| `markdown/fences.md` | 0, 5, 2 | `tokei` atribuye el bloque de código al lenguaje incrustado (Rust). `debtscope` cuenta todo el texto de Markdown como documentación. |
| `html/script_style.html` | 12, 0, 1 | `tokei` atribuye `<script>` y `<style>` a JavaScript y CSS, con sus comentarios. `debtscope` trata su contenido como código y no distingue sus comentarios. |

Otras diferencias, ya medidas sobre repositorios reales (ver `openspec/changes/fase-1/design.md`,
sección 3.1): los lenguajes `.tsx` y `.jsx`, que `tokei` separa como TSX y JSX, y el `.gitignore`
fuera de un repositorio Git, que `debtscope` aplica siempre.

## JavaScript en repositorios reales

Sobre un árbol de más de 3000 archivos analizados, el conteo de JavaScript queda un **−3,06 %** por
debajo de `tokei` en líneas de código (225 710 frente a 232 832), fuera de la tolerancia del 2 %.
La causa **no es de `debtscope`**:

- Solo difieren **32 de 941** archivos JavaScript, todos *bundles* grandes de `node_modules`
  (por ejemplo, `rollup`, `vitest`). En el resto el resultado es idéntico.
- En esos archivos `tokei` cuenta como código comentarios y líneas en blanco: en
  `content-disposition/index.js` informa de 427 líneas de código y 21 de comentario, frente a
  171 y 199 de `debtscope`.
- Un **recuento independiente** (quitar los bloques `/* */` y los `//` y contar lo que queda)
  coincide exactamente con `debtscope` en ese archivo (171, 199, 88). De los 32 archivos, en los
  15 que ese método permite verificar, coincide con `debtscope` en los 15 y con `tokei` en ninguno.
- Una de las causas es una expresión regular con comillas, como `/[\x00-\x20"'()*,/:;]/g`, que
  `tokei` toma como el inicio de una cadena. La misma causa afecta al archivo
  `typescript/regex_quote.ts` del corpus.

Por eso la comparación en vivo (`just oracle <ruta>`) muestra los archivos que más difieren cuando
un lenguaje se sale de la tolerancia, y el umbral se puede ajustar con `ORACLE_TOLERANCE`.
