# Informe de verificación: fase 2

Fase: historia de Git, hotspots, autores y acoplamiento (REQ-06 a REQ-09, y las partes de REQ-11 y REQ-18 que necesitan). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [`tasks.md`](tasks.md).

## Resumen

| Comprobación | Resultado |
|---|---|
| `just check` (formato, `clippy -D warnings` y pruebas, con todas las *features*) | Correcto |
| Pruebas | **329 ejecutadas, 329 correctas** con todas las *features*, repetidas 5 veces con `nextest` y 3 con 24 hilos de `cargo test` sin ningún fallo; 3 comparaciones en vivo ignoradas (`just oracle`, `just oracle-history`, `just differential`) |
| `just deny` (con todas las *features*) | Correcto; `uluru` (MPL-2.0, solo con `gix`) como excepción documentada |
| Cobertura (`cargo llvm-cov`, todas las *features*) | **98,6 % de líneas**; los módulos nuevos, entre el 97,2 % y el 100 % |
| Mutación (`cargo-mutants`) | Sin mutantes supervivientes en los módulos nuevos de `core`, en `history` (con y sin `gix`), en `cli/main.rs`, en `report/terminal.rs` y en `scan/read.rs` |
| Repositorios reales | `debtscope`, `ripgrep` (2381 commits), `cargo` (24 099) y `rustc-serialize` (dormido) analizados sin fallar; ver `docs/bitacora.md` |
| Oráculo `git log --name-only` | 10 de 10 en `debtscope` y `ripgrep`; 7 de 10 en `cargo`, y las 3 diferencias son archivos renombrados |
| Prueba diferencial `git` frente a `gix` | 16 escenarios sintéticos idénticos; informe idéntico byte a byte en `dormant`, `ripgrep` y `cargo` |
| Determinismo | JSON idéntico con `--jobs 1` y `--jobs 8`, también en `cargo` |
| Revisión de calidad posterior (`docs/bitacora.md`) | 5 defectos corregidos; sin pánicos con fechas extremas, sin carreras, determinista entre `git` y `gix` con `--jobs` aleatorio |
| Código de producción para Windows | Compila y pasa `clippy -D warnings` con `--target x86_64-pc-windows-msvc` (sin dependencias de desarrollo) |
| CI en tres sistemas | Al cerrar la fase estaba pendiente de empujar (las pruebas de Windows solo se pueden ejecutar allí). **Actualización (2026-12-12):** publicada; la CI de GitHub pasa en Ubuntu, macOS y Windows (ejecuciones 34 a 37) |

## Matriz de cumplimiento de requisitos

Los criterios son los de [`docs/spec.md`](../../../docs/spec.md), sección 4.3.

| Requisito | Criterio | Pruebas principales | Resultado |
|---|---|---|---|
| REQ-06 | 1. Historia mediante el puerto `HistorySource`, con adaptadores `git` CLI y `gix` | `req_06_the_analysis_does_not_depend_on_the_concrete_history_adapter`, `req_06_the_commits_carry_id_time_author_and_line_counts_newest_first`, `req_06_both_adapters_agree_on_a_plain_history_with_several_authors` | Cumple |
| REQ-06 | 2. Ventana `auto`: fin en el último commit, 12 meses, mínimo 100 y tope 5000 | `req_06_auto_in_a_live_repository_ends_at_the_last_commit_and_covers_12_months`, `req_06_auto_in_a_dormant_repository_ends_at_the_last_commit_not_at_today`, `req_06_auto_extends_to_the_minimum_when_the_last_year_has_too_few_commits`, `req_06_auto_caps_the_commits_and_starts_at_the_oldest_kept`, `req_06_the_minimum_is_met_exactly_at_100_but_not_at_99`, `req_06_exactly_the_maximum_in_the_last_year_is_not_a_cap`, `req_06_a_single_commit_is_a_whole_history_window_of_zero_width` | Cumple |
| REQ-06 | 3. El informe indica la ventana y por qué | `req_06_the_window_is_reported_with_dates_reason_and_half_life`, `req_06_the_window_commits_and_quadrants_are_shown_with_their_reason`, `req_06_the_history_block_uses_the_published_names` | Cumple |
| REQ-06 | 4. Anulación con `--since`, `--until`, `--max-commits` y `--half-life` | `req_06_a_manual_window_overrides_the_automatic_one`, `req_06_max_commits_keeps_the_most_recent_ones`, `req_06_the_options_reach_the_query_and_the_window`, `req_06_invalid_history_options_are_usage_errors_that_name_the_option` | Cumple |
| REQ-06 | 5. Sin repositorio Git se omite la historia y se indica, sin fallar | `req_06_without_history_available_the_analysis_still_succeeds_and_says_why`, `req_06_a_history_that_cannot_be_read_is_reported_but_does_not_stop_the_analysis`, `req_06_no_history_skips_git_silently`, `req_06_every_history_error_maps_to_its_reason` | Cumple |
| REQ-06 | 6. Los dos adaptadores producen el mismo resultado (prueba diferencial) | `req_06_both_adapters_count_the_same_lines_on_many_kinds_of_edits`, `req_06_both_adapters_agree_on_binary_empty_and_renamed_empty_files`, `req_07_both_adapters_agree_on_renames_exact_edited_and_too_different`, `req_06_both_adapters_agree_on_symlinks_executable_bits_and_submodule_entries`, `req_06_both_adapters_report_the_same_errors`, `req_06_the_gix_backend_produces_the_same_report_as_the_git_backend`; comparación en vivo `just differential` | Cumple con el aviso W-05 |
| REQ-07 | 1. Ignora merges, commits masivos, lockfiles y archivos generados o vendorizados | `req_07_merge_commits_are_not_returned_but_the_merged_commits_are`, `req_07_commits_of_exactly_fifty_files_count_and_of_fifty_one_are_discarded`, `req_07_generated_vendored_and_lock_files_stay_out_of_the_history`, `req_07_generated_headers_are_detected_only_in_the_first_ten_lines`, `req_07_vendored_directories_are_excluded_at_any_depth_but_not_by_prefix`, `req_07_large_commits_are_discarded_and_the_limit_can_be_changed` | Cumple |
| REQ-07 | 2. Churn ponderado por `0,5^(edad / vida_media)`, respetando renombrados | `req_07_the_half_life_halves_the_weight_and_the_raw_churn_is_not_weighted`, `req_07_changes_before_a_rename_count_for_the_current_name`, `req_07_chained_renames_resolve_to_the_latest_name`, `req_07_the_history_of_a_renamed_file_is_added_to_its_current_name`, `req_07_old_changes_keep_a_tiny_but_ordered_weight_instead_of_zero` | Cumple |
| REQ-07 | 3. Percentil y `score = churn_p × complejidad_p` | `req_07_percentiles_use_the_mid_rank_of_ties`, `req_07_percentiles_are_inside_the_open_unit_interval_and_monotone`, `req_07_the_score_is_the_product_of_the_percentiles_and_the_reason_cites_them` | Cumple |
| REQ-07 | 4. Cuadrante con motivo en texto y umbral configurable (0,90 por defecto) | `req_07_each_file_lands_in_the_quadrant_its_two_percentiles_say`, `req_07_the_threshold_is_inclusive_and_configurable`, `req_07_a_hotspot_reaches_the_top_quadrant_with_its_reason`, `req_07_files_without_churn_are_never_hotspots_or_active`, `req_07_the_default_threshold_is_the_ninetieth_percentile`, `req_07_the_hotspot_threshold_is_ninety_percent_by_default_and_can_be_changed`, `req_07_the_threshold_must_be_strictly_between_zero_and_one` | Cumple |
| REQ-07 | 5. El score es monótono respecto al churn | `req_07_more_churn_never_lowers_the_score_of_a_file`, `req_07_adding_a_change_never_lowers_the_weighted_churn` | Cumple |
| REQ-08 | 1. Autores, proporción del principal y bus factor | `req_08_a_file_reports_authors_top_share_and_bus_factor_ignoring_bots`, `req_08_the_bus_factor_needs_at_least_eighty_percent_of_the_commits` | Cumple |
| REQ-08 | 2. Respeta `.mailmap`, unifica por email en minúsculas y excluye bots | `req_08_the_mailmap_of_the_repository_unifies_authors`, `req_08_both_adapters_apply_the_mailmap`, `req_08_emails_that_differ_only_in_case_are_the_same_person`, `req_08_bots_are_recognized_by_name_or_email` | Cumple |
| REQ-08 | 3. Muestra nombres y no emails; se puede anonimizar | `req_08_no_email_reaches_the_json_output`, `req_08_no_output_contains_an_email`, `req_08_anonymization_numbers_authors_by_commits_then_identity`, `req_08_names_are_shown_without_emails_and_can_be_anonymized` | Cumple |
| REQ-09 | 1. `grado = compartidos / media(commits_A, commits_B)` | `req_09_the_degree_is_shared_over_the_mean_of_the_two_commit_counts`, `req_09_the_synthetic_history_yields_exactly_the_expected_pairs` | Cumple |
| REQ-09 | 2. Mínimos de 5 commits compartidos y grado 0,30; ignora commits masivos | `req_09_a_pair_with_fewer_than_five_shared_commits_is_not_reported`, `req_09_the_minimum_degree_is_inclusive`, `req_09_pruning_does_not_change_the_result_compared_with_the_exhaustive_count` | Cumple |
| REQ-09 | 3. Destaca las parejas de carpetas distintas | `req_09_cross_directory_pairs_are_flagged`, `req_09_pairs_in_the_same_folder_are_not_listed_and_the_section_says_so` | Cumple |
| REQ-09 | 4. El acoplamiento es simétrico | `req_09_the_degree_is_symmetric`, `req_09_the_result_is_symmetric_and_independent_of_the_order_of_files_and_commits` | Cumple |
| REQ-11 (parcial) | 2. Percentil de complejidad dentro de cada grupo | `req_11_complexity_percentiles_are_computed_inside_each_group` | Cumple; solo existe el grupo `Approximate` hasta la fase 3 |
| REQ-11 (parcial) | 4. Markdown, JSON, YAML y TOML fuera del ranking | `req_11_only_markdown_json_yaml_and_toml_are_data`, `req_11_data_files_have_history_and_authors_but_no_hotspot` | Cumple |
| RNF-04 | El repositorio es entrada no confiable: fechas extremas, secuencias de escape, clones parciales, bytes arbitrarios | `rnf_04_any_commit_time_is_handled_without_overflow`, `rnf_04_extreme_commit_times_do_not_overflow_the_age`, `rnf_04_extreme_commit_times_do_not_overflow_the_window`, `rnf_04_control_and_direction_characters_from_the_repository_are_escaped`, `rnf_04_hostile_names_never_reach_the_terminal_raw`, `rnf_04_escape_sequences_in_author_and_file_names_never_reach_the_terminal`, `rnf_04_a_partial_clone_is_never_completed_from_the_remote`, `rnf_04_arbitrary_bytes_never_panic_and_respect_the_file_limit` | Cumple |
| REQ-06 | Nombres Unicode descompuestos y clones superficiales | `req_06_history_is_kept_for_files_whose_disk_name_is_decomposed_unicode`, `req_06_history_paths_match_files_whose_names_are_stored_decomposed`, `req_06_both_adapters_treat_the_boundary_of_a_shallow_clone_as_the_root` | Cumple |
| REQ-04 | Salida determinista y esquema con la historia | `req_04_the_report_with_history_is_identical_for_any_number_of_jobs`, `req_06_a_report_with_history_validates_against_the_schema`, `req_04_the_schema_rejects_malformed_history_blocks`, `req_04_the_history_does_not_depend_on_the_order_of_commits_or_files` | Cumple |

## Matriz de escenarios

| Escenario | Pruebas |
|---|---|
| F2-SC-01 Ventana en un repositorio vivo | `req_06_auto_in_a_live_repository_ends_at_the_last_commit_and_covers_12_months` |
| F2-SC-02 Repositorio dormido | `req_06_auto_in_a_dormant_repository_ends_at_the_last_commit_not_at_today`; repaso en `rustc-serialize` |
| F2-SC-03 Ampliación al mínimo | `req_06_auto_extends_to_the_minimum_when_the_last_year_has_too_few_commits` |
| F2-SC-04 Tope de commits | `req_06_auto_caps_the_commits_and_starts_at_the_oldest_kept`, `req_06_max_commits_keeps_the_most_recent_ones` |
| F2-SC-05 Repositorio recién creado | `req_06_a_single_commit_is_a_whole_history_window_of_zero_width`, `req_06_without_history_available_the_analysis_still_succeeds_and_says_why` |
| F2-SC-06 Ventana manual | `req_06_a_manual_window_overrides_the_automatic_one`, `req_06_a_user_range_is_inclusive_and_is_never_extended` |
| F2-SC-07 Sin historia disponible | `req_06_without_history_available_the_analysis_still_succeeds_and_says_why`, `req_06_a_missing_git_executable_is_reported` |
| F2-SC-08 Commits ignorados | `req_07_large_commits_are_discarded_and_the_limit_can_be_changed`, `req_07_merge_commits_are_not_returned_but_the_merged_commits_are` |
| F2-SC-09 Archivos excluidos | `req_07_generated_vendored_and_lock_files_stay_out_of_the_history`, `req_07_lockfiles_and_minified_files_are_excluded_by_name` |
| F2-SC-10 Churn y renombrados | `req_07_the_half_life_halves_the_weight_and_the_raw_churn_is_not_weighted`, `req_07_changes_before_a_rename_count_for_the_current_name` |
| F2-SC-11 Percentiles y cuadrantes | `req_07_each_file_lands_in_the_quadrant_its_two_percentiles_say`, `req_07_the_score_is_the_product_of_the_percentiles_and_the_reason_cites_them` |
| F2-SC-12 Complejidad aproximada y datos | `req_11_data_files_have_history_and_authors_but_no_hotspot`, `req_11_complexity_percentiles_are_computed_inside_each_group` |
| F2-SC-13 Autores | `req_08_a_file_reports_authors_top_share_and_bus_factor_ignoring_bots`, `req_08_names_are_shown_without_emails_and_can_be_anonymized` |
| F2-SC-14 Acoplamiento | `req_09_the_synthetic_history_yields_exactly_the_expected_pairs`, `req_09_the_result_is_symmetric_and_independent_of_the_order_of_files_and_commits` |
| F2-SC-15 Determinismo y esquema | `req_04_the_report_with_history_is_identical_for_any_number_of_jobs`, `req_04_the_schema_rejects_malformed_history_blocks` |
| F2-SC-16 Mismo resultado con los dos adaptadores | las pruebas `*_both_adapters_*` de `crates/history/tests/differential.rs` |
| F2-SC-17 Repositorio hostil | `rnf_04_a_hostile_repository_configuration_does_not_run_programs`, `rnf_04_gix_does_not_run_programs_from_a_hostile_repository_configuration`, `rnf_04_the_command_uses_fixed_arguments_a_clean_environment_and_no_shell`, `req_06_the_command_never_asks_for_commit_messages`, `rnf_04_author_names_and_messages_with_instructions_are_only_data` |
| F2-SC-18 Subcarpeta | `req_06_analyzing_a_subfolder_uses_only_its_history_with_relative_paths`, `req_06_an_analyzed_subfolder_only_sees_its_own_history_with_relative_paths` |
| F2-SC-19 Concordancia con un recuento independiente | `req_06_the_ten_most_changed_files_match_an_independent_git_log_count`; `just oracle-history` |
| F2-SC-20 Opciones y errores de uso | `req_06_invalid_history_options_are_usage_errors_that_name_the_option`, `req_06_since_cannot_be_later_than_until`, `req_06_dates_half_lives_and_counts_are_validated` |
| F2-SC-21 Terminal | `req_06_the_terminal_report_with_history_matches_the_reference_snapshot`, `req_06_the_terminal_report_shows_the_history_sections` |

## Avisos

- **W-01. CI en Windows sin comprobar.** *(Resuelto: desde que se publicó, la CI de GitHub ejecuta estas pruebas en Windows y pasan.)* `GIT_CONFIG_GLOBAL=NUL`, las rutas de `--relative` y `core.hooksPath=NUL` solo se validan al empujar. Las pruebas de configuración hostil y de nombres con tabulador o salto de línea son solo para Unix.
- **W-02. Complejidad aproximada.** Todos los archivos usan las líneas de código, incluidas las de sus pruebas en el mismo archivo (`#[cfg(test)]`). La fase 3 la sustituye por la estructural.
- **W-03. Umbral de hotspot.** El valor inicial de la spec (0,75) daba el 15–19 % de hotspots en `cargo`, `ripgrep` y `tokio`; se decidió **0,90** (4–7 %), con `--hotspot-threshold`. Es provisional: se recalibra al cerrar la fase 3 (ADR-0006).
- **W-04. Rendimiento y memoria.** Medido en una máquina con la caché caliente. **Resuelto en parte** en [`fase-2-mejoras`](../fase-2-mejoras/verify-report.md): la lectura acotada reduce el tiempo de 2,8 s a 1,4 s en `cargo` y de 1,4 s a 0,3 s en `tokio`. Internar las rutas se descarta: la memoria de `cargo` la domina el proceso `git`.
- **W-05. Empates en el tope.** Si el tope de commits corta un grupo con el mismo tiempo, los dos adaptadores pueden elegir un commit distinto del grupo; la prueba en vivo lo tolera y las sintéticas no lo producen.
- **W-06. Renombrados y oráculo.** `git log --name-only` no sigue renombrados y `--follow` cuenta commits masivos que `debtscope` descarta, así que en archivos renombrados el oráculo no es exacto. Los renombrados los cubren pruebas propias.
- **W-07. Heurísticas.** Un cambio en el mismo archivo a la vez por un renombrado y por el nombre antiguo se agrupa por commit; un archivo borrado y recreado en la misma ruta se atribuye a la nueva. Ver `design.md`, sección 6.
- **W-09. Sin límite de tiempo en `git`.** **Resuelto** en `fase-2-mejoras`: `--git-timeout` (120 s por defecto) y el motivo `timed_out`. Con `gix` el plazo se comprueba entre commits.
- **W-10. `mailmap.file` de la configuración del repositorio.** **Resuelto** en `fase-2-mejoras`: `git` recibe `-c mailmap.file= -c mailmap.blob=` y `gix` lee solo el `.mailmap` del árbol de trabajo. `.mailmap` como enlace simbólico lo rechazan los dos.
- **W-11. Clones parciales.** Con `--filter=blob:none` la historia queda «no disponible» (a propósito: no se descarga nada). Los clones superficiales (`--depth`) sí funcionan, con el commit del borde como raíz.
- **W-08. `--since` de `git`.** Git detiene el recorrido heurísticamente con relojes desordenados; `gix` filtra commit a commit. No se ha observado ninguna diferencia.

## Cumplimiento de la arquitectura

- `debtscope-core` sigue dependiendo solo de `serde` y `thiserror` (prueba `rnf_05_core_depends_only_on_allowed_crates`); el puerto `HistorySource` y una fuente en memoria viven en `core`.
- `HistorySource` tiene tres implementaciones: `GitCli`, `Gix` y `InMemoryHistory` (doble de pruebas y referencia del contrato).
- `build_history` es una función pura que no depende del orden de commits ni de archivos (propiedad y prueba).
- Los estados son tipos: `Complexity`, `Quadrant`, `WindowReason`, `UnavailableReason`, `History`. El informe no tiene ningún campo de email.
- El repositorio analizado se trata como entrada no confiable: `git` sin shell, argumentos fijos, `--no-ext-diff`, `core.fsmonitor=false`, entorno limpio y sin leer mensajes; `gix` abre en modo aislado.

## Mutación

| Alcance | Mutantes | Detectados | Por *timeout* | No compilables | Supervivientes |
|---|---|---|---|---|---|
| `core`: `window`, `churn`, `hotspot`, `authors`, `coupling`, `exclude`, `history`, `history_report` (primera pasada: 8 supervivientes) | 205 | 181 | 1 | 15 | 8 |
| `core`: `window` y `hotspot`, tras corregirlos | 69 | 55 | 6 | 8 | 0 |
| Revisión posterior: `history`, `churn`, `history_report`, `window` (primera pasada: 4 supervivientes, corregidos) | 110 | 93 | 0 | 13 | 4 → 0 |
| Revisión posterior: `terminal.rs` (1 superviviente, corregido) y `history_report.rs` otra vez | 49 + 19 | 49 + 16 | 0 | 0 + 3 | 0 |
| Revisión posterior: `history` completo con `gix` y `testing.rs` | 120 + 67 | 98 + 55 | 1 | 19 + 12 | 0 |
| `core`: `time` | 189 | 188 | 0 | 1 | 0 |
| `history` (sin `gix`) | 70 | 58 | 1 | 11 | 0 |
| `history`: `gix_backend` | 44 | 39 | 0 | 5 | 0 |
| `cli/main.rs` | 32 | 31 | 0 | 1 | 0 |
| `report/terminal.rs` | 45 | 45 | 0 | 0 | 0 |
| `scan/read.rs` | 5 | 4 | 0 | 1 | 0 |

Los supervivientes mostraron huecos reales: los nombres publicados de `WindowReason` y `Quadrant` solo se comprobaban desde otro crate, los límites exactos del tope, el efecto de una sola fecha en la ventana manual y el procesamiento de los mensajes de error de `git`. Una prueba de submódulos era vacía: `git add -A` borraba la entrada creada con `update-index`; la mutación lo delató y se corrigió con `TestRepo::commit_index`.

## Archivos

Desde el cierre de la fase 1 (`67d08f1`): un crate nuevo (`history`), siete módulos nuevos en `core`, dos ADR (0006 y 0007), el esquema JSON en la versión 2 y la opción `--git-backend`.
