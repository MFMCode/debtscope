# Informe de verificación: fase 4

Fase: dependencias, secretos e higiene (REQ-13, 15, 16 y 19). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [`tasks.md`](tasks.md).

> **Estado de este informe.** Completo: cubre los hitos **4.1** (dependencias), **4.2** (secretos) y **4.3** (higiene y privacidad). El hito **4.4 (`--online`, REQ-14) se recortó** por decisión del usuario y queda como trabajo futuro: REQ-14 no está implementado y no figura en `docs/implemented-requirements.txt`.

## Resumen de la fase

| Requisito | Resultado | Dónde |
|---|---|---|
| REQ-13 Dependencias | Cumple | Hito 4.1 |
| REQ-14 `--online` | **No implementado** (recortado; el binario por defecto no contiene cliente HTTP) | ADR-0010 |
| REQ-15 Secretos | Cumple | Hito 4.2 |
| REQ-16 Higiene | Cumple | Hito 4.3 |
| REQ-19 Privacidad | Cumple (sin red por defecto; sin contenido en el *stderr*) | Hito 4.3 |

| Comprobación final | Resultado |
|---|---|
| Pruebas | **930 correctas** (`cargo test --workspace --all-features`), 3 de documentación y los comparativos en vivo ignorados |
| `clippy -D warnings`, `just deny`, `just grammars` (8 entradas) | Correcto |
| Nombres de prueba citados en este informe y en `docs/threat-model.md` | Todos existen (`just verify-names`) |
| Mutación final | `core::deps`, `core::secrets`, `core::hygiene`, `core::exclude` (134 mutantes): **0 supervivientes**. `secrets` (175): 1 equivalente (`<` frente a `<=` en `is_placeholder`; otros 3 que salieron en una ejecución con la máquina cargada no se reproducen). `deps`: 665 de 695 mutantes en modo rápido, 16 supervivientes de los cuales 4 (límite de carpeta de npm) se corrigieron con una prueba; los demás son del lector de Swift (W-12). `scan`: sin supervivientes en las pasadas de los hitos 4.2 y 4.3 |
| Revisiones | Una por hito y una final independiente: **26 defectos reales** corregidos con su prueba (8 + 7 + 5 + 6) |
| Límites y avisos | L-01 a L-06 (spec) y W-12 a W-18 (más abajo) |

## Resumen del hito 4.1

| Comprobación | Resultado |
|---|---|
| Pruebas (`cargo test --workspace`, todas las *features*) | **786 correctas**, 4 comparaciones en vivo ignoradas (`just oracle`, `just oracle-history`, `just differential`, `just oracle-deps`) |
| `just deny` | Correcto (`toml`, `saphyr`, `serde_json` y `regex` con licencias admitidas) |
| Mutación `debtscope-deps` | 671 mutantes. Tras las correcciones quedan **17 supervivientes aceptados (W-12)**, todos en `gradle.rs` y `swift.rs`; el resto, sin supervivientes. Cada superviviente inicial (64 en esos dos archivos) recibió pruebas hasta dejar solo los que se explican abajo |
| Mutación `core::deps` | 32 mutantes: 29 detectados, 3 no compilables, **0 supervivientes** |
| Oráculos (F4-SC-14) | Coincidencia total en 6 casos (ver abajo) |
| Rendimiento frente a la fase 3 | Sin coste apreciable en repositorios reales (ver abajo) |
| CI en tres sistemas | Al cerrar la fase estaba pendiente de la última ejecución. Windows falló una vez por un test (ruta con `\` dentro de un `package.json`), corregido en `2d2b927`, y otra por nombres de archivo que Windows no admite (`a0a7d40`). **Actualización (2026-12-12):** la ejecución 33 (`a0a7d40`) falló en los tres sistemas porque ese commit incluyó por error la caché `.gradle/` que el editor había creado junto al corpus de dependencias (16 archivos sin datos personales; se retiró en `909ffa5`); desde la ejecución 34 la CI pasa en Ubuntu, macOS y Windows |

## Matriz de cumplimiento de REQ-13

| Criterio | Pruebas principales | Resultado |
|---|---|---|
| 1. Rust, Node y Python (manifiestos y lockfiles) | `req_13_a_cargo_manifest_is_resolved_with_the_lockfile_next_to_it`, `req_13_a_version_3_lockfile_lists_its_packages_once_per_name_and_version` (y las versiones 1 y 2), `req_13_a_version_9_lockfile_lists_its_packages_once_per_name_and_version` (y la 6), `req_13_each_line_of_the_spec_example_is_read`, `req_13_the_corpus_manifests_give_the_expected_dependencies`, oráculos | Cumple |
| 2. Gradle y Swift por mejor esfuerzo, resultado parcial | `req_13_a_gradle_build_uses_the_nearest_catalog_and_its_aliases_with_any_separator`, `req_13_a_swift_package_is_resolved_with_the_package_resolved_next_to_it`, `req_13_gradle_and_swift_manifests_are_read_as_partial_with_their_catalog_and_lockfile`, `req_13_package_resolved_formats_1_2_and_3_give_versions_by_identity` | Cumple |
| 3. Versiones sin fijar y duplicados | `req_13_the_summary_counts_each_pin_the_locked_and_the_worst_case`, `req_13_only_a_range_or_any_without_a_resolved_version_is_unpinned_without_lock`, `req_13_two_distinct_versions_are_a_duplicate_and_a_repeated_one_is_not`, tablas de `pin` (`req_13_*_requirements_*` de `pin.rs`) | Cumple |
| 4. No ejecutar nada del repositorio | `req_13_nothing_in_a_repository_is_ever_executed`, `req_13_the_reader_crates_never_open_files_spawn_processes_or_use_the_network` y su control | Cumple |
| 5. Manifiesto malformado: registrar y continuar | `req_13_a_broken_binary_or_non_utf8_manifest_is_an_error_and_the_rest_continue`, `req_13_hostile_manifests_do_not_take_the_scan_down`, `req_13_damaged_corpus_files_never_panic_and_their_errors_quote_nothing`, pruebas hostiles de `crates/deps/tests/hostile.rs` | Cumple |

Informe (F4-SC-29 y F4-SC-30, parte de dependencias): `req_13_the_dependencies_block_validates_and_the_schema_rejects_its_deformations`, `req_13_the_terminal_report_with_dependencies_matches_the_reference_snapshot` y la prueba e2e `req_13_the_report_lists_the_dependencies_of_the_manifests_in_json_and_terminal`.

## Oráculos (F4-SC-14)

`Cargo.lock` frente a `cargo metadata --locked --all-features` y `package-lock.json` frente a `npm ls --all --package-lock-only --json`, sobre el conjunto `(nombre, versión)`: **coincidencia total** en este repositorio (280 paquetes), `ripgrep` (64), `cargo` (520), un proyecto de React Native real (573) y dos proyectos guardados en `crates/deps/tests/oracle/` (Rust 35, Node 208) que se comparan en cada ejecución. `tokio` no versiona `Cargo.lock`. Diferencias del oráculo, no de `debtscope`: sin `--all-features`, `cargo metadata` omite los paquetes de las *features* no predeterminadas (87 en este repositorio), y devuelve los paquetes locales, que el lockfile también lista.

## Rendimiento y memoria (D-09)

Mediana de 3 ejecuciones, `--jobs 8`, compilación `--release`, fase 3 (`133de05`) frente a fase 4:

| Repositorio | Fase 3 | Fase 4 |
|---|---|---|
| `ripgrep` | 0,19 s · 22,8 MB | 0,18 s · 22,3 MB |
| `cargo` | 0,84 s · 27,0 MB | 0,77 s · 32,1 MB |
| `package-lock.json` sintético de 14,56 MiB (~90 000 paquetes, `--jobs 1`) | 0,03 s · 5,4 MB | 0,13 s · 134,6 MB |

Leer los manifiestos no cambia el tiempo en repositorios reales y suma unos 5 MB en `cargo` (520 paquetes en `Cargo.lock`). El pico de memoria con un lockfile cerca del límite de 16 MiB es de unos **135 MB** por lockfile y por hilo: es el coste que acepta la decisión D-09 (con `--jobs 8` y varios lockfiles grandes a la vez se multiplica).

## Hallazgos del hito

- **Windows (corregido).** `req_13_nothing_in_a_repository_is_ever_executed` escribía la ruta del archivo centinela, con `\` en Windows, dentro de un `package.json`: un escape de JSON inválido que dejaba el manifiesto sin leer. Ahora usa `/` y el test comprueba que no haya errores de lectura.
- **Coste cuadrático (corregido).** La resolución de `libs.x.y` de Gradle recorría el catálogo entero por referencia; ahora usa un mapa por catálogo (prueba con 50 000 referencias).
- **Mutación.** Supervivientes iniciales: límite de 256 bytes de una coordenada, carpeta a la que sirve un catálogo, comillas escapadas y cadenas sin cerrar en `skip_string`, constante de 16 MiB y su frontera. Todos con prueba propia.

## Revisión del hito (T-15)

Un agente de revisión (solo lectura) y la mutación encontraron, y se corrigieron con su prueba:

| Hallazgo | Corrección |
|---|---|
| `node_spec` solo ocultaba URL `http(s)://` y de Git: una `ftp://usuario:clave@…` o `HTTPS://…` llegaba entera a `requirement` | Toda cadena con `://` se trata como URL: sin requisito, `Exact` |
| `python_specifier`: `pkg==1.0 https://u:p@h/x` copiaba el texto como versión resuelta y la marcaba `Exact` | `==` exige una versión simple (dígitos, letras y `. + - _ !`); si no, `Range` y sin texto |
| Poetry: `1.2.x` y `1.x` salían `Exact` (son comodines) | Un segmento `x` es comodín: `Range` |
| Gradle: `prefer` solo es una preferencia blanda y se leía como versión fijada | `prefer` no se lee; sin `strictly` ni `require` la versión queda desconocida |
| `libs.acme:foo` (grupo Maven que empieza por `libs.`) se buscaba en el catálogo y se descartaba | Una referencia al catálogo no contiene `:` |
| Swift: `MAX_CALL` no acotaba el trabajo con `.package(//…` repetido (n²; 116 s sin el arreglo, con un texto de 16 MiB) | El recorrido del comentario se acota a `limit` |
| npm: carpeta de proyecto de miles de segmentos en un lockfile daba coste cuadrático al resolver | Carpetas de más de 4096 bytes no se resuelven |
| Comentarios falsos: `Dependency.requirement` («tal cual»), `MAX_MANIFEST_BYTES` («antes de leer») y `process_file` («no se abren») | Reescritos según el código |

Sin hallazgos en carreras, orden y `--jobs`, ni en pánicos por *slicing* o desbordes.

## Avisos

- **W-12. Supervivientes de mutación aceptados en los lectores de Gradle y Swift (11 en la pasada final).** Los dos son de mejor esfuerzo (REQ-13.2) y se recorren con un cursor sobre texto, no con un analizador. Los supervivientes son: (a) mutaciones de la aritmética del cursor en rutas de recuperación (`+`/`-`/`*` sobre dónde se reanuda tras un comentario sin cerrar o una llamada truncada: `parse_build` 328 y 333, `call` 217, 223, 227, 252, `parse_package` 300, 305, 311), cuyo único efecto es dónde se reanuda un texto ya degenerado y que no cambian ninguna dependencia leída; (b) equivalentes: `tokens.len()` con `<=` (un trozo vacío no casa con ningún brazo), el brazo `upToNextMajor` de `interpret` (sin él cae en el caso general y da lo mismo) y los guardas «con `true`» cuyo cuerpo vuelve a comprobar la condición (`argument` 284, `call` 229, `parse_package` 308); (c) el brazo `b'"'` de `parse_package`, que protege de un `.package(` dentro de una cadena: sin él, la lectura de esa cadena como código no produce una dependencia porque faltan las comillas de la URL. Sin ninguno de ellos se produce un pánico, un bucle ni una fuga: las pruebas hostiles, las de propiedades y el corpus siguen pasando.

# Hito 4.2: secretos (REQ-15)

## Resumen

| Comprobación | Resultado |
|---|---|
| `just grammars` (8 entradas) | Correcto |
| Pruebas (`cargo test --workspace --all-features`) | **876 correctas** y 3 pruebas de documentación `compile_fail` (el valor completo no se puede convertir en un `Masked`) |
| Mutación | `debtscope-secrets` 160 mutantes, `core::secrets` y `core::exclude` 32, `scan` (`read.rs`, `walk.rs`, `lib.rs`) 78. Tras las correcciones y repetir lo cambiado (153 mutantes de `secrets` y `find_secrets`): **0 supervivientes**, salvo un equivalente (`open < close` frente a `<=` en `is_placeholder`: no pueden ser iguales) |
| Calibración de las reglas de alta confianza (F4-SC-24) | **0 hallazgos** en `ripgrep`, `cargo`, `tokio` y este repositorio (1 428 archivos) |
| Calibración de la entropía | 4 hallazgos en `cargo`, 3 falsos positivos corregidos (ver abajo); queda 1, un token de ejemplo de la documentación |
| Coste de leer todos los archivos | `cargo` 1,58 → 1,51 s con 1 hilo y 0,51 → 0,54 s con 8; `ripgrep` 0,22 → 0,23 y 0,12 → 0,10 s; memoria +1 a +3 MB (14,0–25,5 → 15,5–28,8 MB) |

## Matriz de cumplimiento de REQ-15

| Criterio | Pruebas principales | Resultado |
|---|---|---|
| 1. Patrones de alta confianza (prefijos conocidos y claves privadas) y entropía, con confianza | `req_15_every_prefix_of_every_rule_is_found_with_its_prefix_and_length_masked`, `req_15_one_character_less_is_not_a_finding`, `req_15_one_more_character_glued_to_letters_or_digits_is_not_a_finding`, `req_15_the_lowercase_or_uppercase_flipped_prefix_is_not_a_finding`, `req_15_a_key_inside_a_longer_word_is_not_a_finding`, `req_15_a_private_key_block_is_one_finding_on_its_header_line`, `req_15_quoting_the_header_in_a_sentence_is_not_a_finding`, `req_15_a_random_value_gives_a_medium_or_a_low_finding_masked_with_only_its_length` | Cumple |
| 2. Se ignoran `.env.example`, pruebas, lockfiles, binarios y rellenos | `req_15_the_default_exclusions_hide_templates_tests_lockfiles_binaries_vendored_and_generated`, `req_15_test_files_are_recognized_by_folder_and_by_name`, `req_15_templates_are_recognized_by_the_name_of_the_file`, `req_15_placeholders_are_not_findings`, `req_15_include_tests_adds_the_findings_of_test_files` | Cumple |
| 3. Supresión con `.debtscope-ignore` o `debtscope:ignore` | `req_15_suppressions_hide_findings_and_are_counted`, `req_15_the_marker_on_the_same_or_the_previous_line_suppresses_and_counts`, `req_15_a_debtscope_ignore_pattern_never_hides_a_file_it_does_not_match` | Cumple |
| 4. Ninguna salida contiene un secreto completo | `req_15_no_output_contains_a_key_or_a_fragment_of_eight_characters_of_it` (terminal, JSON y *stderr*, con claves en una ruta, un nombre de dependencia, un comentario y un mensaje de error), `req_15_a_key_in_the_path_of_a_fatal_error_is_masked_on_stderr`, `req_15_the_masks_have_the_exact_formats_of_the_spec`, las tres pruebas `compile_fail` de `Masked`, `req_15_no_file_of_the_repository_contains_a_literal_shaped_like_a_secret`, `redact` (`crates/secrets/tests/redact.rs`) | Cumple |
| 5. No se bloquea con líneas enormes ni binarios | `req_15_a_one_mebibyte_line_and_the_worst_cases_finish_fast`, `req_15_huge_lines_the_worst_case_and_binaries_finish_fast_and_the_binary_has_no_findings`, `req_15_an_enormous_line_is_not_evaluated_by_entropy`, propiedades de `robustness.rs` | Cumple |

Informe (F4-SC-29 y F4-SC-30, parte de secretos): `req_15_the_secrets_block_validates_and_the_schema_rejects_its_deformations` y `req_15_the_terminal_report_with_secrets_matches_the_reference_snapshot`.

## Decisiones y hallazgos del hito

- **`redact` como última barrera.** F4-SC-17 exige que una clave que aparezca en una ruta, un nombre de dependencia, un comentario (`markers.text` copia la línea) o un mensaje de error no salga entera. `Masked` solo protege los hallazgos; el resto del informe copia texto del repositorio. La CLI pasa la terminal, el JSON y el *stderr* por `secrets::redact`, que sustituye cualquier clave de formato fijo por su valor enmascarado.
- **`.debtscope-ignore` cuenta como supresión.** Un archivo cubierto por él se lee y sus hallazgos se cuentan en `suppressed` (F4-SC-21: `suppressed` = 3).
- **Ocultos.** Se recorren siempre y los que no se piden con `--hidden` van a `FileList.extra`, que solo se lee para los secretos; las carpetas de caché de herramientas (`.venv`, `.gradle`, `.idea`, `.cache`…) no se recorren sin `--hidden`. Los totales de líneas no cambian.
- **Entropía, calibración.** Tres falsos positivos de `cargo` (`credential-provider = "cargo:token"` dos veces y `cache_key = "CARGO_CACHE_RUSTC_INFO"`) se corrigieron con dos segmentos de nombre que no son un secreto (`provider`, `cache`) y con la regla de que un valor que es un identificador (palabras sin dígitos separadas por `_ : . -`) no es un secreto.
- **Un binario se descarta con sus primeros 8 KiB**, sin leer el resto, en los archivos que solo se leen por los secretos.

## Revisión del hito (T-23)

Un agente de revisión (solo lectura) y la mutación encontraron, y se corrigieron con su prueba:

| Hallazgo | Corrección |
|---|---|
| `redact` reutilizaba el límite de palabra de la detección: una clave pegada a letras o más larga de lo esperado salía entera | `redact` oculta sin límite de palabra y hasta el final de la racha de caracteres de la clave; si no pudiera enmascarar con prefijo usa solo la longitud |
| Clave privada en un JSON de una línea (cuenta de servicio), con cuerpo entrecomillado o con prefijo de comentario: no se detectaba | El cuerpo cuenta las rachas de base64 de 20 o más caracteres, también las del resto de la línea de la cabecera |
| Una cabecera citada sin `END` se tragaba la clave real posterior (hallazgo en la línea equivocada y clave real descartada) | Un cuerpo termina en la siguiente cabecera, y cada línea se mira una sola vez |
| Costes cuadráticos: líneas con hallazgo (entropía), supresión por línea y pertenencia a un bloque | Un conjunto de líneas con hallazgo, uno de líneas con `debtscope:ignore` calculado una vez y búsqueda binaria sobre los bloques (25 000 claves más 500 000 líneas vacías, una línea con 40 000 claves y 30 000 cabeceras terminan en menos de 10 s) |
| Faltaban `Pipfile.lock`, `pdm.lock`, `Package.resolved` y `gradle.lockfile` entre los lockfiles | Añadidos |
| Carpetas de caché de herramientas sin recorrer: desviación de la spec | La spec lo dice (2.3) |
| Comentarios falsos (`walk.rs`, `scan/lib.rs`) y la promesa de un «plazo por archivo» | Reescritos; el coste es lineal en el tamaño del archivo |

Sin hallazgos en pánicos por *slicing*, en carreras ni en dependencia de `--jobs`.

## Avisos

- **W-13. La entropía no se enmascara en el texto copiado.** `redact` solo conoce las reglas de formato fijo: un secreto «por entropía» que aparezca en un comentario captado como marcador (`// TODO: api_key = "…"`) saldría en `markers.text`. Es un límite de la regla de menor confianza.
- **W-14. La entropía solo mira literales entre comillas** (`api_key = "…"`, `"api_key": "…"`); un `.env` con `DB_PASSWORD=valor` sin comillas no da hallazgo por entropía (sí por las reglas de formato fijo).

# Hito 4.3: higiene y privacidad (REQ-16 y REQ-19)

## Resumen

| Comprobación | Resultado |
|---|---|
| `just grammars` (8 entradas) | Correcto |
| Pruebas (`cargo test --workspace --all-features`) | **924 correctas**; `clippy -D warnings`, `just deny` y las pruebas de documentación correctos |
| Mutación | `core::hygiene` 59 mutantes y `deps::locks` 20: **0 supervivientes** (un equivalente: `at > 0` frente a `>=` en `in_cargo_target`, que no cambia nada porque `/Cargo.toml` no puede estar versionado); `GitCli::tracked_files` y `base_command` 13 mutantes, con 5 supervivientes iniciales (el límite de lectura de 32 MiB y su frontera) que se mataron haciendo el límite configurable y probando su valor exacto; `scan` (`RootGitignore`) 3 y `evaluate_repository_hygiene` 6: sin supervivientes |
| Determinismo (F4-SC-15) | Dependencias, secretos e higiene idénticos con `--jobs 1`, `3` y `8` (80 manifiestos, 40 hallazgos) |
| Higiene de este repositorio | **9 de 9 (100 %)** tras crear `CONTRIBUTING.md` y `SECURITY.md`; antes fallaban esas dos, carencias reales (7 de 9, 77,8 %) |

## Matriz de cumplimiento

| Requisito | Criterio | Pruebas principales | Resultado |
|---|---|---|---|
| REQ-16 | Lista de comprobaciones con puntuación y desglose | `req_16_the_nine_checks_come_in_the_order_of_the_spec`, `req_16_the_score_counts_applicable_checks_and_rounds_to_one_decimal`, `req_16_the_report_serializes_with_stable_names`, `req_16_the_hygiene_block_validates_and_the_schema_rejects_its_deformations`, `req_16_the_terminal_report_with_hygiene_matches_the_reference_snapshot` | Cumple |
| REQ-16 | Cada comprobación con un caso `pass`, uno `fail` y, donde existe, uno `not_applicable` | `req_16_readme_and_license_are_looked_for_in_the_root_in_any_case`, `req_16_contributing_and_security_are_looked_for_in_the_root_github_and_docs`, `req_16_continuous_integration_is_any_of_the_known_files`, `req_16_gitignore_must_exist_and_ignore_the_artifact_of_each_ecosystem`, `req_16_lockfiles_pass_fail_or_do_not_apply`, `req_16_tracked_files_flag_secrets_dependencies_builds_and_junk`, `req_16_a_tidy_repository_passes_every_check` | Cumple |
| REQ-16 | `.gitignore` por sus reglas reales | `req_16_the_gitignore_uses_the_real_rules_with_negations_anchors_and_subfolders`, `req_16_the_gitignore_is_judged_by_its_real_rules_not_by_its_text` | Cumple |
| REQ-16 | Archivos versionados con Git real | `req_16_tracked_files_lists_what_git_versions_and_not_what_is_only_on_disk`, `req_16_tracked_files_keeps_spaces_unicode_and_newlines_in_paths`, `req_16_a_hostile_configuration_does_not_run_programs_when_listing_tracked_files` (con su control), `req_16_things_git_should_not_track_fail_the_check_but_an_example_does_not`, `req_16_without_git_the_tracked_files_check_does_not_apply` | Cumple |
| REQ-19 | 1. Sin red por defecto | `req_19_the_default_binary_has_no_network_client` (y su control), `req_19_the_default_binary_runs_with_every_network_hint_pointing_nowhere`, `req_19_the_analysis_completes_with_an_empty_network_namespace` (Linux) | Cumple |
| REQ-19 | 2. Registros y *stderr* sin contenido del repositorio | `req_19_the_stderr_has_no_content_of_files_manifests_or_commits`, `req_19_text_aimed_at_an_agent_is_only_data_and_changes_no_behavior`, `req_15_no_output_contains_a_key_or_a_fragment_of_eight_characters_of_it` | Cumple |

**Revisión de `eprintln!`, `Display` y mensajes de error del camino nuevo (T-27).** Solo hay dos puntos de escritura al *stderr* en todo el código: el error fatal (`error: …`, con la ruta y el error del sistema) y la nota de historia (`note: history not available: …`, con la primera línea, de hasta 200 caracteres, del error de `git`); los dos pasan por `redact`. Los errores de lectura de manifiestos llevan ruta, categoría y a lo sumo línea y columna; los `detail` de higiene solo citan rutas (como máximo 10) y frases fijas.

## Revisión del hito (T-28)

Un agente de revisión (solo lectura) y la mutación encontraron, y se corrigieron con su prueba:

| Hallazgo | Corrección |
|---|---|
| `tracked_files().ok()` convertía un plazo agotado, una lista enorme o un fallo de `git` en `not_applicable` con el detalle «no es un repositorio», lo que reducía `possible` e inflaba el porcentaje | Solo «no es un repositorio» y «falta `git`» son `not_applicable`; cualquier otro fallo es `fail` con su propio detalle |
| Una carpeta `target` cualquiera (`src/target/mod.rs`) se marcaba como artefacto de Cargo | Solo cuenta con un `Cargo.toml` al lado |
| Un `requirements.txt` vacío, o con solo `-r otro.txt`, daba por fijado todo | Sin dependencias declaradas no demuestra nada y exige lockfile |
| Dos falsos fallos en este repositorio: los manifiestos del corpus de pruebas contaban como del proyecto (`gitignore` y `lockfiles`) | Los manifiestos de carpetas de pruebas no cuentan para la higiene (sí figuran en dependencias) |
| Comentarios («ocultos incluidos») sin matizar que el recorrido respeta los `.gitignore` | Reescritos |

## Avisos

- **W-15. La higiene depende del recorrido.** Las rutas son las que recorre el análisis: respeta `.gitignore`, `.ignore` y el ignore global del usuario, así que un `README` ignorado por una regla global no cuenta y el resultado puede variar de una máquina a otra (como el resto del recorrido).
- **W-16. Manifiestos rotos y `lockfiles`.** Un manifiesto que no se puede leer no cuenta como manifiesto para `lockfiles` (aparece en `dependencies.errors`); un repositorio con solo manifiestos rotos da `not_applicable`.
- **W-17. `yarn.lock` y sus parientes cuentan como lockfile de Node** (`yarn.lock`, `bun.lockb`, `bun.lock`, `npm-shrinkwrap.json`, en la carpeta o en una superior) aunque `debtscope` no los lea: sin eso, cualquier proyecto con Yarn fallaría `lockfiles`.
- **W-18. Archivos ignorados y nombres que no son UTF-8.** Un archivo que `.gitignore`, `.ignore` o el ignore global excluyen no se lee para secretos (un `.env` ignorado queda sin mirar), y un nombre que no es UTF-8 se informa como ilegible. Con `--hidden`, las carpetas de caché de herramientas entran en el recorrido y, con ellas, sus manifiestos y archivos de prueba en dependencias y en higiene.

# Revisión final de la fase (T-33)

Una revisión independiente de solo lectura, centrada en lo transversal, encontró seis defectos reales; se corrigieron:

| Hallazgo | Corrección |
|---|---|
| Un nombre de archivo que no es UTF-8 no se podía abrir desde su ruta mostrada y, en un archivo de secretos, pasaba sin dejar rastro | Se informa como ilegible en `skipped` (prueba en Linux; macOS no admite esos nombres) |
| `relativePath` del esquema rechazaba un archivo `a:b.txt` que la CLI emite | Solo se rechazan `X:/` y `X:\` |
| La documentación no decía que un archivo ignorado por `.gitignore`, `.ignore` o el ignore global no se lee para secretos, ni que con `--hidden` entran las cachés de herramientas, ni listaba todos los lockfiles no leídos, ni el tercer marcador de «generado» | README, modelo de amenazas y este informe (W-18) |
| Dos comentarios sobre `paths` decían «sin cachés de herramientas» sin matizar `--hidden` | Reescritos |
| El modelo de amenazas decía «*stderr* sin contenido» cuando la primera línea del error de `git` puede citar una rama o una ruta | Matizado: sin contenido de archivos ni de commits |

Pruebas añadidas por la revisión final: la salida real de la CLI cumple el esquema en una carpeta vacía, una solo con binarios, un archivo justo en el límite de tamaño y otro por encima, rutas con Unicode y una clave en el nombre, y las cuatro combinaciones de `--hidden` e `--include-tests` (`req_16_*` de `crates/cli/tests/schema.rs`).
