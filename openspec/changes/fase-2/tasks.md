# Tareas: fase 2

Cada tarea sigue el ciclo **rojo → verde → refactor**: primero las pruebas que fallan, después la implementación mínima y, al final, la limpieza. Se cierra con `just check` en verde y, en los módulos nuevos de `core` y `history`, con `cargo mutants` sin supervivientes (los equivalentes se justifican o se eliminan simplificando). Las pruebas de requisito se llaman `req_NN_descripcion`. Los commits son uno por tarea, en Conventional Commits y sin trailers.

Orden: T-01 a T-09 (núcleo puro, sin Git), T-10 y T-11 (adaptador y CLI), T-12 y T-13 (validación y calidad), T-14 a T-16 (`gix`, con punto de decisión) y T-17 (cierre). **Las fases 2.1 a 2.3 se cierran al terminar T-13**; `gix` no bloquea esa entrega.

---

## T-01: Tiempo

**Qué.** `core::time` con `civil_from_unix`, `unix_from_civil`, `format_rfc3339` y `parse_date`.

**Aceptación.**
- Fechas conocidas: 1970-01-01, 2000-02-29, 2100-03-01 (no bisiesto), 2038-01-19T03:14:08Z.
- `parse_date` rechaza `2025-02-30`, `2025-13-01`, `25-01-01` y cadenas vacías.
- Propiedad `proptest`: ida y vuelta entre 1970 y 2200.

## T-02: Tipos de historia y puerto

**Qué.** `core::history` con `Commit`, `Author`, `FileChange`, `HistoryQuery`, `HistoryError` y el *trait* `HistorySource`. Un doble `FakeHistory` en las pruebas.

**Aceptación.**
- El doble implementa el contrato (sin merges, con `files_changed` y `changes` vacías si supera el límite).
- `rnf_05_*` sigue en verde: `core` no gana dependencias.

## T-03: Exclusiones, tipo de lenguaje y marca `generated`

**Qué.** `is_excluded_path`, `is_generated_text`, `LanguageKind` en la tabla, `generated` en `FileOutcome::Analyzed` y `FileMetrics` (omitido del JSON si es `false`), y su cálculo en `scan`.

**Aceptación.**
- Escenario F2-SC-09: cada regla por separado (`vendor/` sí, `vendors.rs` no; `app.min.js` sí, `admin.js` no; cabecera en la línea 10 sí, en la 11 no).
- Markdown, JSON, YAML y TOML son `Data`; el resto, `Code` (prueba que recorre la tabla).
- El oráculo de `tokei` y la instantánea de fase 1 no cambian salvo el campo nuevo.

## T-04: Ventana

**Qué.** `select_window` y `WindowReason` según la sección 3 del diseño.

**Aceptación.**
- Escenarios F2-SC-01 a F2-SC-06 con listas de commits sintéticas, incluidas las fronteras: justo 100, 99 y 101 commits; exactamente 365 días; más de 5000; empates de tiempo; lista vacía.
- Propiedades: la ventana contiene siempre el commit más reciente en `Auto`; nunca hay más commits que `max_commits`; el resultado no depende del orden de entrada.

## T-05: Churn

**Qué.** `core::churn` con descarte de commits masivos, renombrados, decaimiento y redondeo.

**Aceptación.**
- Escenarios F2-SC-08 y F2-SC-10 (30 = 20 + 20 × 0,5; el commit de 50 archivos cuenta y el de 51 no).
- Renombrado simple y encadenado (`a → b → c`); archivo borrado; archivo fuera del recorrido; archivo excluido.
- Propiedades: churn ponderado ≤ churn bruto; monótono al añadir un cambio; el orden de entrada no importa.

## T-06: Percentiles, score y cuadrantes

**Qué.** `Complexity`, `percentile_ranks`, `Quadrant`, el cálculo del score y el motivo en texto.

**Aceptación.**
- Escenarios F2-SC-11 y F2-SC-12, con una prueba que mezcla `Structural` y `Approximate` y comprueba los grupos.
- Valores conocidos: un solo archivo da 0,5; empates dan el mismo percentil; 4 valores distintos dan 0,125, 0,375, 0,625, 0,875.
- Un archivo con churn 0 nunca es `Hotspot` ni `ActiveSimple`.
- Propiedades: percentil en (0, 1); monótono; `score` monótono respecto al churn con la complejidad fija.

## T-07: Autores

**Qué.** `core::authors` con identidad, bots, bus factor y anonimización.

**Aceptación.**
- Escenario F2-SC-13 con los números exactos (2 autores, 6/9, bus factor 2).
- Frontera del 80 %: 8 de 10 commits para un autor da bus factor 1; 7 de 10, 2.
- Mayúsculas en emails, desempate del nombre, orden de la anonimización estable.
- El tipo del informe no contiene ningún campo de email (prueba de compilación y de serialización).

## T-08: Acoplamiento

**Qué.** `core::coupling` con poda, grado, mínimos, parejas de carpetas distintas y orden.

**Aceptación.**
- Escenario F2-SC-14 con los números exactos (8 / 9,5 ≈ 0,84; 3 compartidos no aparece).
- Simetría y no dependencia del orden de archivos (propiedad).
- Un commit de 50 archivos cuenta; uno de 51 no; los archivos con menos de 5 commits no forman parejas (prueba de la poda sin cambio de resultado frente a no podar).
- Sin parejas falsas: archivos que nunca coinciden en un commit no aparecen.

## T-09: Ensamblado, esquema v2 y salidas

**Qué.** `build_history`, `History` y `HistoryReport`; `schema_version` 2 y `docs/report-schema.json`; bloque `history` en el reportero JSON y en el de terminal.

**Aceptación.**
- Escenarios F2-SC-15 (esquema y deformaciones) y F2-SC-21.
- `build_history` no depende del orden de `commits` ni de `files` (propiedad).
- Instantáneas con `insta` para historia disponible y para cada motivo de no disponible.
- La subida a la versión 2 se registra en ADR-0006 (T-17); los ADR existentes no se reescriben.

## T-10: Adaptador `git` CLI

**Qué.** Crate `history` con `GitCli`, `parse_log` y `TestRepo`.

**Aceptación.**
- Contrato del puerto sobre repositorios sintéticos: merges excluidos, masivos sin lista, binarios con 0/0, renombrados con `previous_path`, `.mailmap`, subcarpeta (F2-SC-18), vacío y no repositorio (F2-SC-05 y F2-SC-07).
- Nombres con espacios, comillas, tabuladores y saltos de línea.
- Escenario F2-SC-17: configuración hostil sin ejecutar el programa externo; el mensaje de commit no se lee (se comprueba sobre los argumentos).
- Un `git` inexistente (ruta modificada) da `GitNotFound`.
- Sin dependencia del reloj, la identidad ni la configuración global del usuario.

## T-11: CLI de extremo a extremo

**Qué.** Opciones de historia, conexión con `GitCli`, avisos en la salida de error y códigos de salida.

**Aceptación.**
- Escenarios F2-SC-07, F2-SC-15 y F2-SC-20 con ejecuciones reales del binario.
- `--no-history` produce `history.reason = disabled` y ningún aviso.
- `--jobs 1` y `--jobs 8` dan el mismo JSON sobre un repositorio sintético.
- Una prueba con el doble `FakeHistory` comprueba que la CLI no depende del adaptador concreto.

## T-12: Oráculo independiente, repositorios reales y medición

**Qué.** Prueba y receta `just oracle-history <ruta>` que comparan los 10 archivos con más commits con `git log --name-only`; ejecución sobre el propio repositorio y sobre al menos un repositorio público mediano y uno grande; medición de tiempo y memoria del adaptador y de `build_history`.

**Aceptación.**
- Escenario F2-SC-19.
- Los hitos 2.1 a 2.3 comprobados con repositorios sintéticos y reales (vivo, dormido y recién creado).
- Resultados con el hardware usado en `docs/bitacora.md`, con la proporción de tiempo en `git` frente a `core` y la decisión sobre paralelizar la historia con el recorrido.
- Calibración de los valores por defecto (sección 4.2, punto 8): si una medición aconseja cambiarlos, se anota para el ADR.

## T-13: Calidad de la parte 2.1 a 2.3

**Qué.** Mutación por módulo, cobertura, `just check`, `just deny` y la CI en tres sistemas.

**Aceptación.**
- `cargo mutants` sin supervivientes en `time`, `window`, `churn`, `hotspot`, `authors`, `coupling`, `exclude`, `history_report` y el analizador; los equivalentes, justificados.
- Cobertura de líneas igual o superior al 95 % en los módulos nuevos de `core`.
- CI en verde en Linux, macOS y Windows (valida `GIT_CONFIG_GLOBAL` y las rutas en Windows).
- Se añaden REQ-06 a REQ-09 a `docs/implemented-requirements.txt` si `gix` ya se ha resuelto o, en caso contrario, al cerrar T-17.

> **Punto de control.** Hasta aquí está la entrega mínima de la fase. Se anota en la bitácora el estado (`fase 2 sin gix`) antes de seguir.

## T-14: *Spike* de `gix` y punto de decisión

**Qué.** Un día como máximo. Programa de prueba (no se integra) que reproduce con `gix` el resultado de `GitCli` en el repositorio sintético de F2-SC-16.

**Aceptación.**
- Decisión escrita en la bitácora: **continuar** si el resultado coincide, con estimación de lo que falta; **abandonar** si no, con el motivo (por ejemplo, recuento de líneas o `.mailmap`).
- Peso medido de la dependencia: tiempo de compilación en limpio y tamaño del binario con y sin `gix`.
- Si se abandona, se saltan T-15 y T-16 y se cierra con `git` CLI y el doble de pruebas.

## T-15: Adaptador `gix` y prueba diferencial

**Qué.** `Gix` implementa `HistorySource` con el mismo contrato, tras una *feature* de Cargo.

**Aceptación.**
- Escenario F2-SC-16: listas de commits iguales campo a campo e informe idéntico byte a byte sobre el repositorio sintético y sobre el propio repositorio.
- Pruebas del contrato del puerto, las mismas de T-10, sobre `Gix`.
- `cargo deny` en verde con las dependencias nuevas.

## T-16: Benchmark `git` CLI frente a `gix`

**Qué.** Medición de tiempo y memoria sobre repositorios reales.

**Aceptación.**
- Resultados en la bitácora con el hardware usado.
- Decisión sobre el adaptador por defecto basada en esos datos.

## T-17: Cierre de la fase

**Qué.** ADR, documentación y verificación.

**Aceptación.**
- ADR-0006, **definición de hotspot** (percentiles, decaimiento y cuadrantes frente al producto clásico), con las mediciones de T-12; y ADR-0007, **acceso a Git** (`git` CLI frente a `gix`, y `git2` descartado), con los datos de T-14 a T-16 o el motivo de abandono.
- `docs/implemented-requirements.txt` con REQ-06 a REQ-09 y la CI exigiendo sus pruebas.
- `verify-report.md` con la matriz requisito → prueba → resultado, comprobada contra el código, y los avisos pendientes.
- Spec, sección 11 y sección 10 (lista de ADR) actualizadas; README con el uso de la historia y las opciones nuevas.
- Entrada de la fase 2 en `docs/bitacora.md`.
- `just check` y `just deny` en verde y la CI en verde en los tres sistemas.
