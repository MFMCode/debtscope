# Informe de verificación: fase 4

Fase: dependencias, secretos e higiene (REQ-13 a 16 y 19). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [`tasks.md`](tasks.md).

> **Estado de este informe.** Provisional: cubre solo el hito **4.1** (dependencias, REQ-13). Los hitos 4.2 (secretos), 4.3 (higiene) y 4.4 (`--online`) se añaden al cerrar cada uno.

## Resumen del hito 4.1

| Comprobación | Resultado |
|---|---|
| Pruebas (`cargo test --workspace`, todas las *features*) | **786 correctas**, 4 comparaciones en vivo ignoradas (`just oracle`, `just oracle-history`, `just differential`, `just oracle-deps`) |
| `just deny` | Correcto (`toml`, `saphyr`, `serde_json` y `regex` con licencias admitidas) |
| Mutación `debtscope-deps` | 671 mutantes. Tras las correcciones quedan **17 supervivientes aceptados (W-12)**, todos en `gradle.rs` y `swift.rs`; el resto, sin supervivientes. Cada superviviente inicial (64 en esos dos archivos) recibió pruebas hasta dejar solo los que se explican abajo |
| Mutación `core::deps` | 32 mutantes: 29 detectados, 3 no compilables, **0 supervivientes** |
| Oráculos (F4-SC-14) | Coincidencia total en 6 casos (ver abajo) |
| Rendimiento frente a la fase 3 | Sin coste apreciable en repositorios reales (ver abajo) |
| CI en tres sistemas | Pendiente de la última ejecución; Windows falló una vez por un test (ruta con `\` dentro de un `package.json`), corregido en `2d2b927` |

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

- **W-12. Supervivientes de mutación aceptados en los lectores de Gradle y Swift (17).** Los dos son de mejor esfuerzo (REQ-13.2) y se recorren con un cursor sobre texto, no con un analizador. Los supervivientes son: (a) mutaciones de la aritmética del cursor en rutas de recuperación (`+`/`-`/`*` sobre dónde se reanuda tras un comentario sin cerrar o una llamada truncada: `parse_build` 328 y 333, `call` 217, 223, 227, 252, `parse_package` 300, 305, 311), cuyo único efecto es dónde se reanuda un texto ya degenerado y que no cambian ninguna dependencia leída; (b) equivalentes: `tokens.len()` con `<=` (un trozo vacío no casa con ningún brazo), el brazo `upToNextMajor` de `interpret` (sin él cae en el caso general y da lo mismo) y los guardas «con `true`» cuyo cuerpo vuelve a comprobar la condición (`argument` 284, `call` 229, `parse_package` 308); (c) el brazo `b'"'` de `parse_package`, que protege de un `.package(` dentro de una cadena: sin él, la lectura de esa cadena como código no produce una dependencia porque faltan las comillas de la URL. Sin ninguno de ellos se produce un pánico, un bucle ni una fuga: las pruebas hostiles, las de propiedades y el corpus siguen pasando.
