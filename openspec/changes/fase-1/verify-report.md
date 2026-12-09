# Informe de verificación: fase 1

Fase: recorrido, conteo y salidas (REQ-01 a REQ-05 y REQ-18). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [`tasks.md`](tasks.md).

## Resumen

| Comprobación | Resultado |
|---|---|
| `just check` (formato, `clippy -D warnings`, pruebas) | Correcto |
| Pruebas | **110 ejecutadas, 110 correctas**; 1 comparación en vivo marcada como ignorada (`just oracle`) |
| `just deny` (licencias, avisos de seguridad, fuentes) | Correcto |
| Cobertura (`cargo llvm-cov`) | **97,3 % de líneas, 98,1 % de regiones** |
| Mutación (`cargo-mutants`) | Sin mutantes supervivientes en `core`, `scan`, `report` y `cli` |
| Análisis del propio repositorio | Correcto: 33 archivos, 3482 líneas de código, en menos de un segundo |
| Análisis de un árbol real grande (solo en local) | Correcto: 3233 archivos analizados y 4 omitidos por tamaño, en 0,30 s con 8 hilos |
| Determinismo | JSON idéntico byte a byte con 1, 2, 4 y 8 hilos (mismo `md5` sobre 1 MB) |
| Concordancia con `tokei` 15.0.0 | Exacta archivo a archivo en el corpus salvo 5 diferencias documentadas; ver los avisos |

## Matriz de cumplimiento de requisitos

Los criterios son los de [`docs/spec.md`](../../../docs/spec.md), sección 4.3.

| Requisito | Criterio | Pruebas principales | Resultado |
|---|---|---|---|
| REQ-01 | 1. Respeta `.gitignore` e `.ignore`, también fuera de un repositorio | `req_01_respects_gitignore_and_ignore_files_even_outside_a_git_repository` | Cumple |
| REQ-01 | 2. Omite binarios y archivos grandes y los registra con su motivo | `req_01_files_at_the_limit_are_analyzed_and_larger_ones_are_skipped`, `req_18_binary_files_are_skipped_but_only_the_first_bytes_are_inspected`, `req_18_problem_files_do_not_stop_the_analysis_and_are_reported_with_their_reason` | Cumple |
| REQ-01 | 3. No sigue enlaces simbólicos ni cae en ciclos | `req_01_symbolic_links_are_not_followed_even_when_they_form_a_cycle` | Cumple |
| REQ-01 | 4. Un archivo ilegible o no UTF-8 se registra y se continúa | `req_18_files_that_are_not_utf8_are_skipped_and_a_bom_is_accepted`, `req_18_unreadable_files_and_directories_are_reported_and_the_rest_is_analyzed` | Cumple |
| REQ-02 | 1. Detección por nombre y extensión | `req_02_detects_language_by_extension_and_file_name`, `req_02_file_name_wins_over_extension_and_windows_separators_work` | Cumple |
| REQ-02 | 2. Conteo para las 8 familias con una tabla de datos | `req_02_every_language_in_the_table_has_a_sample_that_exercises_its_syntax`, `req_02_the_corpus_has_a_file_for_every_language_in_the_table` | Cumple |
| REQ-02 | 3. Anidados, comentarios en cadenas, líneas mixtas, sin salto final y `CRLF` | `req_02_nested_block_comments_only_where_the_language_allows_them`, `req_02_comment_markers_inside_strings_are_code`, `req_02_block_comments_mixed_with_code`, `req_02_handles_crlf_missing_final_newline_empty_input_and_bom`, `req_02_crlf_and_lf_give_the_same_counts` | Cumple |
| REQ-02 | 4. Agregación por lenguaje y por carpeta | `req_02_aggregates_totals_by_language_and_by_directory`, `req_02_root_directory_and_language_totals_match_the_summary` | Cumple |
| REQ-02 | 5. Verificación contra `tokei` (±2 %) | `req_02_the_counter_matches_tokei_on_the_corpus_except_for_documented_differences`, comparación en vivo `just oracle` | Cumple con avisos W-01 y W-02 |
| REQ-03 | 1. Marcadores con archivo y línea, solo en comentarios | `req_03_markers_are_only_taken_from_comments`, `req_03_finds_markers_after_code_and_inside_block_comments`, `req_03_markers_are_listed_with_their_path_sorted_by_path_line_and_kind` | Cumple |
| REQ-04 | 1. Salida en terminal y JSON con `schema_version` | `req_04_the_default_format_is_the_terminal_table`, `req_04_analyze_prints_the_json_report_of_a_directory` | Cumple |
| REQ-04 | 2. El JSON cumple el esquema publicado | `req_04_the_output_validates_against_the_published_schema`, `req_04_the_schema_rejects_reports_that_change_shape` (11 deformaciones) | Cumple |
| REQ-04 | 3. Salida determinista | `req_04_the_output_is_deterministic_and_ends_with_one_newline`, `req_04_report_does_not_depend_on_the_order_of_the_input`, `req_05_the_report_is_identical_for_any_number_of_jobs` | Cumple |
| REQ-05 | 1. Análisis en paralelo con `rayon` | `req_05_results_do_not_depend_on_the_number_of_threads_and_follow_path_order`; benchmark | Cumple |
| REQ-05 | 2. `--jobs N` y `--jobs 1` secuencial con el mismo resultado | `req_05_the_pool_has_the_requested_number_of_threads`, `req_05_the_report_is_identical_for_any_number_of_jobs` | Cumple |
| REQ-18 | 1. Un archivo defectuoso no detiene el análisis | `req_18_problem_files_do_not_stop_the_analysis_and_are_reported_with_their_reason`, `req_18_unreadable_or_missing_files_are_skipped` | Cumple |
| REQ-18 | 2. Sin pánico con ninguna entrada | `req_02_never_panics_and_accounts_for_every_line` (propiedad), `req_02_unclosed_delimiters_at_end_of_file_and_very_long_lines_do_not_panic`, lints `unwrap_used`, `expect_used` y `panic` denegados en `core` | Cumple |

## Matriz de escenarios

| Escenario | Pruebas |
|---|---|
| F1-SC-01 Clasificación de líneas | `req_02_classifies_blank_comment_and_code_lines` |
| F1-SC-02 Anidamiento | `req_02_nested_block_comments_only_where_the_language_allows_them`, `req_02_nesting_depth_is_tracked_across_several_levels` |
| F1-SC-03 Cadenas con apariencia de comentario | `req_02_comment_markers_inside_strings_are_code`, `req_02_rust_raw_strings_and_char_literals`, `req_02_raw_strings_close_where_they_should_wherever_they_start` |
| F1-SC-04 Cadenas multilínea y comentarios vacíos | `req_02_multiline_strings_are_code_and_single_line_strings_end_at_the_newline`, `req_02_blank_lines_inside_comments_and_strings_are_not_blank` |
| F1-SC-05 Finales de línea y último salto | `req_02_handles_crlf_missing_final_newline_empty_input_and_bom`, `req_02_the_crlf_fixture_really_has_crlf_line_endings` |
| F1-SC-06 Marcadores | `req_03_markers_are_only_taken_from_comments`, `req_03_ignores_markers_that_are_part_of_another_word` |
| F1-SC-07 Qué se recorre | `req_01_respects_gitignore_and_ignore_files_even_outside_a_git_repository`, `req_01_skips_hidden_files_unless_requested_and_never_enters_git` |
| F1-SC-08 Archivos omitidos | `req_18_problem_files_do_not_stop_the_analysis_and_are_reported_with_their_reason` |
| F1-SC-09 Lenguaje no reconocido | `req_01_unrecognized_files_are_not_read`, `req_01_counts_skipped_and_unrecognized_files_apart_from_analyzed_ones` |
| F1-SC-10 Enlaces simbólicos | `req_01_symbolic_links_are_not_followed_even_when_they_form_a_cycle` |
| F1-SC-11 Determinismo | `req_05_results_do_not_depend_on_the_number_of_threads_and_follow_path_order`, `req_05_the_report_is_identical_for_any_number_of_jobs`, `req_04_the_json_output_has_no_absolute_paths`, `req_04_the_output_has_no_timestamps_or_absolute_paths` |
| F1-SC-12 JSON versionado y esquema | `req_04_the_output_validates_against_the_published_schema`, `req_04_the_json_text_matches_the_reference_snapshot` |
| F1-SC-13 Agregación | `req_02_aggregates_totals_by_language_and_by_directory` |
| F1-SC-14 Terminal | `req_04_the_terminal_report_shows_languages_totals_markers_skipped_and_unrecognized`, `req_04_the_output_has_no_colors_no_trailing_spaces_and_one_final_newline` |
| F1-SC-15 Errores de uso y de entrada | `req_18_a_missing_or_non_directory_path_is_a_fatal_error_with_exit_code_1`, `req_18_usage_errors_exit_with_code_2` |
| F1-SC-16 Concordancia con `tokei` | `req_02_the_counter_matches_tokei_on_the_corpus_except_for_documented_differences`; `just oracle` |
| F1-SC-17 `<script>` y `<style>` | `req_02_html_script_and_style_content_is_code_even_with_comment_lookalikes`, `req_02_html_unclosed_script_and_unclosed_comment_inside_it_do_not_swallow_the_file` |

## Avisos

- **W-01. Lenguajes incrustados.** `tokei` atribuye el código de los bloques de Markdown y el contenido de `<script>` y `<style>` a otros lenguajes, y los comentarios de documentación de Rust a Markdown. `debtscope` no distingue lenguajes incrustados. Por eso Markdown y HTML se comparan por total de líneas del archivo, donde coinciden (Markdown 1331 = 1331 líneas en este repositorio; HTML −0,02 % en el árbol real). Ver `design.md`, sección 3.1.
- **W-02. JavaScript, −3,06 % en líneas de código frente a `tokei` en un árbol real.** Difieren 32 de 941 archivos, todos *bundles* de `node_modules`, y es un error de `tokei`: un recuento independiente coincide con `debtscope` en los 15 archivos verificables y con `tokei` en ninguno. En el total de líneas por archivo, JavaScript coincide al 0,00 %. Detalle y método en `crates/scan/tests/oracle/KNOWN_DIFFERENCES.md`.
- **W-03. Ignores globales de Git.** Los respeta `ignore` por defecto, pero ninguna prueba los cubre, porque dependen de la configuración del usuario.
- **W-04. Archivos de un lenguaje desconocido.** Se cuentan como no reconocidos y no se abren. Un binario con una extensión que no está en la tabla no aparece como omitido por binario, aunque sí cuenta en `unrecognized_files`.
- **W-05. Pruebas de permisos solo en Unix.** Se saltan en Windows y cuando el usuario puede leer igualmente, por ejemplo como `root`. El resto de las pruebas se ejecuta en los tres sistemas en la CI.
- **W-06. Rendimiento.** Medido en una sola máquina y con la caché del sistema caliente; no se ha medido memoria. Con 8 hilos, el recorrido secuencial pesa el 48 % del tiempo en el árbol real (ver `docs/bitacora.md`).
- **W-07. Cobertura de `language.rs` (74,6 % de líneas).** Es una tabla de datos; su sintaxis se verifica con una muestra por lenguaje y con el oráculo, no ejecutando cada línea.
- **W-08. Comparación en vivo manual.** `just oracle <ruta>` requiere `tokei` instalado y no forma parte de la CI.

## Cumplimiento de la arquitectura

- `debtscope-core` solo depende de `serde` y `thiserror`; la prueba `rnf_05_core_depends_only_on_allowed_crates` lo comprueba y se vio fallar a propósito.
- `unsafe_code` está prohibido en todo el workspace; `unwrap`, `expect` y `panic` están denegados en `core`.
- `Reporter` tiene dos implementaciones reales (JSON y terminal). `HistorySource`, `Analyzer` y `RegistryClient` aún no existen, porque nacen con su fase.
- Todo el análisis por archivo es una función pura (`analyze_text`); la entrada/salida y el paralelismo viven en `debtscope-scan`.
- Las salidas se ordenan con `BTreeMap` y ordenaciones explícitas; no hay `HashMap` en la ruta del informe.
- Añadir un lenguaje es una fila en la tabla, una muestra en `SAMPLES` y un archivo en el corpus: no se toca el motor. Así se añadieron las cadenas de TOML y el contenido de `<script>`, que sí exigieron un campo nuevo en la tabla.

## Mutación

| Alcance | Mutantes | Detectados | Por *timeout* | No compilables | Supervivientes |
|---|---|---|---|---|---|
| `core` completo | 182 | 142 | 21 | 19 | 0 |
| `analyze.rs` y `language.rs`, tras las cadenas de TOML y `<script>` | 167 | 134 | 22 | 11 | 0 |
| `language.rs`, tras el cierre de TOML | 52 | 48 | 0 | 4 | 0 |
| `scan` | 24 | 20 | 0 | 4 | 0 |
| `report` | 26 | 26 | 0 | 0 | 0 |
| `cli` | 6 | 6 | 0 | 0 | 0 |

Los mutantes por *timeout* provocan bucles infinitos, y se consideran detectados por colgarse. La primera pasada dejó supervivientes que mostraron huecos reales de pruebas, que se cubrieron (ver `docs/bitacora.md`).

## Archivos

Desde el cierre de la fase 0 (`4879517`): 20 commits, 61 archivos, +6522 y −84 líneas.

**Crates nuevos:** `debtscope-scan` (recorrido, lectura y paralelismo) y `debtscope-report` (JSON y terminal).
**Documentación nueva:** `openspec/changes/fase-1/` (propuesta, especificación, diseño, tareas y este informe), `docs/report-schema.json`, `crates/scan/tests/oracle/KNOWN_DIFFERENCES.md`.
**Datos de prueba:** corpus de 26 archivos y `tokei.json` en `crates/scan/tests/oracle/`.
**Herramientas:** recetas `bench`, `oracle` y `oracle-refresh` en el `justfile`.

## Conclusión

La fase 1 cumple sus criterios de salida:

- Analiza el propio repositorio y un árbol real de más de 10 000 archivos sin fallar.
- Coincide con `tokei` con una tolerancia de ±2 % en los lenguajes sin contenido incrustado, salvo un caso (JavaScript) donde el error es de `tokei` y está demostrado.
- Un archivo ilegible, binario, demasiado grande o no UTF-8 no detiene el análisis y se informa con su motivo.
- Existe un benchmark de `--jobs 1` frente a `--jobs N`, con conclusiones explícitas.
- Cada requisito implementado tiene pruebas con su identificador, y la CI falla si falta alguna.
