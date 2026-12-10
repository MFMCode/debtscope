# Informe de verificación: mejoras de la lectura de historia (fase 2.1)

Cambio: lectura acotada, `mailmap` endurecido y límite de tiempo (avisos W-04, W-09 y W-10 de la fase 2). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [ADR-0008](../../../docs/adr/0008-lectura-acotada-y-plazo-de-la-historia.md).

## Resumen

| Comprobación | Resultado |
|---|---|
| `just check` (formato, `clippy -D warnings` y pruebas, con todas las *features*) | Correcto |
| Pruebas | **362 ejecutadas, 362 correctas**; repetidas 8 veces con `nextest` y 6 con 32 hilos de `cargo test`, sin ningún fallo |
| `just deny` | Correcto |
| Cobertura (todas las *features*) | **98,6 % de líneas**; `fetch.rs`, 100 %; `history/src/lib.rs`, 98,3 %; `gix_backend.rs`, 97,6 % |
| Mutación | Sin mutantes supervivientes en `core::fetch`, `core::history`, `core::history_report`, `history` (con `gix`), `cli/main.rs` y `report/terminal.rs` (ver el cuadro) |
| Equivalencia con la lectura anterior | Propiedad de 5000 casos; 34 de 36 combinaciones de opciones en 3 repositorios reales, idénticas byte a byte; las 2 restantes son una diferencia deliberada (ver `design.md`) |
| Windows | Código de producción y pruebas pasan `clippy -D warnings` con `--target x86_64-pc-windows-msvc` (salvo los crates con `criterion`); las pruebas con un `git` de mentira son solo para Unix |

## Matriz de escenarios

| Escenario | Pruebas |
|---|---|
| F2M-SC-01 Lectura acotada en un repositorio vivo | `req_06_a_live_repository_reads_one_support_commit_and_then_only_the_last_year` |
| F2M-SC-02 Ampliación al mínimo | `req_06_a_year_with_fewer_commits_than_the_minimum_reads_the_most_recent_ones_again`, `req_06_exactly_the_minimum_in_the_last_year_needs_no_second_read` |
| F2M-SC-03 Tope de commits | `req_06_the_cap_is_requested_plus_one_and_a_minimum_above_the_cap_is_limited_to_it` |
| F2M-SC-04 Repositorios límite | `req_06_limit_repositories_behave_as_with_the_full_read`, `req_06_errors_of_the_source_are_returned_unchanged` |
| F2M-SC-05 Ventana manual con un solo extremo | `req_06_a_manual_range_is_passed_through_and_a_missing_start_is_a_year_before_the_end`, `req_06_a_range_without_commits_is_reported_as_no_commits_in_every_case`, `req_06_an_until_date_with_no_commits_in_the_year_before_it_reports_no_commits` |
| F2M-SC-06 Equivalencia con la lectura completa | `req_06_the_bounded_read_selects_the_same_window_as_the_full_read`, `req_06_the_bounded_read_never_asks_for_more_than_the_full_read` |
| F2M-SC-07 `mailmap` de la configuración | `rnf_04_mailmap_settings_in_the_repository_configuration_are_not_applied` (con control), `rnf_04_both_adapters_ignore_the_mailmap_settings_of_the_repository_configuration` |
| F2M-SC-08 `.mailmap` del árbol de trabajo | `rnf_04_both_adapters_apply_a_regular_mailmap_but_not_a_symbolic_link`, `rnf_04_a_mailmap_that_is_a_symbolic_link_is_not_read`, `req_08_the_mailmap_reader_accepts_regular_files_and_rejects_the_rest` |
| F2M-SC-09 Límite de tiempo en `git` | `req_18_a_git_that_never_finishes_times_out_and_the_process_is_killed`, `req_18_a_git_that_does_not_finish_leaves_the_history_timed_out_and_the_rest_of_the_report_complete` |
| F2M-SC-10 Una salida parcial no se aprovecha | `req_18_commits_read_before_the_deadline_are_discarded` y su control `req_18_the_fake_git_would_otherwise_deliver_its_commits` |
| F2M-SC-11 Plazo desactivado y holgado | `req_18_without_a_limit_and_with_a_generous_one_the_report_is_the_same`, `req_18_a_real_git_finishes_within_a_generous_deadline_with_the_same_result` |
| F2M-SC-12 Límite de tiempo en `gix` | `req_18_gix_times_out_without_returning_commits_and_a_generous_deadline_changes_nothing`, `req_18_a_cap_reached_before_the_deadline_is_not_a_timeout` |
| F2M-SC-13 Esquema y salidas | `req_06_every_unavailable_reason_serializes_with_a_name_the_schema_accepts`, `req_06_every_history_error_maps_to_its_reason`, `req_18_a_timed_out_history_is_reported_with_a_hint_and_the_line_counts_stay_complete` |
| F2M-SC-14 Opción de la CLI | `req_18_an_invalid_git_timeout_is_a_usage_error_that_names_the_option`, `req_18_the_git_timeout_is_a_whole_number_of_seconds_and_zero_means_no_limit` |

## Medición

Apple M1 Pro, 5 ejecuciones, caché caliente; informe idéntico byte a byte antes y después en los tres.

| Repositorio | Antes | Después |
|---|---|---|
| `ripgrep` (174 commits en la ventana) | 0,57 s · 89 MB | **0,11 s · 25 MB** |
| `tokio` (559) | 1,38 s · 148 MB | **0,27 s · 40 MB** |
| `cargo` (1988) | 2,80 s · 185 MB | **1,39 s · 155 MB** |

## Avisos

- **W-01. Cambio observable.** Con `--until` sin `--since` y sin commits en los 12 meses anteriores, la historia pasa de «disponible con 0 commits» a `no_commits`. Es la única diferencia con la lectura anterior.
- **W-02. `gix` no se interrumpe.** El plazo se comprueba entre commits; un solo commit enorme puede superarlo.
- **W-03. No determinismo del plazo.** Un plazo vencido deja la historia como `timed_out`; en una máquina más lenta, el mismo repositorio puede dar un informe distinto. Es deliberado (ADR-0008).
- **W-04. `.mailmap` grande con `gix`.** Se ignora a partir de 4 MiB; `git` lo aplicaría.
- **W-05. Procesos auxiliares.** Al vencer el plazo se mata a `git`, no a sus posibles procesos hijos. Con la configuración que se le impone (sin `diff.external`, `fsmonitor` ni `textconv`) `git log` no lanza ninguno; el estrés (12 plazos vencidos sobre `cargo`, con cada adaptador) no dejó procesos huérfanos.
- **W-06. Memoria de `cargo`.** Apenas baja (185 → 155 MB) porque la domina el proceso `git` (las rutas de `debtscope` ocupan unos pocos MB). Se descartó internar rutas.

## Defectos hallados al hacerlo

1. **Un caso límite distinto de la lectura anterior**, descubierto por la propiedad de equivalencia (W-01).
2. **Error de `git` enmascarado.** Con una salida ilegible se mataba el proceso y el error final salía de su `stderr` («unknown error») en lugar del del analizador. Ya existía antes de este cambio. Se comprobó que la prueba nueva falla con el orden anterior.
3. **Prueba intermitente.** `req_18_a_git_that_never_finishes_...` fallaba con 24 y 32 hilos: el `sh` de mentira tardaba más de 500 ms en arrancar y el plazo vencía antes de que escribiera su PID. Era un defecto de la prueba. La comprobación de la muerte del proceso ya no depende del PID (la garantiza la cota de tiempo) y el plazo es de 1 s.
4. **Aviso solo de Windows** (`run_with_env` sin usar al compilar las pruebas), previo a este cambio.

## Mutación

| Alcance | Mutantes | Detectados | No compilables | Supervivientes |
|---|---|---|---|---|
| `core`: `fetch`, `history`, `history_report` | 34 | 29 | 5 | 0 |
| `history` completo con `gix` | 139 | 114 (+1 *timeout*) | 22 | 2 → 0 (constante `4 * 1024 * 1024`, escrita como literal) |
| `history/src/lib.rs` y `gix_backend.rs`, repetido tras corregir las pruebas del plazo | 71 | 59 | 12 | 0 |
| `cli/main.rs` | 48 | 47 | 1 | 0 |
| `report/terminal.rs` | 49 | 49 | 0 | 0 |
