# Calidad y trazabilidad

Cómo se comprueba que debtscope hace lo que dice. Resumen en el [README](../README.es.md#calidad).

## Comprobaciones

- Formato, `clippy` con avisos como errores y pruebas en Ubuntu, macOS y Windows.
- `cargo-deny`: licencias, avisos de seguridad y fuentes de dependencias.
- Cobertura del 98 % de las líneas, medida con `cargo-llvm-cov` y publicada como artefacto de la CI.
- Mutación (`cargo-mutants`): sin mutantes supervivientes en las pasadas de cada fase (ver sus informes de verificación); en `core`, además, de forma informativa en los pull requests.
- **Oráculo `tokei`:** un corpus de 26 archivos se compara archivo a archivo con la salida de `tokei` 15.0.0, y cada diferencia está documentada y verificada a mano ([`KNOWN_DIFFERENCES.md`](../crates/scan/tests/oracle/KNOWN_DIFFERENCES.md)).
- Reglas del repositorio comprobadas como pruebas: dependencias permitidas de `core`, toolchain y lockfile fijados, y trazabilidad requisito → prueba.
- **Oráculos de la historia:** los 10 archivos con más commits se comparan con `git log --name-only`, y los dos adaptadores (`git` y `gix`) con una prueba diferencial que cubre renombrados, merges, binarios, enlaces y submódulos, además de repositorios reales (`ripgrep`, `cargo`).
- **Oráculos de la complejidad:** los totales publicados por SonarSource, un recorrido recursivo independiente contra el que se comparan programas aleatorios de los 8 lenguajes, y una comparación informativa con `rust-code-analysis` (coinciden el 84–92 % de los archivos Rust de `ripgrep`, `tokio` y `cargo`). Las tablas de lenguaje se prueban quitando una fila cada vez: si ninguna prueba falla, la fila sobra.
- Informe de verificación de cada fase, por ejemplo el de la [fase 1](../openspec/changes/fase-1/verify-report.md), el de la [fase 2](../openspec/changes/fase-2/verify-report.md) y el de la [fase 3](../openspec/changes/fase-3/verify-report.md).

## Trazabilidad requisito → prueba

Cada requisito implementado de [`docs/spec.md`](spec.md) tiene pruebas cuyo nombre empieza por su identificador (`req_NN_…`); una prueba de integración comprueba que ninguno se quede sin ellas. Recuento a la entrega:

| Requisito | Pruebas | Una de ellas |
|---|---:|---|
| REQ-01 Recorrido del repositorio | 19 | `req_01_a_missing_root_is_a_fatal_error` |
| REQ-02 Conteo de líneas | 39 | `req_02_aggregates_totals_by_language_and_by_directory` |
| REQ-03 TODO, FIXME y HACK | 8 | `req_03_finds_markers_after_code_and_inside_block_comments` |
| REQ-04 Salidas | 27 | `req_04_an_empty_report_says_so_and_reports_zero_everything_else` |
| REQ-05 Paralelismo | 3 | `req_05_results_do_not_depend_on_the_number_of_threads_and_follow_path_order` |
| REQ-06 Historia Git y ventana dinámica | 117 | `req_06_a_commit_with_files_is_parsed_with_author_time_and_counts` |
| REQ-07 Churn y hotspots | 60 | `req_07_a_commit_after_the_window_end_is_not_given_extra_weight` |
| REQ-08 Autores y propiedad | 19 | `req_08_a_file_reports_authors_top_share_and_bus_factor_ignoring_bots` |
| REQ-09 Acoplamiento temporal | 15 | `req_09_a_pair_with_fewer_than_five_shared_commits_is_not_reported` |
| REQ-10 Complejidad cognitiva | 81 | `req_10_a_disabled_grammar_is_reported_as_such_for_its_files_only` |
| REQ-11 Estructural frente a aproximado | 33 | `req_11_a_parsed_structure_is_structural_and_drops_the_top_list` |
| REQ-12 Métricas extra por función | 13 | `req_12_a_flat_function_has_nesting_one_and_methods_are_measured_apart` |
| REQ-13 Dependencias | 237 | `req_13_a_bare_dependency_with_several_versions_in_the_lockfile_is_not_resolved` |
| REQ-15 Secretos | 88 | `req_15_a_block_kind_is_only_uppercase_letters_and_spaces` |
| REQ-16 Higiene del repositorio | 49 | `req_16_a_failed_listing_is_a_fail_not_a_not_applicable` |
| REQ-17 Informe HTML | 87 | `req_17_hostile_text_in_every_field_stays_inert` |
| REQ-18 Robustez | 51 | `req_18_a_cap_reached_before_the_deadline_is_not_a_timeout` |
| REQ-19 Privacidad y red | 6 | `req_19_text_aimed_at_an_agent_is_only_data_and_changes_no_behavior` |
| REQ-20 Distribución | 2 | `req_20_the_release_workflow_builds_three_targets_and_only_publish_can_write` |
| REQ-21 Workflows de usuario y *dogfooding* | 1 | `req_21_the_example_and_the_dogfooding_workflows_analyze_with_full_history` |

REQ-14 (`--online`) no está implementado: se recortó. Los requisitos no funcionales RNF-05 (dependencias permitidas de `core`) y RNF-07 (toolchain y lockfile fijados) también son pruebas. Las decisiones están en los [ADR](adr).
