# Tareas: fase 1

Cada tarea sigue el ciclo **rojo → verde → refactor**: primero se escriben las pruebas que fallan, después la implementación mínima y, al final, la limpieza. Se cierra con `just check` en verde. Las pruebas de requisito se llaman `req_NN_descripcion`.

Orden recomendado: T-01 a T-05 (núcleo), T-06 a T-08 (recorrido), T-09 y T-10 (salidas), T-11 (CLI) y T-12 a T-14 (validación y cierre).

---

## T-01: Tipos base y tabla de lenguajes

**Qué.** En `core`: `LanguageSpec`, `BlockComment`, `StringDelimiter`, `LineCounts` y la tabla con los lenguajes del diseño. `detect_language` por nombre de archivo y por extensión. Añadir `thiserror` y `serde` a las dependencias permitidas de `core` en `rnf_05_*`.

**Aceptación.**
- `req_02_detects_language_by_extension_and_file_name`: `a.rs`, `A.RS`, `Dockerfile`, `Makefile`, `x/y/main.ts`, `datos.xyz` (ninguno).
- La tabla no contiene duplicados de extensión (test).
- `rnf_05_*` sigue en verde con la lista ampliada.

## T-02: Contador, parte 1: blancos, código y comentarios de línea

**Qué.** `analyze_text` con la máquina de estados para líneas en blanco, código y comentarios de línea, y las reglas 1, 3 y 9 del diseño.

**Aceptación.**
- Escenarios F1-SC-01 y F1-SC-05 (`CRLF`, sin salto final, archivo vacío, BOM).
- Propiedades `proptest`: no entra en pánico; `code + comments + blank` es el número de líneas; `CRLF` y `LF` dan el mismo resultado.

## T-03: Contador, parte 2: bloques, anidamiento y cadenas

**Qué.** Comentarios de bloque con profundidad, cadenas con escapes, cadenas multilínea, cadenas raw de Rust y `text_is_comment` (reglas 2 a 8).

**Aceptación.**
- Escenarios F1-SC-02, F1-SC-03 y F1-SC-04.
- Un test por familia de lenguaje (`//`, `#`, `<!-- -->`, sin comentarios, Markdown) y escenario F1-SC-17 (contenido de `<script>` y `<style>`).
- Delimitadores sin cerrar al final del archivo y líneas de un millón de caracteres: sin pánico y sin coste cuadrático.

## T-04: Marcadores TODO, FIXME y HACK

**Qué.** Detección dentro del texto de comentario, como palabra completa e insensible a mayúsculas, integrada en el mismo recorrido de `analyze_text`.

**Aceptación.**
- Escenario F1-SC-06.
- `TODOS`, `todolist` y `mastodon` no son marcadores.
- Numeración de líneas desde 1 con `CRLF`.

## T-05: Agregación e informe

**Qué.** Tipos del informe con `Serialize`, `FileOutcome`, `build_report` puro y el puerto `Reporter` con su error (`thiserror`).

**Aceptación.**
- Escenario F1-SC-13: totales por lenguaje y por carpeta, con la raíz `.` igual al total.
- Propiedad: el resultado de `build_report` no depende del orden de entrada.
- Ordenación estable por código descendente y nombre, y por ruta.
- Sin `HashMap` en las rutas de salida (revisión de código).

## T-06: Recorrido con `ignore` (crate `scan`)

**Qué.** Crear `debtscope-scan` y `scan_repository` hasta la lista ordenada de rutas con las reglas de la sección 6 del diseño (puntos 1, 2 y 6).

**Aceptación.**
- Escenarios F1-SC-07 y F1-SC-10 en directorios temporales (enlaces simbólicos con cfg de plataforma).
- Una raíz inexistente o que es un archivo devuelve `ScanError`.
- Las rutas salen relativas y con `/` también en Windows.

## T-07: Lectura con límites y errores por archivo

**Qué.** Pasos 3 a 5 de la sección 6: lenguaje no reconocido, tamaño máximo, binario, UTF-8 y errores de lectura.

**Aceptación.**
- Escenarios F1-SC-08 y F1-SC-09.
- La prueba de permisos se omite en Windows con `#[cfg(unix)]`.
- Ningún error de un archivo detiene el resto (`req_18_*`).

## T-08: Pipeline paralelo y `--jobs`

**Qué.** `rayon::ThreadPool` propio, `par_iter` y reordenación final.

**Aceptación.**
- Escenario F1-SC-11 a nivel de biblioteca: resultados idénticos con 1, 2 y 8 hilos sobre un árbol generado de cientos de archivos.
- `jobs: Some(1)` usa un solo hilo (test).

## T-09: Salida JSON y esquema

**Qué.** Crear `debtscope-report` con `JsonReporter`, `docs/report-schema.json` y la validación con `jsonschema` como dependencia de desarrollo.

**Aceptación.**
- Escenario F1-SC-12: la salida valida contra el esquema, incluye `schema_version` y no contiene marcas de tiempo ni rutas absolutas.
- Instantánea `insta` de un informe pequeño.
- Un cambio de forma en el informe sin actualizar el esquema hace fallar el test.

## T-10: Salida de terminal

**Qué.** `TerminalReporter` con el formato de la sección 7 del diseño.

**Aceptación.**
- Escenario F1-SC-14 con instantánea `insta`.
- Sin secuencias de escape ANSI.
- Una instantánea con y otra sin archivos omitidos.

## T-11: Subcomando `analyze`

**Qué.** Añadir `analyze` a la CLI con `clap` (`--format`, `--jobs`, `--max-file-size`, `--hidden`), `anyhow` en el binario y los códigos de salida.

**Aceptación.**
- Escenario F1-SC-15 con ejecuciones reales del binario.
- `debtscope analyze . --format json` sobre un árbol de prueba produce el JSON esperado.
- `debtscope` sin argumentos sigue mostrando la ayuda.

## T-12: Oráculo `tokei`

**Qué.** Corpus de archivos con casos de borde en `crates/scan/tests/corpus/`, `tokei.json` generado con `tokei 15.0.0`, `KNOWN_DIFFERENCES.md`, el test de comparación y las recetas `oracle-refresh` y `oracle` en el `justfile`.

**Aceptación.**
- Escenario F1-SC-16: coincidencia exacta archivo a archivo, salvo las diferencias documentadas.
- El corpus cubre los 8 grupos de lenguajes y cada regla del contador.
- `just oracle <ruta>` muestra la diferencia porcentual de líneas de código por lenguaje.

## T-13: Benchmark

**Qué.** `criterion` en `crates/scan/benches/` con `--jobs 1`, `2`, `4` y `N` sobre un árbol generado.

**Aceptación.**
- Resultados guardados en `docs/bitacora.md` con el hardware usado.
- Conclusión explícita: aceleración observada y si el recorrido secuencial limita.

## T-14: Verificación en repositorios reales y cierre

**Qué.** Ejecutar el análisis sobre el propio repositorio y sobre un repositorio grande, comparar con `tokei` (`just oracle`), y cerrar la fase.

**Aceptación.**
- El propio repositorio y uno grande se analizan sin fallar y la diferencia por lenguaje con `tokei` es como máximo del 2 % en los lenguajes sin contenido incrustado; Markdown y HTML se comparan por total de líneas por archivo (ver `design.md`, sección 3.1).
- Se añaden REQ-01 a REQ-05 y REQ-18 a `docs/implemented-requirements.txt`.
- `verify-report.md` con la matriz requisito → prueba → resultado.
- README actualizado con el uso de `analyze`.
- Entrada de la fase 1 en `docs/bitacora.md`.
- `just check` y `just deny` en verde, y la CI en verde en los tres sistemas.
