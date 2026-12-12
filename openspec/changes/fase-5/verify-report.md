# Informe de verificación: fase 5

Fase: informe HTML, distribución y entrega (REQ-17, 20 y 21). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [`tasks.md`](tasks.md).

> **Estado de este informe.** Completo salvo lo que no se puede verificar sin publicar (ver «Pendiente de verificación a mano»): cubre el hito **5.1** (informe HTML, REQ-17), el **5.2** (distribución y entrega, REQ-20 y 21) y la revisión final.

## Resumen de la fase

| Requisito | Resultado | Dónde |
|---|---|---|
| REQ-17 Informe HTML | Cumple | Hito 5.1 |
| REQ-20 Distribución | Cumple en lo comprobable en local; **la primera release está sin publicar** | Hito 5.2 |
| REQ-21 Workflows de usuario y *dogfooding* | Cumple en sintaxis y contenido; **no se han ejecutado en GitHub** | Hito 5.2 |

| Comprobación final | Resultado |
|---|---|
| Pruebas | **1020 correctas** de Rust (`cargo test --workspace --all-features`), 5 ignoradas (comparativos en vivo) y 8 de Python del script de empaquetado (`just package-test`) |
| `clippy -D warnings`, `cargo deny`, `just grammars` (8 entradas), `actionlint` de los cuatro workflows y del ejemplo | Correcto |
| Nombres de prueba citados en este informe | Todos existen (`just verify-names`) |
| Revisiones | Una por hito: **14 hallazgos** (9 + 5), corregidos o aceptados con su motivo |

# Hito 5.1: informe HTML (REQ-17)

## Resumen

| Comprobación | Resultado |
|---|---|
| Pruebas | **1020 correctas** (`cargo test --workspace --all-features`), 5 ignoradas (comparativos en vivo) |
| `clippy -D warnings` (todo el espacio de trabajo y todas las características) y `cargo fmt --check` | Correcto |
| Rendimiento (F5-SC-12) | 20 000 archivos y 5 000 de historia: el HTML se genera en 0,5 s (*debug*) y pesa menos de 8 MiB (`req_17_a_large_report_renders_in_under_5_seconds_and_under_8_mib`) |
| HTML real (F5-SC-16) | El de este repositorio (316 archivos, 39 154 líneas) se abre en un navegador sin errores; el *treemap* se ve con sus patrones y letras (captura revisada a mano). Pesa 277 KiB |
| Mutación de `html` | Ver «Mutación» más abajo: **4 supervivientes, todos equivalentes** |
| Revisión independiente (solo lectura) | 9 hallazgos, todos corregidos con su prueba (más abajo) |

## Matriz de cumplimiento de REQ-17

| Criterio | Resultado | Pruebas |
|---|---|---|
| 17.1 HTML autocontenido, también con `report` | Cumple | `req_17_the_document_never_loads_anything_or_runs_anything`, `req_17_the_document_has_the_policy_and_the_sections_in_order`, `req_17_report_turns_the_analyze_json_into_html_on_stdout`, `req_17_report_writes_the_file_with_output_and_nothing_to_stdout`, `req_17_the_html_does_not_depend_on_the_number_of_threads` |
| 17.2 Nueve secciones con *treemap* SVG generado en Rust | Cumple | `req_17_the_treemap_sits_in_the_hotspots_section_with_author_and_bus_factor`, `req_17_the_summary_has_one_line_each_for_secrets_and_hygiene`, `req_17_without_history_the_history_sections_explain_why`, `req_17_the_layout_of_the_paper_example_is_exact`, `req_17_more_than_300_files_are_collapsed_into_one_other_cell`, `req_17_snapshot_full_report` |
| 17.3 Todo dato del repositorio se escapa | Cumple | `req_17_hostile_text_in_every_field_stays_inert` (cadena hostil en **cada** campo de texto del esquema, con un tokenizador que rechaza cualquier etiqueta o atributo no previsto), `req_17_the_tokenizer_catches_scripts_handlers_and_unknown_attributes` (control), `req_17_the_escaped_text_never_contains_a_markup_or_control_character` (propiedad), `req_17_a_hostile_path_is_escaped_in_title_and_label`, `req_17_report_masks_a_fixed_format_key_planted_in_a_path` |
| 17.4 Sin JavaScript | Cumple | `req_17_long_tables_show_20_rows_and_unfold_up_to_200`, `req_17_the_treemap_is_an_svg_with_title_and_description`, `req_17_the_stylesheet_has_no_external_reference_and_uses_the_palette` |
| 17.5 El color no es el único canal | Cumple | `req_17_the_four_quadrants_have_distinct_names_letters_and_patterns`, `req_17_hotspot_files_carry_letter_and_pattern_not_only_color`, `req_17_status_is_shown_as_text_and_not_only_as_color`, `req_17_every_table_has_caption_and_column_headers`, `req_17_every_text_color_has_at_least_4_5_to_1_on_its_background`, `req_17_graphics_have_at_least_3_to_1_against_what_is_behind_them` |
| Errores sin contenido (F5-SC-09) | Cumple | `req_17_report_rejects_invalid_json_without_echoing_it`, `req_17_report_rejects_schema_3_a_missing_field_and_a_wrong_type`, `req_17_report_fails_cleanly_on_a_missing_directory_non_utf8_or_huge_input`, `req_17_a_failed_report_does_not_create_the_output_file` |

## Decisiones y desviaciones

- **D-08. El *treemap* dibuja también los archivos sin historia**, en gris y sin letra, en lugar de omitirlos. Es más útil (se ve todo el código) y el color no es el único canal en el resto. Se actualizaron L-02 y el diseño.
- El *treemap* y la leyenda van en `hotspots` (como pide la spec) y siguen apareciendo cuando no hay historia; la sección añade entonces el motivo.
- Las dependencias de `dependencies` son solo las **sin fijar** (`range` o `any` sin versión resuelta), en `<details>`; los totales por ecosistema cubren el resto.
- `crates/deps/tests/corpus.rs` ignora las carpetas que un editor deje junto al corpus (apareció un `.gradle/` creado por el entorno de desarrollo y rompía seis pruebas).

## Mutación de `html`

Una primera pasada (`-j 3`, 446 mutantes) dio resultados poco fiables: dos ejecuciones compartían el directorio de compilación y el mismo mutante salió atrapado y superviviente. Se repitió en serie y después, ya con las pruebas nuevas, **sobre las funciones afectadas** (`layout`, `effective_weights`, `row_worst`, `fit`, `draw_cell`, `limited_table`, `squarify`, `treemap`, `summary`, `hotspots`; 162 mutantes): 150 atrapados, 4 *timeouts* (bucles infinitos, cuentan como detectados) y 6 supervivientes, de los que las pruebas de diseños exactos y de límites de fila eliminaron dos. Quedan **4, equivalentes** (W-19). Una pasada nueva de `view.rs`, `escape.rs`, `style.rs` y `mod.rs` (197 mutantes, 132 no compilables) dejó dos supervivientes en `style::luminance` (la rama lineal de la fórmula de contraste), que una aserción con un color oscuro elimina.

## Revisión del hito (T-06)

Revisión de solo lectura del rango de commits, centrada en inyección, fugas, pánicos y spec. **Sin hallazgos** de inyección, fuga, orden no determinista ni límites de lectura. Hallazgos reales, corregidos:

1. **Media:** la suma de líneas de código desbordaba con `u64::MAX` (pánico en *debug*, áreas absurdas en *release*): ahora satura (`req_17_the_code_of_two_huge_files_does_not_overflow`).
2. **Media:** el *treemap* estaba en `composition` y no en `hotspots` (`req_17_the_treemap_sits_in_the_hotspots_section_with_author_and_bus_factor`).
3. **Media:** la tabla de hotspots no tenía autor principal ni *bus factor* (misma prueba).
4. **Baja:** el *treemap* y la spec no coincidían sobre los archivos sin historia (D-08).
5. **Baja:** `summary` sin la línea de secretos y la de higiene (`req_17_the_summary_has_one_line_each_for_secrets_and_hygiene`).
6. **Baja:** `dependencies` listaba todas las dependencias, y el límite de 200 podía dejar fuera justo las sin fijar (`req_17_only_unpinned_dependencies_are_listed_with_their_manifest`).
7. **Baja:** la tabla de marcadores no tenía límite (`req_17_many_distinct_marker_kinds_are_capped_like_any_other_list`).
8. **Baja:** el mensaje de error no seguía el diseño (`cannot render the report: <ruta>: <causa>`; comprobado en `req_17_report_rejects_invalid_json_without_echoing_it`).
9. **Baja:** una ruta con el valor interno que marcaba la celda «other» se pintaba como ella (`req_17_a_file_named_like_an_internal_marker_is_just_a_file`).

## Avisos

- **W-19.** Cuatro mutantes equivalentes en `treemap::layout`: `count > 0` frente a `count >= 0` (con `count == 0` la comparación con infinito no cambia nada) y tres en los redondeos de la última celda y de la última fila, que dan el mismo resultado salvo por errores de 1e-12.
- **W-20.** El contraste está comprobado con la fórmula WCAG sobre la paleta, no con una herramienta de accesibilidad externa ni con un lector de pantalla.
- **W-21.** El HTML se revisó en un solo navegador (el integrado del editor) y a un solo ancho de ventana.

# Hito 5.2: distribución y entrega (REQ-20 y 21)

## Matriz de cumplimiento

| Criterio | Resultado | Pruebas o comprobación |
|---|---|---|
| 20.1 Release desde un tag con binarios (macOS arm64 como mínimo) y sumas SHA-256 | **Parcial:** el empaquetado se prueba en local; el workflow tiene sintaxis válida, permisos mínimos (`contents: write` solo al publicar) y tres destinos, pero no se ha ejecutado | `req_20_the_release_workflow_builds_three_targets_and_only_publish_can_write`; `scripts/test_package_release.py` (8 pruebas: archivo con binario, `README.md` y `LICENSE`; `.sha256` que `shasum -c` acepta; zip en Windows; tag que no coincide; destino con `..` o salto de línea; reproducible) |
| 20.2 Instalación en tres pasos y `cargo install --git` | Cumple en el texto; **sin probar en un Mac limpio** | `req_20_the_readme_explains_the_install_in_three_steps_and_with_cargo` |
| 21.1 Workflow de ejemplo y *dogfooding* | Cumple en contenido y sintaxis; sin ejecutar | `req_21_the_example_and_the_dogfooding_workflows_analyze_with_full_history`; `actionlint` |
| Entrega: slides, guion del vídeo, README final | Hechos; el **vídeo** y la **demo en Pages** quedan pendientes | [`docs/entrega/`](../../../docs/entrega) y README (secciones «Comparación…», «Trazabilidad…» y «Entrega») |

## Revisión del hito (T-10)

Revisión independiente de solo lectura de scripts, workflows y documentación. Sin hallazgos de inyección en los workflows, de permisos ni de enlaces rotos; la tabla de trazabilidad del README coincide con las pruebas reales. Hallazgos:

1. **Media (corregido):** el README decía que el binario queda en `./debtscope` tras descomprimir; el archivo lo guarda dentro de una carpeta `debtscope-<versión>-<destino>/`. Texto corregido (paso 3 y nota de Gatekeeper).
2. **Baja (corregido):** `analyze . > report.json` creaba el JSON dentro del árbol analizado y se contaba a sí mismo. Ahora se escribe en `$RUNNER_TEMP`, en el ejemplo y en el *dogfooding* (`req_21_…` lo comprueba).
3. **Baja (corregido):** el empaquetado validaba tag y destino con `match` y `$`, que acepta un salto de línea final; ahora `fullmatch` (con dos casos nuevos en `test_package_release.py`).
4. **Baja (corregido):** la salida de ejemplo del README tenía cifras anteriores; se indica que es la del cierre de la fase 2. Las slides y el guion hablan de «unos 320 archivos».
5. **Aviso (corregido de forma preventiva):** no estaba garantizado `python3` en `windows-latest` con `shell: bash`; `release.yml` instala Python con `actions/setup-python` y llama a `python`. **A confirmar en la primera ejecución.**

El revisor atribuía a este hito un recuento de pruebas distinto; el de 1020 ya incluye las tres de `repo_rules.rs` y se volvió a medir tras las correcciones.

## Pendiente de verificación a mano

- **P-01.** Empujar y ver la CI en Ubuntu, macOS y Windows, con los workflows nuevos (`ci.yml` ejecuta ahora las pruebas de Python).
- **P-02.** Publicar la etiqueta `v0.1.0` y comprobar que `release.yml` crea la release con los tres binarios y `SHA256SUMS`.
- **P-03.** Instalar siguiendo el README en un Mac limpio (descarga desde el navegador y desde `curl`, y `cargo install --git`).
- **P-04.** Activar GitHub Pages (origen: GitHub Actions) y comprobar el *dogfooding*; activar los avisos privados de vulnerabilidades que cita `SECURITY.md`.
- **P-05.** Grabar el vídeo con el guion y completar la tabla «Entrega» del README.

## Avisos

- **W-22.** `release.yml` y `dogfood.yml` no se han ejecutado: el paquete se prueba en local y los YAML con `actionlint`, pero un fallo de entorno (permisos, nombres de artefactos, `python` en Windows) solo aparecería al ejecutarlos.
- **W-23.** Los binarios no están firmados ni notarizados (L-03); en macOS hace falta `xattr -d com.apple.quarantine` si se descargan desde el navegador.
