# Informe de verificación: fase 3

Fase: complejidad cognitiva con `tree-sitter` (REQ-10, REQ-11 y REQ-12). Referencias: [`proposal.md`](proposal.md), [`spec.md`](spec.md), [`design.md`](design.md) y [`tasks.md`](tasks.md).

> **Estado de este informe.** Completo: cubre los hitos **3.1** (motor, Rust, Python y TypeScript/JavaScript, informe, hotspots), **3.2** (Java, Kotlin y Swift sin tocar el motor) y **3.3** (métricas extra, tamaño y compilación por gramática, calibración del umbral y rendimiento), el ADR-0009 y la revisión final. Todas las mediciones obligatorias están hechas; lo opcional se indica al final.

## Resumen

| Comprobación | Resultado |
|---|---|
| `just check` (formato, `clippy -D warnings` y pruebas, con todas las *features*) | Correcto |
| Pruebas | **547 ejecutadas, 547 correctas**; 3 comparaciones en vivo ignoradas (`just oracle`, `just oracle-history`, `just differential`) |
| `just grammars` (cada gramática sola y ninguna: clippy y pruebas de `structure`, `scan` y la CLI) | Correcto en las 8 entradas de la matriz |
| `just deny` | Correcto; las siete gramáticas y `tree-sitter` son MIT |
| Cobertura (`cargo llvm-cov`, todas las *features*) | **98,2 % de líneas**; `complexity` 100 %, `compile` 99,5 %, `engine` 97,6 %, `grammar` 96,4 %, `tables/mod` 100 % (las tablas por lenguaje marcan 0 %: son datos `static` evaluados en compilación; `language.rs` marca 77,9 % por el mismo artefacto, ya que sus únicas líneas sin ejecutar son las funciones `const fn` auxiliares) |
| Mutación (`cargo-mutants`) | Sin supervivientes en `structure` (106 mutantes en la revisión del hito 3.1, repetida con el motor al cerrar la fase: 67 mutantes, 58 detectados, 8 no compilables y 1 *timeout*; y en `grammar.rs` y `tables/mod.rs`), `core::complexity`, `core::report`, `core::history_report`, `core::language`, `scan::read`, `report::terminal` y `report::json`. Los *timeouts* son bucles infinitos provocados por el mutante |
| Oráculo de los ejemplos publicados (F3-SC-22) | Totales exactos en Rust, Python, TypeScript, Java y, para los siete primeros ejemplos, Kotlin y Swift; `save` en TypeScript y JavaScript |
| Oráculo de conteo con `tokei` 15.0.0 | Coincidencia exacta en los corpus de Kotlin (23, 7, 5) y Swift (20, 5, 4) |
| Sensibilidad de las tablas (se quita o altera **una fila** y se exige que algún caso falle) | 7 tablas, **155 modificaciones** (Rust 19, Python 15, TypeScript 26, JavaScript 26, Java 22, Kotlin 20, Swift 27): **154 detectadas**. La que no, `opaque: token_tree` de Rust, es una optimización y no una regla de puntuación: los *tokens* de una macro nunca coinciden con un nodo de la tabla, así que el valor es el mismo con y sin ella (medido: −18 % de tiempo en un archivo hostil de 1 MiB de macro). Los supervivientes de las primeras pasadas eran huecos del corpus y están cubiertos |
| Entrada hostil (F3-SC-16) | Sin pánicos ni desbordes: 20 000 niveles de anidamiento en los 6 lenguajes y de 100 000 a 170 000 en Rust, Python, TypeScript, TSX y JavaScript, en un hilo de 256 KiB. Ningún archivo se acerca a los 5 s (medido en Rust: de 3 a 800 ms en *release*) |
| Determinismo | JSON idéntico con `--jobs 1` y `--jobs 8` (e2e con 231 archivos: Rust, Python, TypeScript, JavaScript, shell y documentos) |
| **Hito 3.2: diff del motor entre `fase-3.1` y `fase-3.2`** | **0 líneas** (ver más abajo) |
| CI en tres sistemas | Último commit publicado (`c0f1520`, ejecución 18): **correcto en Linux, macOS y Windows**. Los commits posteriores (revisión del hito 3.1 e hito 3.2) estaban entonces pendientes de empujar. **Actualización (2026-12-12):** todo está publicado y la CI pasa en los tres sistemas (ejecuciones 34 a 37) |

## Matriz de cumplimiento de requisitos

Los criterios son los de [`docs/spec.md`](../../../docs/spec.md), sección 4.3.

| Requisito | Criterio | Pruebas principales | Resultado |
|---|---|---|---|
| REQ-10 | 1. Complejidad cognitiva por función para Rust, Python, TypeScript/JS, Java, Kotlin y Swift | `req_10_rust_gives_the_published_totals`, `req_10_python_gives_the_published_totals`, `req_10_typescript_gives_the_published_totals`, `req_10_javascript_gives_the_published_totals`, `req_10_java_gives_the_published_totals`, `req_10_kotlin_gives_the_published_totals`, `req_10_swift_gives_the_published_totals`, `req_10_the_kotlin_and_swift_examples_of_the_spec_give_five_and_seven`, un `req_10_<lenguaje>_corpus_gives_the_expected_values` por lenguaje y `req_10_the_engine_matches_the_reference_on_random_programs` (8 lenguajes contra una referencia recursiva independiente) | Cumple con las diferencias D-01 a D-08 |
| REQ-10 | 2. Cada lenguaje es una tabla de datos, sin lógica específica en el motor | `req_10_engine_source_names_no_language`, `req_10_every_name_and_field_of_the_rust_table_exists_in_its_grammar` y `req_10_every_table_compiles_against_its_grammar` (todas las tablas, contra su gramática), `req_10_every_language_with_a_table_covers_every_rule_of_the_spec`, `req_10_the_completeness_check_fails_for_a_language_without_cases`, y el diff del motor del hito 3.2 | Cumple |
| REQ-10 | 3. Una *feature* de Cargo por gramática, todas activas por defecto | `req_10_every_grammar_feature_is_offered_and_forwarded_down_to_the_engine`, `req_10_the_ci_tests_each_grammar_feature_alone_and_none`, `req_10_a_grammar_is_available_exactly_when_its_feature_is_enabled`, `req_10_a_disabled_grammar_is_reported_as_such_for_its_files_only`, `req_10_the_binary_reports_each_grammar_as_structural_or_disabled_by_its_feature`; trabajo `grammars` de la CI y `just grammars` | Cumple |
| REQ-10 | 4. Suma por archivo y peor función | `req_10_file_value_is_the_sum_of_functions_and_module`, `req_10_a_tie_for_worst_goes_to_the_function_that_starts_first`, `req_10_top_functions_are_the_twenty_most_complex_with_a_total_order`, `req_10_worst_is_the_maximum_and_the_value_is_the_sum`, `req_11_the_terminal_shows_the_structural_percentage_partial_files_and_top_functions` | Cumple |
| REQ-10 | 5. Errores de sintaxis: análisis parcial | `req_10_a_file_with_syntax_errors_is_partial_and_keeps_what_it_understood`, `req_10_prose_and_control_characters_with_a_code_extension_do_not_panic`, `req_18_mutated_corpus_files_never_panic_and_keep_the_report_invariants`, `req_10_a_method_without_a_name_is_anonymous_and_never_empty`, `req_18_hostile_*_files_finish_in_time_without_panicking` (un grupo por lenguaje) | Cumple con el aviso W-04 |
| REQ-11 | 1. `Structural` o `Approximate`, nunca una cadena | `req_11_an_unavailable_structure_is_approximate_with_the_lines_of_code`, `req_11_code_without_a_grammar_is_unavailable_with_its_reason`, `req_11_each_code_file_carries_its_complexity_and_data_files_do_not`, `req_11_every_approximation_reason_serializes_with_a_name_the_schema_accepts`, `req_11_the_schema_rejects_malformed_complexity` | Cumple |
| REQ-11 | 2. Percentil dentro de cada grupo | `req_11_complexity_percentiles_are_computed_inside_each_group`, `req_11_approximate_files_keep_their_own_percentile_group`, `req_11_a_short_but_complex_file_ranks_above_a_long_simple_one` | Cumple |
| REQ-11 | 3. El informe marca cada archivo y resume el porcentaje estructural | `req_11_the_summary_counts_structural_approximate_and_partial_files`, `req_11_the_structural_percentage_is_rounded_to_one_decimal`, `req_11_complexity_is_serialized_per_file_in_the_summary_and_as_top_functions`, `req_11_the_complexity_in_the_output_follows_the_schema_and_ignores_the_number_of_jobs` | Cumple |
| REQ-11 | 4. Markdown, JSON, YAML y TOML fuera del ranking | `req_11_data_files_have_no_complexity`, `req_11_data_files_have_history_and_authors_but_no_hotspot`, `req_11_only_markdown_json_yaml_and_toml_are_data` | Cumple |
| REQ-12 | 1. Longitud y anidamiento máximo por función, sin alterar el score | `req_12_the_function_of_the_spec_has_three_nested_levels_in_every_language` y el resto de `req_12_*` de `crates/structure/tests/metrics.rs` (líneas, `else if`, cierres, `<module>`, el valor no cambia), `req_12_the_maximum_nesting_matches_the_reference` (8 lenguajes contra una referencia recursiva), `req_12_top_functions_carry_the_extra_metrics_of_their_function`, `req_12_the_extra_metrics_serialize_with_lines_only_when_there_are_some`, `req_12_the_extra_metrics_do_not_take_part_in_the_ranking`, `req_12_the_extra_metrics_of_the_worst_function_do_not_change_the_hotspots` y las deformaciones del esquema | **Cumple longitud y anidamiento; la complejidad ciclomática queda fuera de la fase** (la propuesta la excluye) |

## Hito 3.2: Java, Kotlin y Swift sin tocar el motor (F3-SC-23 y F3-SC-24)

Los tres lenguajes se añadieron **solo como filas de tabla** y su corpus. El motor son tres archivos: `engine.rs` (352 líneas de producción), `compile.rs` (237) y `table.rs` (72). Sus huellas en la etiqueta `fase-3.1` están en `docs/bitacora.md`.

| Comprobación | Resultado |
|---|---|
| `git diff fase-3.1 fase-3.2 -- crates/structure/src/engine.rs crates/structure/src/compile.rs crates/structure/src/table.rs` | **Vacío (0 líneas)** |
| `git log fase-3.1..fase-3.2 -- <esos tres archivos>` | **Ningún commit** (el hito 3.3 sí toca `engine.rs`, solo para REQ-12) |

| Commit | Lenguaje | Código de producción que añade |
|---|---|---|
| `4601f67` | Java | `tables/java.rs` (62 líneas) y 2 líneas de `tables/mod.rs` |
| `5292e68` | Kotlin | `tables/kotlin.rs` (56), 2 líneas de `tables/mod.rs` y 13 de `core::LANGUAGES` (el alta del lenguaje: `core` no lo reconocía) |
| `186d789` | Swift | `tables/swift.rs` (76), 6 líneas de `tables/mod.rs` y 12 de `core::LANGUAGES` (idem) |

| Escenario | Comprobación | Resultado |
|---|---|---|
| F3-SC-23, nombres | Cada nombre y campo de cada tabla existe en su gramática (`req_10_every_table_compiles_against_its_grammar`); añadir una gramática sin tabla es un **error de compilación** (`table_for` es exhaustivo) | Cumple |
| F3-SC-23, motor | El código del motor no contiene nombres de lenguajes (`req_10_engine_source_names_no_language`) | Cumple (ver W-03 sobre su alcance) |
| F3-SC-23, completitud | Los 8 *tipos* de gramática (6 lenguajes) tienen corpus para cada una de las 7 reglas (`req_10_every_language_with_a_table_covers_every_rule_of_the_spec`) | Cumple |
| F3-SC-24, Java | `getWords` 1, `sumOfPrimes` 7, `myMethod` 9, `myMethod2` 2 (y 4), secuencias 4 y 3, `overriddenSymbolFrom` 19, `addVersion` 35 y `toRegexp` 20 | Cumple |
| F3-SC-24, Kotlin | Ejemplo de la spec: **5** (y `sumOfPrimes` 7, `myMethod` 9, `getWords` 1) | Cumple, con la diferencia D-08 |
| F3-SC-24, Swift | Ejemplo de la spec: **7** (y `sumOfPrimes` 7, `myMethod` 9, `getWords` 1) | Cumple |

Lo que resolvieron los corpus (los riesgos que el diseño dejó abiertos, sección 8): en Java, la sentencia `switch` es un `switch_expression` y las etiquetas son un hijo `identifier`; en Kotlin, `break@a` es un `labeled_expression`; en Swift, `break`, `continue` y `return` comparten nodo, los paréntesis son `tuple_expression` y las propiedades calculadas son bloques. **Todo cupo en el formato de tabla existente.**

## Diferencias conocidas con SonarSource

La spec describe la métrica con palabras propias y fija como oráculo los totales publicados; estas son las diferencias deliberadas.

| Id | Diferencia | Dónde está fijada |
|---|---|---|
| D-01 | Sin recursión de ninguna clase (SonarSource suma 1 por función de un ciclo de llamadas) | Decisión del autor |
| D-02 | Sin las excepciones del apéndice A (funciones «declarativas» de JavaScript, decoradores de Python) | Propuesta |
| D-03 | El código de pruebas cuenta (en Rust, los módulos `#[cfg(test)]` del mismo archivo elevan el valor) | Medido en T-21: los módulos `#[cfg(test)]` pesan del 0,2 % al 4,3 %; `tests/` y `benches/`, hasta el 37 % (W-09) |
| D-04 | El contenido de las macros de Rust no se inspecciona (`tree-sitter` solo ve *tokens*) | Corpus `shapes.rs` |
| D-05 | El nivel de anidamiento sube para todo el subárbol de una estructura, condición incluida. Solo difiere si una condición contiene un cierre o una estructura con otras dentro | Corpus `if_in_condition` de Rust: 4 frente a 3 |
| D-06 | `<module>` puede ser la peor unidad y aparece en `top_functions` | Diseño, sección 8 |
| D-07 | Un `timeout` descarta el archivo entero | Diseño, sección 8 |
| D-08 | **Kotlin:** cualquier expresión con etiqueta (`run@ { … }`) suma 1 como un salto con etiqueta | Corpus `Labels.kt`, caso `labeledLambda`: 3 frente a 2 |

Decisiones de modelado sin equivalente en SonarSource: los accesores y observadores de Swift forman una unidad por propiedad; los accesores de Kotlin y los constructores secundarios son unidades anónimas; un método de un `impl` dentro de otra función es una función anidada (sube el nivel).

## Avisos pendientes

- **W-01. CI de los commits recientes.** Hasta `cea31d4` (T-20) está en verde en Linux, macOS y Windows (ejecuciones 21 y 22). La ejecución 20 (`c3000d0`, T-19) falló solo en Linux por la prueba hostil de Swift (W-08), corregida en `1e58439`.
- **W-02. Cambio de totales en repositorios con Kotlin o Swift.** Al darlos de alta en `core`, esos archivos pasan a contarse en las líneas y en los lenguajes del informe, también en la fase 1. Es coherente con ampliar los lenguajes, pero los totales de un repositorio con Kotlin o Swift cambian respecto a versiones anteriores.
- **W-03. Alcance de la prueba de independencia del motor.** `req_10_engine_source_names_no_language` solo detecta nombres de lenguajes; no ve lógica específica disfrazada. Las garantías reales son el diff vacío, el oráculo aleatorio de 8 lenguajes y la sensibilidad de cada fila de cada tabla.
- **W-04. Un archivo parcial es un mínimo fiable, no un valor exacto.** `tree-sitter` puede descartar una función entera al recuperarse de un error; en Kotlin, una clase con todo el cuerpo en una línea sale parcial aunque el valor es correcto (`OneLineClass.kt`).
- **W-05. Tiempo de las pruebas hostiles.** Unos 12 s en *debug* (en *release*, de 3 a 800 ms por archivo medidos en Rust). Si se vuelven lentas en CI se aíslan en un trabajo aparte.
- **W-06. Conteo de líneas de Swift.** Las cadenas con almohadillas (`#"…"#`) no están soportadas, igual que en `tokei`; afecta al recuento de líneas, no a la complejidad.
- **W-07. El umbral de hotspot (0,90) está calibrado solo con repositorios de Rust.** Se confirma con la complejidad cognitiva (T-21, abajo), pero `tokio` y `cargo` están cerca del límite inferior del 3 %; otros lenguajes y tamaños de repositorio no se han medido.
- **W-11. Memoria de los archivos hostiles.** El análisis de un archivo de 1 MiB con decenas de miles de niveles sin cerrar usa mucha memoria en `tree-sitter` (medido, `--jobs 1`: Rust 219 MB, Python unos 385 MB, Swift unos 765 MB; en repositorios reales el pico total es de 14 a 23 MB). Se multiplica por `--jobs` si coinciden varios archivos así. Solo lo acotan `--max-file-size` (1 MiB por defecto) y `--jobs`; `tree-sitter` no tiene límite de memoria. No se arregla en esta fase.
- **W-09. El código de pruebas cuenta para los hotspots (D-03).** En `tokio`, 9 de 27 hotspots son archivos de `tests/` o `benches/`.
- **W-08. El plazo de 5 s no interrumpe la recuperación de errores del final del archivo.** `tree-sitter` solo llama al control de progreso entre pasos del análisis; al llegar al final de un archivo con miles de niveles sin cerrar, la gramática de Swift cierra todos de golpe en un único paso de unos 3,4 s (en *debug*) en el que no hay ninguna llamada. Medido con `Limits` de 1, 3 y 4,3 s: el análisis tarda 4,3 s igualmente. Es lineal en el tamaño (en *release*, Swift 0,8 s para 512 KiB, 1,6 s para 1 MiB y 3,2 s para 2 MiB; Kotlin y Rust, unas ocho veces menos), así que con el tamaño máximo por defecto (1 MiB) queda acotado, pero con `--max-file-size` mayor el plazo de 5 s deja de ser una garantía para ese tipo de entrada. Salió en la CI de Linux (10,6 s con el ejecutor cargado, límite de la prueba 10 s). La prueba usa ahora 256 KiB para ese caso; no se ha cambiado el motor. Si T-22 lo recomienda, la salida es descartar por tamaño los archivos de más de N MiB antes de analizarlos.

## T-20: Tamaño y tiempo de compilación por gramática

Medido con `scripts/grammar-sizes.py` (`just sizes`): CLI en *release* (`lto = "thin"`, `strip = true`), un directorio de destino nuevo por caso, tras una compilación de calentamiento descartada. «Aporta» es la diferencia con `none` (sin ninguna gramática). Con `-j1` el tiempo es el trabajo total de compilación; con todos los núcleos, buena parte de la compilación de C de las gramáticas queda tapada por el resto del grafo de dependencias.

Con `-j1` el tiempo es el trabajo total de compilación: no lo enmascara el paralelismo, y su diferencia con `none` es el coste de la gramática.

| Gramáticas | Binario (MiB) | Aporta (MiB) | Compilación (s) | Con `-j1` (s) | Aporta con `-j1` (s) |
|---|---:|---:|---:|---:|---:|
| none | 2.79 | +0.00 | 17 | 70 | +0 |
| rust | 3.97 | +1.18 | 17 | 71 | +1 |
| python | 3.33 | +0.54 | 16 | 70 | +1 |
| typescript | 5.66 | +2.87 | 16 | 72 | +2 |
| javascript | 3.30 | +0.51 | 16 | 70 | +1 |
| java | 3.30 | +0.51 | 16 | 70 | +0 |
| kotlin | 6.21 | +3.42 | 17 | 71 | +1 |
| swift | 6.92 | +4.13 | 16 | 72 | +2 |
| all | 15.28 | +12.49 | 19 | 81 | +11 |

- **El coste es tamaño, no tiempo.** Cada gramática añade de 0 a 2 s de compilación (en serie) y todas juntas 11 s sobre 70 s; con 8 núcleos el total pasa de 17 s a 19 s. El resultado coincide con la medición previa de T-20 (Rust 1,2 MB, Python 0,5, TypeScript con TSX 2,9, JavaScript 0,5, Java 0,5, Kotlin 3,4, Swift 4,1).
- **Las tres más caras son Swift (+4,1 MiB), Kotlin (+3,4) y TypeScript/TSX (+2,9)**: 10,4 de los 12,5 MiB que suman todas. Con las dos primeras gramáticas (Rust y Python) el binario es de unos 4,5 MiB (2,8 + 1,2 + 0,5; medido antes: 4,4) frente a 15,3 con todas. Es el argumento de las *features* por gramática (REQ-10.3), que ya están y se prueban una a una en la CI.
- **Decisión para el ADR-0009:** mantener las siete activas por defecto (el binario de 15,3 MiB es aceptable para una herramienta de escritorio) y documentar en el README cómo reducirlo.
- **Linux y Windows** (ejecutores de GitHub con 4 CPU, trabajo manual `.github/workflows/grammar-sizes.yml`, ejecución 1 sobre `5ff4255`; mismas columnas):

| Gramáticas | Linux: binario (MiB) | Aporta | Compilación (s) | Con `-j1` (s) | Windows: binario (MiB) | Aporta | Compilación (s) | Con `-j1` (s) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| none | 3,31 | +0,00 | 32 | 75 | 3,29 | +0,00 | 52 | 123 |
| rust | 4,52 | +1,22 | 32 | 77 | 4,47 | +1,18 | 53 | 147 (¹) |
| python | 3,90 | +0,59 | 32 | 76 | 3,85 | +0,56 | 53 | 124 |
| typescript | 6,19 | +2,89 | 34 | 78 | 6,13 | +2,83 | 57 | 129 |
| javascript | 3,85 | +0,54 | 32 | 77 | 3,80 | +0,51 | 54 | 126 |
| java | 3,85 | +0,55 | 33 | 77 | 3,81 | +0,52 | 54 | 125 |
| kotlin | 6,72 | +3,42 | 33 | 78 | 6,68 | +3,39 | 54 | 127 |
| swift | 7,40 | +4,10 | 34 | 79 | 7,35 | +4,06 | 55 | 129 |
| **all** | **15,76** | **+12,45** | **37** | **88** | **15,60** | **+12,31** | **61** | **144** |

  (¹) Dato atípico: +24 s frente a +2 a +6 s de las demás y +21 s de todas juntas, que no puede ser menor que una sola; se atribuye a ruido del ejecutor y no se repitió.
- **El resultado es el mismo en los tres sistemas:** cada gramática aporta el mismo tamaño (±0,1 MiB: Swift 4,1, Kotlin 3,4, TypeScript 2,9, Rust 1,2, y 0,5–0,6 las tres pequeñas), el binario con todas ronda los 15,3–15,8 MiB y el tiempo de compilación sube poco (+5 s sobre 32 en Linux con 4 núcleos, +9 s sobre 52 en Windows; en serie, +13 s y +21 s). Windows compila unas 1,6 veces más despacio que Linux.
- **Limitación: el trabajo de macOS del ejecutor de GitHub se canceló** tras unos 15 minutos sin terminar (no se investigó si fue la cola o el límite del ejecutor), así que macOS solo está medido en mi máquina (M1 Pro, 8 núcleos), con la misma herramienta.

## T-21: Calibración del umbral de hotspot (F3-SC-26)

Clones de `ripgrep` (`3e85c6c148`), `tokio` (`d2b2f24682`) y `cargo` (`52e4c460a5`) con 2 años de historia, ventana de 12 meses, `--hotspot-threshold` de 0,75 a 0,95. «Antes» es el binario sin gramáticas (complejidad = líneas de código, igual que la fase 2); «después», con todas.

| Repositorio (elegibles) | Antes (0,90) | Después (0,90) | Después (0,85) |
|---|---:|---:|---:|
| `ripgrep` (108) | 8 (7,4 %) | **6 (5,6 %)** | 9 (8,3 %) |
| `tokio` (816) | 32 (3,9 %) | **27 (3,3 %)** | 45 (5,5 %) |
| `cargo` (1397) | 85 (6,1 %) | **48 (3,4 %)** | 96 (6,9 %) |

**Resultado: el 0,90 cumple el criterio (3 % a 10 %) en los tres y se mantiene**; no hay cambio de código. La tabla completa con los otros umbrales está en el ADR-0006.

**Efecto de contar el código de pruebas de Rust (D-03).** Suma de la complejidad cognitiva de los archivos Rust, con los módulos `#[cfg(test)]` quitados con un script (que respeta comentarios, cadenas y literales) y, aparte, quitando también `tests/` y `benches/`:

| Repositorio | Total | Sin `#[cfg(test)]` | Sin además `tests/` y `benches/` |
|---|---:|---:|---:|
| `ripgrep` (105 archivos, 40 módulos) | 3044 | 2912 (−4,3 %) | 2824 (−7,2 %) |
| `tokio` (816 archivos, 23 módulos) | 6042 | 6028 (−0,2 %) | 3782 (−37,4 %) |
| `cargo` (1392 archivos, 81 módulos) | 15035 | 14905 (−0,9 %) | 13929 (−7,4 %) |

Los módulos `#[cfg(test)]` pesan poco (de 0,2 % a 4,3 %); lo que pesa es el directorio `tests/`. Sobre los hotspots, la consecuencia es W-09: en `tokio` 9 de 27 son pruebas o *benchmarks* (en `cargo`, 2 de 48; en `ripgrep`, ninguno). Se mantiene D-03 (la herramienta no sabe qué es «código de producción» en todos los lenguajes) y queda como mejora posible una opción para excluir rutas de pruebas.

## T-22: Rendimiento (F3-SC-27) y comparación con `rust-code-analysis`

**Rendimiento.** `analyze --no-history --format json`, mediana de 7 ejecuciones tras una de calentamiento (Apple M1 Pro, 8 núcleos, caché caliente). «Fase 2» es el binario compilado desde `306fd1d` (último commit de la fase 2 y sus mejoras); «sin gramáticas», el actual con `--no-default-features` (mismo recorrido y conteo, sin análisis estructural); «todas», el actual con las siete. Memoria: máximo de memoria residente del proceso.

| Repositorio (archivos · líneas de código) | `--jobs` | Fase 2 | Sin gramáticas | Todas |
|---|---:|---:|---:|---:|
| `ripgrep` (150 · 44 101) | 1 | 0,05 s · 5 MB | 0,04 s · 5 MB | 0,22 s · 14 MB |
| | 8 | 0,02 s · 5 MB | 0,02 s · 6 MB | 0,06 s · 22 MB |
| `tokio` (859 · 109 329) | 1 | 0,12 s · 5 MB | 0,12 s · 5 MB | 0,67 s · 14 MB |
| | 8 | 0,04 s · 5 MB | 0,04 s · 6 MB | 0,16 s · 16 MB |
| `cargo` (2303 · 314 118) | 1 | 0,35 s · 7 MB | 0,35 s · 8 MB | **1,47 s · 15 MB** |
| | 8 | 0,20 s · 8 MB | 0,19 s · 8 MB | **0,44 s · 23 MB** |

- **El objetivo se cumple con mucho margen:** `cargo` con 8 hilos tarda 0,44 s (límite: 10 s). Por eso **no se mide `Parser` por archivo frente a `thread_local!`**: la tarea solo lo exige si se supera el límite. La estrategia de `Parser` no ha cambiado, así que tampoco hay nada que comparar en el resultado.
- **Coste del análisis estructural:** de 2,3 a 4,2 veces el tiempo de la fase 2 (en serie, `cargo`: 0,35 s → 1,47 s, unos 0,8 ms por archivo de código) y de 5-8 MB a 14-23 MB de memoria. En términos absolutos sigue siendo menos de medio segundo con 8 hilos en un repositorio de 314 000 líneas. El análisis escala con los hilos (en `cargo`, 3,3 veces de 1 a 8).
- **Sin historia.** Con historia el tiempo lo domina `git log` (2,8 s en `cargo`, ADR-0007), no el análisis estructural.
- **W-08.** Con el tamaño máximo por defecto (1 MiB) la entrada hostil queda acotada (Swift: 1,6 s por MiB en *release*), así que **no se añade ningún descarte por tamaño**: `--max-file-size` ya lo es. Sigue documentado que, si se sube, el plazo de 5 s no cubre la recuperación de errores del final del archivo.

**Comparación informativa con `rust-code-analysis-cli` 0.0.25** (se instaló sin problemas con la versión de Rust del proyecto). Suma de complejidad cognitiva por archivo Rust, 8 hilos:

| Repositorio | Archivos comparados | Iguales | Mayor en `debtscope` | Menor | Suma `debtscope` / RCA | Correlación de rangos (Spearman) |
|---|---:|---:|---:|---:|---:|---:|
| `ripgrep` | 105 | 88 (84 %) | 15 | 2 | 3044 / 2957 | 0,999 |
| `tokio` | 816 | 690 (85 %) | 126 | 0 | 6042 / 5327 | 0,993 |
| `cargo` | 1138 | 1043 (92 %) | 87 | 8 | 15 035 / 14 707 | 1,000 |

- **Causa principal confirmada: `loop`.** RCA no cuenta `loop { }` (ni sube el nivel dentro); `debtscope` sí, como los demás bucles. Con una muestra mínima: `loop { if a { break; } }` da 3 en `debtscope` y 1 en RCA, y `while a { … }` da 3 en los dos. Sustituyendo `loop {` por `while true {` en una copia de los repositorios, los archivos iguales pasan a 90,5 % (`ripgrep`), 99,1 % (`tokio`) y 93,5 % (`cargo`).
- **Causa secundaria confirmada: `let … else` anidado.** `debtscope` lo trata como una estructura (`1 + nivel`, y sube el nivel); RCA suma 1 sin nivel. En el primer nivel de una función coinciden; dentro de un `match`, un `if` o un `for`, `debtscope` da 1 más (3 frente a 2).
- **Sin explicar:** el resto de diferencias (alrededor de un 6-10 % de los archivos en `ripgrep` y `cargo`, de ±1 a ±7 puntos por archivo) no se ha analizado una a una.
- **RCA no dio salida para 335 archivos de `tests/testsuite` de `cargo`** al recorrer el directorio (sí al darle un archivo suelto); causa no investigada. No cuentan en la tabla.
- **Velocidad (informativa; RCA escribe un JSON por archivo):** RCA tarda 4,2 s, 13,6 s y 17,4 s en `ripgrep`, `tokio` y `cargo`; `debtscope` 0,06 s, 0,16 s y 0,44 s (también con 8 hilos).

**Hallazgos de este trabajo.**
- **Cadenas `let` de Rust (corregido).** `if let Some(x) = a && let Some(y) = b && x > y` daba 1 en lugar de 2: la gramática representa la cadena con un nodo `let_chain`, no con un `binary_expression`, y sus `&&` no contaban (RCA tampoco los cuenta). Se añadió `let_chain` a los lógicos de la tabla de Rust, con un archivo de corpus (`let_chains.rs`, 11), y se comprobó que sin esa fila el corpus falla. `cargo` usa 73 cadenas así. La calibración del umbral no cambia.
- **W-10. `str![…]` rompe el análisis de una función de Rust (límite de la gramática).** `tree-sitter-rust` 0.24.2 no admite una macro llamada `str!` (la macro `snapbox::str![…]` que usa `cargo`) porque `str` es un tipo primitivo: el archivo sale como parcial. En `cargo`, 530 de 1395 archivos Rust salen parciales: 524 en `tests/` (su causa no se ha comprobado una a una; muchos son fixtures y usan esa misma macro), 5 en `crates/` y 1 en `src/`. De los cinco archivos de código (`key.rs`, `partial_version.rs`, `index.rs`, `rust_version.rs`, `frontmatter.rs`) se comprobó que el primer error es `str![…]`, siempre en sus pruebas. Un archivo parcial es una cota inferior (W-04). En `ripgrep` y `tokio` no hay ninguno.

## Revisión final de calidad (T-23)

Revisión independiente (un agente de revisión de código sin acceso a mis notas) del código de producción de la fase, con la instrucción de informar solo de defectos reales con un caso concreto. Encontró **uno**, que comprobé con un caso mínimo antes de arreglarlo:

- **Un comentario entre `else` e `if` convertía el `else if` en un `if` anidado en Java, Kotlin y Swift.** En esas gramáticas `else` es un *token* hermano del `if`, y el motor solo recordaba «mi hermano anterior es un `else`» para el hijo inmediato: un comentario en medio lo borraba. `if (a) { } else /* nota */ if (b) { }` daba 4 en lugar de 2 (y anidamiento 2 en lugar de 1), lo que infla el valor del archivo, sus percentiles y el `top_functions`. Rust, TypeScript, JavaScript y Python no se veían afectados (su `else` es un nodo que agrupa a todos sus hijos). Los corpus no tenían ningún comentario en esa posición: por eso no lo vio ni la sensibilidad de las tablas ni las propiedades aleatorias, que no generan comentarios. **Corregido** (los comentarios, *extras* de la gramática, no cuentan como hermano) con dos casos nuevos por lenguaje (`block_comment` y `line_comment`, 2 cada uno) que antes daban 4; la mutación del motor vuelve a quedar sin supervivientes (el mutante que quita la comprobación se detecta).
- **`top_functions` incluía archivos generados y vendorizados** (`vendor/`, `dist/`, `*.min.js`, cabecera `@generated`), que los hotspots ya excluían: un *bundle* minificado podía copar las 20 funciones más complejas. Segunda revisión (integración: `scan`, `core`, `report`, `cli`, CI y esquema). **Decidido y corregido** (D-10): `top_functions` los excluye; `files` y `summary.complexity` los conservan. Prueba nueva en `core::report`; la spec y la descripción del esquema se actualizaron.
- **`scripts/grammar-sizes.py` ocultaba el error de `cargo` y dejaba el directorio temporal si fallaba.** Ahora muestra el final de la salida de `cargo` y siempre borra el directorio (comprobado con una *feature* inexistente).
- La revisión de integración confirmó que no hay otros defectos: la salida no depende de `--jobs` (recorrido indexado, `top_functions` con orden total, caché de tablas con `OnceLock` determinista), el reenvío de *features* (con ninguna, `swift`, `kotlin`, `rust` y `python`), la CI y el esquema.
- Una revisión de comentarios (verificados contra el código, la convención de idioma y las anotaciones `+N` del corpus) y `cargo doc` con avisos como errores no encontraron nada.
- El revisor confirmó que no hay otros defectos en: el motor iterativo (orden de la pila, nivel del `else if`, secuencias lógicas, nodos opacos), la compilación de tablas (identificadores por nombre y búsquedas con límites), la aritmética saturada, el orden total de `top_functions` (independiente de `--jobs`), el redondeo del porcentaje estructural, la serialización frente al esquema y la agrupación de percentiles. La única conducta que depende de `--jobs` es el plazo de 5 s por archivo, que la spec pide (F3-SC-18).

Otros defectos que encontró el trabajo de cierre, ya corregidos o documentados: el guardia especulativo de `lines_of` (eliminado, T-19), la prueba hostil de Swift que dependía del ejecutor y el plazo que no interrumpe el final del análisis (W-08), las cadenas `let` de Rust (corregidas, T-22) y `str![…]` (W-10, límite de la gramática).

## Pendiente

- **Ninguna medición obligatoria.** Solo queda, si se quiere, repetir el trabajo `Tamaño por gramática` para obtener macOS en el ejecutor de GitHub (se canceló) y repetir Windows para confirmar el dato atípico de Rust en serie. Se anota como no bloqueante.
