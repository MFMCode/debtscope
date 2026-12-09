# Especificación del cambio: fase 1

> Palabras clave RFC 2119: DEBE, NO DEBE, DEBERÍA, PUEDE.
> Cada escenario enlaza con los requisitos de [`docs/spec.md`](../../../docs/spec.md).

---

## F1-SC-01: Clasificación de líneas (REQ-02)

**Dado** un archivo Rust con una línea en blanco, una línea `// nota`, una línea `let x = 1; // nota` y una línea `fn main() {}`
**Cuando** se cuentan sus líneas
**Entonces** DEBE haber 1 línea en blanco, 1 de comentario y 2 de código
**Y** una línea con código y comentario DEBE contarse como código.

## F1-SC-02: Comentarios de bloque anidados solo donde el lenguaje los admite (REQ-02)

**Dado** el mismo texto de cuatro líneas, `/* a`, `/* b */`, `c`, `*/`, en un archivo Rust y en un archivo JavaScript
**Cuando** se cuentan sus líneas
**Entonces** en Rust las 4 líneas DEBEN ser comentarios
**Y** en JavaScript DEBEN ser 2 comentarios y 2 de código, porque el primer `*/` cierra el comentario.

## F1-SC-03: Cadenas con apariencia de comentario (REQ-02)

**Dado** una línea Rust `let s = "// no es comentario";` y otra `let r = r#"/* abierto"#;`
**Cuando** se cuentan sus líneas
**Entonces** ambas DEBEN ser código
**Y** la línea siguiente NO DEBE quedar dentro de un comentario de bloque.

## F1-SC-04: Cadenas multilínea y comentarios vacíos (REQ-02)

**Dado** una docstring de Python de tres líneas con una línea en blanco en medio, y un comentario de bloque Rust con una línea en blanco en medio
**Cuando** se cuentan sus líneas
**Entonces** todas las líneas de la docstring DEBEN contarse como código
**Y** todas las del comentario de bloque, incluida la vacía, DEBEN contarse como comentario
**Y** solo las líneas en blanco fuera de comentarios y cadenas DEBEN contarse como blancas.

## F1-SC-05: Finales de línea y último salto (REQ-02)

**Dado** un archivo con finales `CRLF` y otro sin salto de línea final
**Cuando** se cuentan sus líneas
**Entonces** el resultado DEBE ser idéntico al del mismo contenido con `LF` y salto final
**Y** un archivo vacío DEBE tener cero líneas.

## F1-SC-06: Marcadores (REQ-03)

**Dado** un archivo con `// TODO: revisar` en una línea de comentario, `let s = "TODO";` en código y `# FIXME` en un archivo Python
**Cuando** se buscan marcadores
**Entonces** DEBEN aparecer solo los de comentarios, con su archivo, su número de línea (desde 1) y su tipo
**Y** la cadena `"TODO"` NO DEBE aparecer.

## F1-SC-07: Qué se recorre (REQ-01)

**Dado** un directorio con `.gitignore` que excluye `ignorado.rs`, un archivo oculto `.oculto.rs`, y una carpeta `.git`
**Cuando** se ejecuta el análisis sin opciones
**Entonces** ni `ignorado.rs` ni `.oculto.rs` ni nada de `.git` DEBEN analizarse
**Y** con `--hidden`, `.oculto.rs` DEBE analizarse y `.git` NO DEBE analizarse.

## F1-SC-08: Archivos omitidos (REQ-01, REQ-18)

**Dado** un archivo `.rs` con un byte nulo, otro mayor que el límite, otro con bytes no UTF-8 y otro sin permisos de lectura
**Cuando** se ejecuta el análisis
**Entonces** el análisis DEBE terminar con éxito
**Y** cada uno DEBE aparecer en la lista de omitidos con su motivo (`binary`, `too_large`, `not_utf8`, `unreadable`)
**Y** el resto de archivos DEBE analizarse con normalidad.

## F1-SC-09: Lenguaje no reconocido (REQ-01, REQ-02)

**Dado** un archivo `datos.xyz`
**Cuando** se ejecuta el análisis
**Entonces** NO DEBE leerse ni sumar líneas
**Y** DEBE contarse en el total de archivos no reconocidos.

## F1-SC-10: Enlaces simbólicos (REQ-01)

**Dado** un enlace simbólico a una carpeta fuera de la raíz y otro que apunta a un ancestro (ciclo)
**Cuando** se ejecuta el análisis
**Entonces** NO DEBEN seguirse
**Y** el análisis DEBE terminar sin repetir archivos ni salir de la raíz.

## F1-SC-11: Determinismo (REQ-04, REQ-05)

**Dado** un repositorio de prueba con cientos de archivos
**Cuando** se ejecuta `analyze --format json` con `--jobs 1` y con `--jobs 8`
**Entonces** las dos salidas DEBEN ser idénticas byte a byte
**Y** la salida NO DEBE contener marcas de tiempo ni rutas absolutas.

## F1-SC-12: JSON versionado y esquema (REQ-04)

**Dado** cualquier análisis
**Cuando** se emite en JSON
**Entonces** DEBE incluir `schema_version`
**Y** DEBE validar contra `docs/report-schema.json`
**Y** los resultados DEBEN estar ordenados por ruta y por nombre de forma estable.

## F1-SC-13: Agregación (REQ-02)

**Dado** archivos en `src/` y `src/util/`
**Cuando** se agrega por carpeta
**Entonces** cada carpeta DEBE incluir los totales de todo su subárbol
**Y** la raíz (`.`) DEBE coincidir con el total del informe.

## F1-SC-14: Terminal (REQ-04)

**Dado** un análisis con varios lenguajes
**Cuando** se emite en terminal
**Entonces** DEBE mostrar una tabla por lenguaje con archivos, código, comentarios y blancos, ordenada por líneas de código descendente
**Y** una fila de totales, el recuento de marcadores, los archivos omitidos y los no reconocidos
**Y** NO DEBE usar colores ni ancho dependiente del terminal.

## F1-SC-15: Errores de uso y de entrada (REQ-18)

**Dado** una ruta que no existe, o que es un archivo y no una carpeta
**Cuando** se ejecuta `analyze`
**Entonces** DEBE terminar con código de salida 1 y un mensaje en la salida de error
**Y** un formato desconocido DEBE terminar con código 2.

## F1-SC-17: Contenido de `<script>` y `<style>` (REQ-02)

**Dado** un archivo HTML con un `<script>` que contiene `const s = "<!--";` y una línea con `// texto`, seguido de un comentario `<!-- real -->`
**Cuando** se cuentan sus líneas
**Entonces** todo lo que hay entre `<script>` y `</script>` DEBE contarse como código, salvo las líneas en blanco
**Y** el `<!--` de la cadena NO DEBE abrir un comentario
**Y** el comentario `<!-- real -->` posterior DEBE contarse como comentario
**Y** una etiqueta como `<scripture>` NO DEBE abrir contenido de texto sin formato.

## F1-SC-16: Concordancia con `tokei` (REQ-02)

**Dado** el corpus de oráculo del repositorio, con la salida de `tokei` 15.0.0 guardada
**Cuando** se analiza con `debtscope`
**Entonces** el resultado DEBE coincidir archivo a archivo, salvo las diferencias documentadas
**Y** en un repositorio real la diferencia de líneas de código por lenguaje DEBERÍA ser como máximo del 2 % en los lenguajes sin contenido incrustado
**Y** Markdown y HTML DEBERÍAN coincidir en el total de líneas por archivo, con las diferencias de categorización documentadas en `design.md`, sección 3.1.
