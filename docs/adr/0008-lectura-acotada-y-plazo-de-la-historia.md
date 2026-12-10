# ADR-0008: Lectura acotada de la historia y plazo de lectura

**Fecha**: 2026-12-10
**Estado**: Aceptado. Complementa el ADR-0007 (acceso a Git), que no se modifica.

## Contexto

El ADR-0007 dejó `git` como adaptador por defecto. La revisión de la fase 2 dejó tres problemas: se pedían 5001 commits aunque la ventana de 12 meses usara muchos menos (más del 90 % del tiempo es `git`), la configuración de un repositorio no confiable podía hacer leer un archivo cualquiera del equipo (`mailmap.file`) y nada limitaba el tiempo de `git`.

## Opciones consideradas

- **Al agotarse el tiempo:** (1) historia «no disponible» con el motivo `timed_out`, descartando lo leído; (2) usar los commits leídos hasta entonces; (3) sin límite.
- **Dónde acotar la lectura:** (1) en cada adaptador; (2) en `core`, a través del puerto `HistorySource`; (3) no acotarla.

## Decisión

- **Plazo:** opción 1, con `--git-timeout SEGUNDOS` (120 por defecto; 0 lo desactiva). Con `git` se mata el proceso; `gix`, que es una biblioteca en el mismo proceso, comprueba el plazo entre commits.
- **Lectura:** opción 2. `core::fetch_commits` pide un commit de apoyo, después los de los 12 meses anteriores y, solo si hay menos del mínimo, los más recientes sin límite de fecha.
- **`mailmap`:** solo vale el `.mailmap` del árbol de trabajo (`git` con `-c mailmap.file= -c mailmap.blob=`; `gix` lo lee sin seguir enlaces simbólicos).

## Justificación

- **Descartar lo leído:** lo que llega antes del plazo depende de la velocidad de la máquina. El mismo repositorio daría informes distintos (rompe SC-07) y una ventana cortada parecería una normal. Para un resultado parcial y reproducible ya existen `--max-commits` y `--since`.
- **En `core`:** una sola lógica sirve a los dos adaptadores y se prueba con una propiedad: con cualquier historia, mínimo, máximo y ventana, `select_window` elige lo mismo con la lectura acotada y con la completa (5000 casos, con relojes desordenados y empates).
- **Medido** (M1 Pro, 5 ejecuciones, informe idéntico byte a byte):

| Repositorio | Antes | Después |
|---|---|---|
| `ripgrep` | 0,57 s · 89 MB | **0,11 s · 25 MB** |
| `tokio` | 1,38 s · 148 MB | **0,27 s · 40 MB** |
| `cargo` | 2,80 s · 185 MB | **1,39 s · 155 MB** |

De 36 combinaciones de opciones en tres repositorios, 34 salen idénticas con el binario anterior y con el nuevo (`git` y `gix`). Las otras 2: con `--until` sin `--since` y sin commits en los 12 meses anteriores, antes salía una historia «disponible» con 0 commits y ahora `no_commits`, como cualquier otro intervalo vacío.

## Consecuencias

**Positivas**
- Hasta cinco veces menos tiempo; el análisis ya no espera a `git` indefinidamente; el repositorio analizado no puede señalar archivos del equipo por `mailmap`.

**Negativas**
- Un plazo vencido da un informe sin historia, no reproducible en una máquina más lenta.
- `gix` no se puede interrumpir: un commit enorme puede superar el plazo.
- En `cargo` la memoria apenas baja, porque la domina el proceso `git`; internar rutas no ayudaría y se descarta.
- Con `--since`, `git` corta el recorrido de forma heurística si los relojes están desordenados (W-08), ahora también en la ventana automática.
- Con `gix`, un `.mailmap` de más de 4 MiB se ignora.

## Referencias

- `crates/core/src/fetch.rs`, `crates/history/` y `openspec/changes/fase-2-mejoras/`.
- `docs/bitacora.md`, «Mejoras de la lectura de historia».
- ADR-0007: acceso a Git.
