# Propuesta: fase 2, historia de Git, hotspots, autores y acoplamiento

## Intención

Que `debtscope analyze` use la historia de Git para responder **dónde cambia más el código y quién lo conoce**: una ventana de análisis explicada, el churn de cada archivo con decaimiento temporal, los hotspots por cuadrantes, la propiedad del código (autores y bus factor) y los archivos que cambian juntos. Todo con el desglose de cada número (RNF-06) y sin fallar si el directorio no es un repositorio.

Requisitos que cubre: REQ-06, REQ-07, REQ-08 y REQ-09 de [`docs/spec.md`](../../../docs/spec.md), más las partes de REQ-11 y REQ-18 que la fase necesita (ver «Decisiones de alcance»).

## Alcance

### Dentro
- Puerto `HistorySource` en `core` y adaptador `git` CLI en un crate nuevo, `debtscope-history`.
- Ventana `auto` (fin en el último commit, 12 meses, mínimo 100 commits, tope 5000) y sus anulaciones `--since`, `--until`, `--max-commits` y `--half-life`.
- Exclusión de merges, commits masivos, lockfiles y archivos generados o vendorizados, con recuento de lo descartado.
- Churn ponderado por edad, con renombrados.
- Percentiles, `score`, cuadrantes y motivo en texto.
- Autores por archivo: número, proporción del principal y bus factor; `.mailmap`, bots y anonimización.
- Acoplamiento temporal con mínimos configurables y parejas de carpetas distintas destacadas.
- JSON versionado (`schema_version` 2) y terminal con los bloques nuevos.
- Segundo adaptador `gix` y prueba diferencial, **como último hito y con punto de decisión** (ver «Riesgos»).

### Fuera
- Complejidad cognitiva con `tree-sitter` (fase 3). En esta fase la complejidad de **todos** los archivos es `Approximate` (líneas de código); la fase 3 añade `Structural` sin cambiar el cálculo de hotspots.
- Hotspots por función y búsqueda de secretos en la historia (trabajo futuro de la spec).
- Informe HTML (fase 5).
- Exponer por línea de comandos el umbral de acoplamiento: queda como parámetro con valor por defecto. El umbral de cuadrante sí se expone (`--hotspot-threshold`, por defecto 0,90) tras la calibración de la fase 2.

## Decisiones de alcance

1. **Complejidad aproximada ya en la fase 2.** Sin ella no hay hotspot. Se introduce el tipo `Complexity::{Structural, Approximate}` ahora, para que la fase 3 solo añada la variante `Structural`, y se calcula el percentil **dentro de cada grupo** (REQ-11.2).
2. **Datos y prosa fuera del ranking** (REQ-11.4): Markdown, JSON, YAML y TOML no entran en los hotspots. Se añade un campo `kind` a la tabla de lenguajes.
3. **Detección de archivos generados** (REQ-07.1) por ruta, por nombre y por cabecera. La de cabecera necesita el texto del archivo, por lo que se calcula en `scan` y se guarda en el informe; el recuento de líneas no cambia.
4. **El JSON pasa a la versión 2.** Añadir el bloque `history` con `additionalProperties: false` rompe el esquema (ADR-0004).

## Enfoque

1. **Núcleo puro primero** (`debtscope-core`): tiempo, ventana, churn, percentiles, cuadrantes, autores y acoplamiento son funciones sobre una lista de commits ya cargada. Se prueban sin Git.
2. **Adaptador `git` CLI** (`debtscope-history`): lanza `git log --numstat -z` con argumentos fijos, sin shell, y convierte la salida a `Commit`. Se prueba con repositorios sintéticos creados en directorios temporales.
3. **Integración** en la CLI y los reporteros.
4. **Validación** con un oráculo independiente (`git log --name-only`) y con repositorios reales; benchmark.
5. **`gix`** solo después de cerrar lo anterior, con un *spike* que decide si merece la pena.

Todo con TDD, tarea a tarea (ver `tasks.md`).

## Riesgos

| Riesgo | Mitigación |
|---|---|
| **El repositorio analizado es entrada no confiable y `git` ejecuta configuración del repositorio** (`core.fsmonitor`, `diff.external`, *hooks*) | Argumentos fijos, sin shell, `--no-ext-diff`, `-c core.fsmonitor=false`, entorno limpio (`GIT_CONFIG_GLOBAL`, `GIT_PAGER`, `LC_ALL=C`) y una prueba con configuración hostil |
| Los mensajes de commit pueden contener instrucciones para un agente (SC-09) | El formato de `git log` **no pide el mensaje**: nunca entra en el programa |
| Memoria con historias grandes (RNF-02) | Tope de commits; los commits masivos llegan sin lista de archivos; el acoplamiento descarta archivos con menos de 5 commits antes de formar parejas; se mide en T-12 |
| Los números en coma flotante difieren entre sistemas operativos | `exp2` solo con exponentes exactos en las pruebas con instantáneas, sumas en orden fijo y redondeo a 9 cifras significativas |
| Fechas: zonas horarias y relojes mal puestos (commits «del futuro») | Todo en UTC y por fecha de commit (`committer`, la que usan `--since` y `--until` de Git); orden explícito por `(tiempo, id)`; la ventana se ancla en el último commit y no en la fecha de hoy |
| **`gix` no ofrece fácilmente el recuento de líneas por archivo** (exige diferenciar blobs) y puede consumir semanas | *Spike* de un día (T-14) con criterio de abandono: si no se logra el mismo resultado que `git` en el repositorio sintético, se aplica el primer punto del orden de recorte de la spec y se deja `git` CLI con un doble de pruebas |
| `git` no instalado o *dubious ownership* | Se tratan como «historia no disponible» con su motivo, no como error |
| Repositorio analizado dentro de otro mayor | Se usa `--relative`: solo cuenta la historia bajo la carpeta analizada y las rutas coinciden con las del recorrido |

## Plan de reversión

La fase añade un crate (`history`), módulos en `core`, un campo `kind` en la tabla de lenguajes, un campo opcional `generated` y el bloque `history` del informe. Revertir es eliminar el crate y los módulos y restaurar `schema_version` 1. No se modifica ningún comportamiento de la fase 1 salvo la versión del esquema.

## Criterios de éxito

Los hitos 2.1 a 2.3 de la sección 11 de la spec:
- **2.1:** la ventana `auto` funciona en repositorios vivos, dormidos y recién creados; los 10 primeros archivos coinciden con un recuento hecho con `git log --name-only`; salida determinista.
- **2.2:** cifras de autores verificadas en un repositorio sintético; bots y `.mailmap` gestionados.
- **2.3:** pares de un repositorio sintético detectados sin falsos pares; prueba de simetría.
- **Transversal:** prueba diferencial `git` CLI frente a `gix` y su benchmark (sujeta al punto de decisión).
