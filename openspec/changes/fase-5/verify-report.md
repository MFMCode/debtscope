# Informe de verificación: fase 5

Fase: informe HTML, distribución y entrega (REQ-17, 20 y 21). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [`tasks.md`](tasks.md).

> **Estado de este informe.** Completo. La publicación se verificó el 2026-12-12 (ver «Verificación tras publicar»); queda pendiente solo lo señalado en «Pendiente de verificación a mano»: cubre el hito **5.1** (informe HTML, REQ-17), el **5.2** (distribución y entrega, REQ-20 y 21) y la revisión final.

## Resumen de la fase

| Requisito | Resultado | Dónde |
|---|---|---|
| REQ-17 Informe HTML | Cumple | Hito 5.1 |
| REQ-20 Distribución | Cumple: release `v0.1.0` publicada con los tres binarios y `SHA256SUMS`; instalación comprobada en macOS arm64 con `curl`. Sin probar la descarga desde el navegador en un Mac limpio. *Actualizado el 2026-12-13:* descarga desde el navegador y `cargo install --git` verificados en macOS (ver P-03) | Hito 5.2 |
| REQ-21 Workflows de usuario y *dogfooding* | Cumple: el *dogfooding* se ejecutó en GitHub y publicó la demo en Pages. El workflow de ejemplo no se ha ejecutado | Hito 5.2 |

| Comprobación final | Resultado |
|---|---|
| Pruebas | **1023 correctas** de Rust (`cargo test --workspace --all-features`), 5 ignoradas (comparativos en vivo) y 8 de Python del script de empaquetado (`just package-test`) |
| `clippy -D warnings`, `cargo deny`, `just grammars` (8 entradas), `actionlint` de los cuatro workflows y del ejemplo | Correcto |
| Nombres de prueba citados en este informe | Todos existen (`just verify-names`) |
| Revisiones | Una por hito: **14 hallazgos** (9 + 5), corregidos o aceptados con su motivo |

# Hito 5.1: informe HTML (REQ-17)

## Resumen

| Comprobación | Resultado |
|---|---|
| Pruebas | **1023 correctas** (`cargo test --workspace --all-features`), 5 ignoradas (comparativos en vivo) |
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
- **W-21.** *(Revisado el 2026-12-12.)* El HTML solo se había mirado a un ancho de ventana. Al probarlo a 360, 768, 1280 y 1920 px en el navegador integrado del editor (Chromium) apareció un defecto real a 360 px: las tablas de varias columnas se aplastaban hasta una letra por línea (`overflow-wrap:anywhere` sin ancho mínimo) y las etiquetas del *treemap* quedaban de unos 4 px. Corregido: cada tabla y el *treemap* van en un recuadro desplazable en horizontal (`<div class="scroll" role="region" tabindex="0">`, accesible con el teclado), las cabeceras no se parten y, por debajo de 48 rem, las tablas ocupan al menos su contenido y el *treemap* mide como mínimo 720 px (`req_17_every_table_and_the_treemap_scroll_inside_a_focusable_named_region`). Con el cambio no hay desbordamiento horizontal de la página a ningún ancho y a 1280 y 1920 px nada se desplaza. **Sigue sin probarse** en Safari ni Firefox, en un móvil real ni con un lector de pantalla; los *tooltips* `<title>` del *treemap* no se ven al tocar en pantallas táctiles.

# Hito 5.2: distribución y entrega (REQ-20 y 21)

## Matriz de cumplimiento

| Criterio | Resultado | Pruebas o comprobación |
|---|---|---|
| 20.1 Release desde un tag con binarios (macOS arm64 como mínimo) y sumas SHA-256 | Cumple: el empaquetado se prueba en local y `release.yml` se ejecutó en GitHub (permisos mínimos, `contents: write` solo al publicar); ver «Verificación tras publicar» | `req_20_the_release_workflow_builds_three_targets_and_only_publish_can_write`; `scripts/test_package_release.py` (8 pruebas: archivo con binario, `README.md` y `LICENSE`; `.sha256` que `shasum -c` acepta; zip en Windows; tag que no coincide; destino con `..` o salto de línea; reproducible) |
| 20.2 Instalación en tres pasos y `cargo install --git` | Pasos 1 a 3 comprobados con `curl` en macOS arm64; `cargo install --git` y la descarga desde el navegador sin probar. *Actualizado el 2026-12-12:* `cargo install --git` comprobado en Windows; en macOS sigue sin probar. *Actualizado el 2026-12-13:* descarga desde el navegador y `cargo install --git` comprobados en macOS arm64 con la v0.1.2 (ver P-03) | `req_20_the_readme_explains_the_install_in_three_steps_and_with_cargo` |
| 21.1 Workflow de ejemplo y *dogfooding* | *Dogfooding* ejecutado en GitHub (ejecución 3, correcta); el ejemplo, solo con `actionlint` | `req_21_the_example_and_the_dogfooding_workflows_analyze_with_full_history`; `actionlint` |
| Entrega: slides, guion del vídeo, README final | Hechos; el **vídeo** y la **demo en Pages** quedan pendientes | [`docs/entrega/`](../../../docs/entrega) y README (secciones «Comparación…», «Trazabilidad…» y «Entrega») |

## Revisión del hito (T-10)

Revisión independiente de solo lectura de scripts, workflows y documentación. Sin hallazgos de inyección en los workflows, de permisos ni de enlaces rotos; la tabla de trazabilidad del README coincide con las pruebas reales. Hallazgos:

1. **Media (corregido):** el README decía que el binario queda en `./debtscope` tras descomprimir; el archivo lo guarda dentro de una carpeta `debtscope-<versión>-<destino>/`. Texto corregido (paso 3 y nota de Gatekeeper).
2. **Baja (corregido):** `analyze . > report.json` creaba el JSON dentro del árbol analizado y se contaba a sí mismo. Ahora se escribe en `$RUNNER_TEMP`, en el ejemplo y en el *dogfooding* (`req_21_…` lo comprueba).
3. **Baja (corregido):** el empaquetado validaba tag y destino con `match` y `$`, que acepta un salto de línea final; ahora `fullmatch` (con dos casos nuevos en `test_package_release.py`).
4. **Baja (corregido):** la salida de ejemplo del README tenía cifras anteriores; se indica que es la del cierre de la fase 2. Las slides y el guion hablan de «unos 320 archivos».
5. **Aviso (corregido de forma preventiva):** no estaba garantizado `python3` en `windows-latest` con `shell: bash`; `release.yml` instala Python con `actions/setup-python` y llama a `python`. **Confirmado:** los trabajos de Windows de las dos ejecuciones de `Release` terminaron bien.

El revisor atribuía a este hito un recuento de pruebas distinto; el recuento (ahora 1023) ya incluye las tres de `repo_rules.rs` y se volvió a medir tras las correcciones.

## Verificación tras publicar (2026-12-12)

| Punto | Resultado |
|---|---|
| **P-01** CI en los tres sistemas con los workflows nuevos | Hecho. Ejecuciones 34 (`e36ba1d`), 35 (`3f55d2b`), 36 (`7eedf22`) y 37 (`404607c`) correctas en Ubuntu, macOS y Windows, incluidas las pruebas de Python. La 36 se canceló una vez sin llegar a empezar (cola de concurrencia) y se relanzó |
| **P-02** Release `v0.1.0` | Hecho. La primera ejecución (nº 1, `e36ba1d`) falló solo en macOS: el trabajo con la etiqueta `macos-14` se canceló sin ejecutar ningún paso. Se cambió a `macos-latest` (`3f55d2b`, la etiqueta que ya usa la CI) y la ejecución nº 2 publicó la release con `debtscope-v0.1.0-aarch64-apple-darwin.tar.gz`, `…-x86_64-unknown-linux-gnu.tar.gz`, `…-x86_64-pc-windows-msvc.zip`, sus `.sha256` y `SHA256SUMS` |
| **P-03** Instalación según el README | Parcial. Pasos 1 a 3 comprobados en macOS arm64 con `curl`: `shasum -a 256 -c SHA256SUMS --ignore-missing` da `OK`, el archivo se descomprime en `debtscope-v0.1.0-aarch64-apple-darwin/`, `./debtscope --version` da `debtscope 0.1.0` y analiza este repositorio. **Sin probar:** la descarga desde el navegador (cuarentena y `xattr`), un Mac limpio y `cargo install --git`. *Actualizado el 2026-12-12:* `cargo install --git https://github.com/MFMCode/debtscope --locked debtscope-cli` compila e instala en Windows x86_64 (`fefd1ae`), y `debtscope --version` da `debtscope 0.1.1`; en macOS sigue sin probar. *Actualizado el 2026-12-13, con la v0.1.2 en un Mac arm64 corporativo con Rust y Xcode preinstalados, no recién instalado; `otool -L` muestra que el binario solo enlaza `/usr/lib/libSystem.B.dylib`, así que no depende de nada de lo instalado:* (1) descargado con Firefox, `shasum -a 256 -c SHA256SUMS --ignore-missing` da `OK`; el binario extraído con `tar` conserva `com.apple.quarantine` (`0081;…;Firefox;`) y la primera ejecución abre la ventana de Gatekeeper («no se ha podido verificar que no contenga software malicioso», con «Trasladar a la papelera» y «Aceptar»); tras `xattr -d com.apple.quarantine ./debtscope`, `--version` da `debtscope 0.1.2`, `analyze` funciona (fuera de un repositorio Git omite la historia y lo dice) y el HTML se abre; (2) `cargo install --git https://github.com/MFMCode/debtscope --locked debtscope-cli` instala `v0.1.2` (`9cd7f41`) con `rustc 1.100.1`. **Sin probar:** la descarga con Safari, que podría descomprimir el `.tar.gz` por su cuenta. **Hecho** |
| **P-04** GitHub Pages | Hecho: con el origen en GitHub Actions, el *dogfooding* (disparado por `workflow_run` al terminar `Release`) publicó <https://mfmcode.github.io/debtscope/> (respuesta 200). Con el origen «Deploy from a branch» el despliegue no habría funcionado. **Sin comprobar:** los avisos privados de vulnerabilidades que cita `SECURITY.md`. *Actualizado el 2026-12-12:* activados (la API de GitHub responde `enabled: true`) |
| **P-05** Vídeo | **Pendiente**: grabarlo con el guion y completar la tabla «Entrega» del README. *Actualizado el 2026-12-13:* grabado y adjuntado en el formulario de entrega del TFM; no se publica, y el README lo indica. **Hecho** |

## Avisos

- **W-22.** *(Resuelto el 2026-12-12.)* `release.yml` y `dogfood.yml` se ejecutaron en GitHub; el único fallo fue la etiqueta de ejecutor `macos-14` (ver P-02). El workflow de ejemplo (`examples/github-workflow.yml`) sigue sin ejecutarse: solo lo cubren `actionlint` y una prueba de contenido. *Actualizado el 2026-12-12:* ejecutado sin cambios en un repositorio del autor (`MFMCode/entregable_4`). Con la v0.1.1 falló en `report` por un defecto real, corregido en la v0.1.2 (ver la bitácora). Con la v0.1.2 terminó bien: descarga y suma, análisis, HTML y artefacto (<https://github.com/MFMCode/entregable_4/actions/runs/49035955588>). **Resuelto.**
- **W-24.** *(Corregido.)* El primer binario publicado (`v0.1.0`) rechazaba el JSON que escribe `>` en el PowerShell 5 de Windows (UTF-16), así que `debtscope report r.json -o r.html` no creaba el HTML. Lo detectó el usuario al leer las instrucciones de instalación para Windows; no se había probado en Windows. Desde `main`, `report` admite UTF-8 con o sin BOM y UTF-16 con BOM (`req_17_report_reads_json_saved_by_windows_powershell_as_utf16_or_with_a_bom`). El binario `v0.1.0` seguirá fallando: con él, en PowerShell 5 usa `cmd /c ".\debtscope.exe analyze RUTA --format json > r.json"`.
- **W-23.** Los binarios no están firmados ni notarizados (L-03); en macOS hace falta `xattr -d com.apple.quarantine` si se descargan desde el navegador.
