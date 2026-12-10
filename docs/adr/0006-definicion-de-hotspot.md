# ADR-0006: Definición de hotspot: percentiles, decaimiento y cuadrantes

**Fecha**: 2026-12-10
**Estado**: Aceptado

## Contexto

Un hotspot es un archivo que cambia mucho y es difícil de entender. Hay que convertir dos magnitudes distintas (líneas cambiadas en el tiempo y complejidad) en una clasificación que una persona entienda y pueda discutir. En la fase 2 la complejidad es aproximada (líneas de código); la fase 3 añadirá la estructural.

## Opciones consideradas

1. **Producto crudo `churn × complejidad`** (el de Tornhill). Simple, pero lo domina el archivo más grande y no tiene unidades comparables.
2. **Puntuaciones z.** Comparables, pero la distribución del churn tiene una cola larga y la media y la desviación no la describen.
3. **Rango percentil por eje, producto y cuadrantes con umbral.** Comparable, explicable y robusto frente a valores extremos.
4. **Churn sin decaimiento.** Un cambio de hace años pesaría como uno de la semana pasada.
5. **No clasificar** y listar solo el score.

## Decisión

Opción 3 con decaimiento exponencial. El churn de cada archivo es la suma de `(líneas añadidas + borradas) × 0,5^(edad / 90 días)`, con la edad medida desde el **fin de la ventana**. Se convierte a **rango percentil de rango medio** (`(menores + 0,5 × iguales) / n`) sobre todos los archivos elegibles, también los de churn 0. La complejidad se convierte igual, **dentro de su grupo** (estructural o aproximado). `score = churn_p × complejidad_p`. Con el umbral **0,90** por defecto en cada eje (cambiable con `--hotspot-threshold`) hay cuatro cuadrantes (`hotspot`, `active_simple`, `complex_stable`, `stable`) y cada archivo lleva su motivo en texto. Markdown, JSON, YAML y TOML no entran en el ranking.

## Justificación

- El rango medio queda siempre en (0, 1); un archivo sin cambios nunca supera 0,5 y por tanto nunca llega al umbral.
- **Medido en `rustc-serialize`** (último commit hace tres años): con redondeo a 6 decimales, los cambios de hace años pesaban menos de 1e-6 y casi todos los archivos empataban en churn 0. Se redondea a **9 cifras significativas**, que conserva el orden.
- **Calibración** (archivos elegibles que salen como hotspot, ventana de 12 meses):

| Umbral | `cargo` (1397) | `ripgrep` (108) | `tokio` (816) |
|---|---|---|---|
| 0,75 (valor inicial de la spec) | 19,2 % | 19,4 % | 15,1 % |
| 0,85 | 9,7 % | 9,3 % | 7,6 % |
| **0,90 (elegido)** | **6,0 %** | **7,4 %** | **3,9 %** |
| 0,95 | 2,6 % | 1,9 % | 1,3 % |

- Con 0,75, «churn alto» abarcaba casi tres de cada cuatro archivos que habían cambiado, porque el percentil incluye los archivos sin cambios: ese eje apenas filtraba.

## Consecuencias

**Positivas**
- Cada número se puede recalcular y la clasificación se explica con una frase.
- La fase 3 solo añade la variante `Structural`; el cálculo no cambia.

**Negativas**
- El 0,90 sale de tres repositorios de Rust y de la complejidad aproximada (las líneas de código correlacionan con el churn). Se **recalibrará al cerrar la fase 3**, con la complejidad cognitiva.
- En una ventana ampliada sobre un repositorio dormido, solo pesan los últimos meses antes del último commit.
- Percentil significa posición relativa: no indica si un archivo es grave en términos absolutos.

## Referencias

- `crates/core/src/{churn,hotspot}.rs` y `openspec/changes/fase-2/design.md`, secciones 6 y 7.
- `docs/bitacora.md`, «Ciclo 2 (parcial)».
- ADR-0004: el informe como contrato.
