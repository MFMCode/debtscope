# ADR-0005: Recorrido secuencial y análisis en paralelo con un pool propio

**Fecha**: 2026-12-09
**Estado**: Aceptado

## Contexto

El análisis de cada archivo es independiente de los demás, así que se puede repartir entre los núcleos. El requisito es que la salida sea **idéntica con cualquier número de hilos** y que el usuario pueda elegirlo con `--jobs`. Se quería además decidir con datos y no por intuición.

## Opciones consideradas

1. **Secuencial.** Lo más simple, pero desaprovecha la máquina.
2. **`rayon` con el pool global.** Poco código, pero `--jobs 1` no sería realmente secuencial ni medible.
3. **Recorrido secuencial y análisis paralelo con un `ThreadPool` propio de `rayon`.**
4. **Recorrido en paralelo** (`ignore::WalkParallel`) y análisis en paralelo. Más rápido, pero el orden de llegada deja de ser determinista y exige ordenar después.
5. **Asincronía con `tokio`.** El trabajo está dominado por el sistema de archivos y la CPU, no por esperas de red.

## Decisión

Se adopta la opción 3. El recorrido recoge y **ordena** las rutas; después `par_iter` las procesa en un pool con tantos hilos como indique `--jobs` (por defecto, el paralelismo disponible) y el resultado conserva el orden de las rutas. El informe se vuelve a ordenar al agregar.

## Justificación

Se midió con `criterion` en un Apple M1 Pro de 8 núcleos, con la caché caliente, sobre un árbol sintético de 3000 archivos y uno real de 4459:

| Árbol | Análisis completo, 1 → 8 hilos | Aceleración | Cómputo puro | Recorrido |
|---|---|---|---|---|
| Sintético | 302 → 128 ms | 2,3× | 5,3× | 30 ms |
| Real | 678 → 250 ms | 2,7× | 3,1× | 121 ms |

La lectura de archivos depende del sistema operativo y escala poco (1,9× a 3,2×). Una hipótesis de mejora, reservar el tamaño del archivo al leer, se probó y se descartó: 302 → 296 ms, dentro del ruido.

## Consecuencias

**Positivas**
- La salida es determinista por construcción y `--jobs 1` es realmente secuencial.
- La decisión está respaldada por mediciones reproducibles (`just bench`).

**Negativas**
- En el árbol real, el recorrido secuencial pesa el 48 % del tiempo con 8 hilos. Es el siguiente límite.
- Unos pocos archivos enormes desequilibran el reparto: el cómputo escala 3,1× y no 5,3×.

**Criterio de revisión.** Se reconsiderará el recorrido en paralelo si, con el número de hilos por defecto, supera el 50 % del tiempo en árboles representativos. El techo medido de esa mejora es de unos 90 ms sobre 250.

## Referencias

- `docs/bitacora.md`, sección «benchmark de `--jobs`».
- `crates/scan/benches/scan.rs` y `openspec/changes/fase-1/design.md`, sección 6.
- ADR-0001: stack y entrega.
