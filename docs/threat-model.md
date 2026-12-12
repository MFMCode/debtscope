# Modelo de amenazas de `debtscope`

`debtscope analyze` se ejecuta sobre un repositorio que casi nunca es de quien lo ejecuta, a menudo dentro de un agente de IA y a veces en un servidor de integración continua. Este documento recoge qué se supone del repositorio, qué se protege y qué prueba cubre cada riesgo. Los nombres de prueba son reales: `python3 scripts/check-verify-report.py docs/threat-model.md` comprueba que existen.

## Supuestos

- **El repositorio analizado no es de confianza.** Puede contener archivos enormes, manifiestos mal formados o diseñados para agotar la pila o la memoria, nombres de archivo con caracteres de control, y texto dirigido a un agente de IA.
- **El usuario sí es de confianza**, y también su máquina, su `git` y el árbol de dependencias de `debtscope`.
- **No hay red.** Sin `--online` (no implementado: se recortó) no se hace ninguna petición.
- **El informe puede acabar en un registro, un comentario de pull request o el contexto de un agente**, es decir, fuera de la máquina.

## Qué se protege

1. **Los secretos del repositorio:** que ningún valor completo llegue a una salida.
2. **La máquina del usuario:** que analizar un repositorio no ejecute nada de él ni lo deje sin recursos.
3. **La integridad del análisis:** que el texto del repositorio sea siempre un dato, nunca una instrucción.

## Riesgos y pruebas

| # | Riesgo | Cómo se evita | Pruebas |
|---|---|---|---|
| A1 | **El informe filtra un secreto** (en un hallazgo, una ruta, el nombre de una dependencia, un comentario capturado como marcador o un mensaje de error) | `Masked` no se puede construir desde un valor; además `redact` sustituye cualquier clave de formato fijo en la terminal, el JSON y el *stderr*, aunque vaya pegada a otros caracteres | `req_15_no_output_contains_a_key_or_a_fragment_of_eight_characters_of_it`, `req_15_a_key_in_the_path_of_a_fatal_error_is_masked_on_stderr`, `req_15_redaction_hides_a_key_even_glued_to_other_characters`, `req_15_the_masks_have_the_exact_formats_of_the_spec` |
| A2 | **Una prueba o un archivo del repositorio contiene una clave sintética con forma real** y bloquea el empuje | Las claves se fabrican por partes; una prueba escanea todo el repositorio con el propio motor | `req_15_no_file_of_the_repository_contains_a_literal_shaped_like_a_secret` |
| A3 | **Un error de lectura cita el archivo** (los mensajes de `toml` y de `saphyr` incluyen líneas del texto) | Los errores llevan ruta, categoría y a lo sumo línea y columna | `req_13_damaged_corpus_files_never_panic_and_their_errors_quote_nothing`, `req_13_an_error_reports_only_the_category_and_the_position` |
| A4 | **Una URL con credenciales** de un manifiesto llega al informe | Ninguna URL se copia a ningún campo; solo `rev:`, `tag:`, `branch:` o `ref:` | `req_13_no_corpus_result_contains_a_credential_from_a_url`, `req_13_the_url_of_a_git_dependency_never_reaches_the_result`, `req_13_credentials_in_a_url_never_reach_the_result`, `req_13_a_url_of_any_scheme_never_reaches_a_node_requirement` |
| B1 | **Se ejecuta código del repositorio** (`postinstall`, `setup.py`, `build.rs`, `build.gradle`) | Solo se lee texto; las crates de lectura no pueden abrir archivos ni lanzar procesos; el único proceso es `git`, y de solo lectura | `req_13_nothing_in_a_repository_is_ever_executed`, `req_13_the_reader_crates_never_open_files_spawn_processes_or_use_the_network` |
| B2 | **Una configuración hostil del repositorio de Git ejecuta un programa** (`core.fsmonitor`, `diff.external`) | Comando de `git` con configuración aislada, sin shell y con las variables que redirigen eliminadas, el mismo para el historial y para los archivos versionados | `rnf_04_a_hostile_repository_configuration_does_not_run_programs`, `req_16_a_hostile_configuration_does_not_run_programs_when_listing_tracked_files`, `req_16_the_tracked_files_command_is_hardened_like_the_log_command` |
| B3 | **Un manifiesto agota la pila o el tiempo** (JSON o TOML con 100 000 niveles, un YAML con alias anidados, líneas de 1 MiB, miles de miembros) | Tope de 16 MiB, defensa contra alias en `saphyr`, recorridos lineales y no recursivos, pila de 4 MiB en los hilos | `req_13_extreme_json_nesting_is_malformed_for_every_json_reader`, `req_13_extreme_toml_nesting_is_malformed_for_every_toml_reader`, `req_13_a_yaml_with_nested_aliases_is_malformed_and_fast`, `req_13_a_file_over_the_size_limit_is_too_large_without_being_parsed`, `req_13_gradle_and_swift_text_of_one_enormous_line_or_endless_nesting_is_read_fast`, `req_13_assembling_a_workspace_with_tens_of_thousands_of_members_is_fast` |
| B4 | **El escáner de secretos se bloquea** con una línea enorme, el peor caso de las reglas o un binario | Motor `regex` de tiempo lineal, un binario se descarta con sus primeros 8 KiB, la entropía no mira líneas de más de 16 KiB | `req_15_a_one_mebibyte_line_and_the_worst_cases_finish_fast`, `req_15_huge_lines_the_worst_case_and_binaries_finish_fast_and_the_binary_has_no_findings`, `req_15_many_findings_and_many_empty_lines_or_one_line_with_many_keys_stay_linear` |
| B5 | **Un archivo ilegible o malformado detiene el análisis** | Cada archivo es un resultado propio: un manifiesto roto es un error y el resto sigue | `req_13_a_broken_binary_or_non_utf8_manifest_is_an_error_and_the_rest_continue`, `req_13_hostile_manifests_do_not_take_the_scan_down` |
| C1 | **El texto del repositorio se trata como una instrucción** (en un nombre de archivo, un mensaje de commit o un manifiesto roto, dirigido a un agente) | Todo texto del repositorio es un dato; el *stderr* no lleva contenido de archivos ni de commits y el comportamiento no cambia | `req_19_the_stderr_has_no_content_of_files_manifests_or_commits`, `req_19_text_aimed_at_an_agent_is_only_data_and_changes_no_behavior` |
| C2 | **El texto de una ruta o un nombre engaña a quien lee la terminal** (secuencias de escape, caracteres de control, de inversión de texto) | Todo texto del repositorio pasa por `printable()` antes de escribirse en la terminal | `req_13_the_terminal_report_with_dependencies_matches_the_reference_snapshot`, `req_15_the_terminal_report_with_secrets_matches_the_reference_snapshot`, `req_16_the_terminal_report_with_hygiene_matches_the_reference_snapshot` |
| D1 | **Una dependencia de `debtscope` trae un cliente de red** y la herramienta empieza a enviar datos | El árbol de dependencias del binario por defecto se comprueba en cada ejecución | `req_19_the_default_binary_has_no_network_client`, `req_19_the_default_binary_runs_with_every_network_hint_pointing_nowhere` |
| D2 | **Una dependencia de `debtscope` está comprometida o tiene una licencia incompatible** | `cargo-deny` (avisos, licencias y fuentes), versiones exactas y `Cargo.lock` versionado | Comprobación `just deny` en la CI |
| D3 | **Se descarga o se ejecuta un binario** desde `debtscope` | No se descarga nada; `git` es el único programa que se lanza, el del `PATH` del usuario | `req_13_the_reader_crates_never_open_files_spawn_processes_or_use_the_network` (y su control `req_13_the_detector_of_forbidden_uses_finds_them`) |
| E1 | **Un resultado distinto según el número de hilos** (carreras) que oculte un hallazgo o permita ajustar la salida | Resultados indexados y ordenados; todo bloque es idéntico con `--jobs` 1, 3 y 8 | `req_16_dependencies_secrets_and_hygiene_are_identical_with_any_number_of_jobs`, `req_15_the_secrets_do_not_depend_on_the_number_of_jobs`, `req_13_the_dependencies_do_not_depend_on_the_number_of_jobs` |

## Riesgos aceptados

- **El valor de una regla de entropía en un comentario capturado como marcador** sale en `markers.text` (W-13): no tiene formato fijo que `redact` reconozca.
- **Un secreto ya borrado pero presente en la historia de Git** no se detecta (L-04): solo se mira el árbol de trabajo.
- **El ignore global del usuario** (`core.excludesFile`) afecta al recorrido y por tanto a la higiene (W-15).
- **Un adversario con acceso al repositorio puede hacer que no se vea un secreto** (por ejemplo, con `debtscope:ignore` o con `.debtscope-ignore`): las supresiones las pone quien controla el repositorio, y por eso se cuentan en `suppressed`.
- **`git` del `PATH`**: se confía en el ejecutable del usuario. Si falla, la primera línea de su error (hasta 200 caracteres, que puede citar una rama o una ruta del repositorio) sale en el aviso de historia, aunque pasada por `redact`: el *stderr* no lleva contenido de archivos ni de commits, pero sí lo que `git` cuente de sí mismo.
- **Archivos ignorados** (`.gitignore`, `.ignore` o el ignore global del usuario) no se leen para secretos: no están en el repositorio, pero un `.env` ignorado por error local queda sin mirar.
- **Un nombre de archivo que no es UTF-8** se informa como ilegible (`skipped`) y no se lee, para que no pase sin dejar rastro.
