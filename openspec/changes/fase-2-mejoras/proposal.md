# Propuesta: mejoras de la lectura de historia (fase 2.1)

## Intención

Tres mejoras pendientes de la revisión de la fase 2, que tocan solo la lectura de la historia y no el cálculo del informe:

1. **Leer solo la historia que la ventana necesita.** Con la ventana `auto`, hoy se piden 5001 commits a `git` y la ventana usa, por ejemplo, 1987 (`cargo`). Más del 90 % del tiempo de un análisis es `git`.
2. **Endurecer el `.mailmap`.** La configuración del repositorio analizado (`mailmap.file`, `mailmap.blob`) puede hacer que se lea un archivo local cualquiera. El repositorio es entrada no confiable.
3. **Límite de tiempo.** Un repositorio hostil o enorme puede hacer que `git` tarde indefinidamente, y el análisis espera.

Requisitos que cubre: REQ-06 (lectura de historia, ventana), REQ-18 (robustez) y RNF-04 (entrada no confiable). Origen: avisos W-04, W-09 y W-10 del [`verify-report.md` de la fase 2](../fase-2/verify-report.md).

## Alcance

### Dentro
- Una función de `core` (`fetch_commits`) que, a través del puerto `HistorySource`, pide solo los commits necesarios para la ventana. Sirve a `git` y a `gix` sin tocar sus contratos.
- `-c mailmap.file= -c mailmap.blob=` en `git`; en `gix`, leer solo el `.mailmap` del árbol de trabajo, sin seguir enlaces simbólicos.
- `--git-timeout SEGUNDOS` (por defecto 120; 0 lo desactiva) y el motivo `timed_out` en el informe.

### Fuera
- Internar rutas para reducir memoria: con la mejora 1 la memoria baja en proporción y no hace falta (se mide al final).
- Analizar clones parciales: requeriría red.
- Interrumpir a `gix` a mitad de un commit: es una biblioteca en el mismo proceso; el plazo se comprueba entre commits (limitación documentada).

## Decisiones

| Decisión | Alternativa descartada | Motivo |
|---|---|---|
| Al agotarse el tiempo, la historia queda **no disponible** (`timed_out`) | Usar los commits leídos hasta entonces | Lo leído depende de la velocidad de la máquina: dos ejecuciones darían informes distintos (rompe SC-07) y parecería una ventana normal |
| Motivo nuevo `timed_out` en el esquema, que sigue en la versión 2 | Reutilizar `repository_unusable` | Un timeout no significa que el repositorio esté mal: se puede reintentar. La versión 2 aún no se ha publicado en ninguna *release* |
| La lectura acotada vive en `core` y usa solo el puerto | Que cada adaptador implemente su propia optimización | Una sola lógica, comprobable con la fuente en memoria y con una propiedad frente al comportamiento anterior |
| Plazo en `git` con un hilo lector y `recv_timeout`, sin `Mutex` | Sondeo con `try_wait` | Sin esperas activas ni estado compartido |

## Riesgos

| Riesgo | Mitigación |
|---|---|
| La lectura acotada cambia el resultado de la ventana | Propiedad: para cualquier historia, la ventana y los commits son idénticos a los de la lectura completa; más el oráculo `git log --name-only` y la prueba diferencial |
| `--since` de `git` corta el recorrido de forma heurística con relojes desordenados (W-08) | Se documenta; la consulta pide un margen superior (conjunto que contiene el necesario) |
| El hilo lector queda bloqueado tras matar `git` | `git` no lanza procesos auxiliares (sin `diff.external`, `fsmonitor` ni `textconv`); la prueba comprueba que el proceso muere |
| Dos consultas en vez de una | La consulta de apoyo pide un solo commit; solo hay una tercera si la ventana de 12 meses tiene menos del mínimo |

## Plan de reversión

Los tres cambios son independientes. Revertir la mejora 1 es volver a pedir `max_commits + 1` sin fechas; la 2, quitar los `-c` y volver a `open_mailmap`; la 3, quitar `--git-timeout` y el motivo `timed_out`.

## Criterios de éxito

- Con la ventana `auto`, el análisis de `cargo` pasa de leer 5001 commits a leer los 12 meses (1987) y el tiempo baja en proporción, con el informe **idéntico** al anterior.
- Una configuración hostil con `mailmap.file` no cambia ningún nombre, con `git` ni con `gix`, y con un control que demuestra que sin la defensa sí lo cambia.
- Un `git` que no termina deja la historia `timed_out` en el plazo indicado, el proceso muere, y el análisis de líneas sale completo con código 0.
