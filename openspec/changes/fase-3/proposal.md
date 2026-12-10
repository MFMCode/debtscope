# Propuesta: fase 3, complejidad cognitiva con `tree-sitter`

## Intención

Que cada archivo de código tenga una **complejidad real**, medida sobre su estructura sintáctica, en lugar de las líneas de código que usa la fase 2 como estimación. `debtscope analyze` calculará la **complejidad cognitiva** de SonarSource por función con `tree-sitter`, la agregará por archivo, mostrará las funciones más difíciles de entender y hará que los hotspots (churn × complejidad) usen esa métrica. Donde no hay gramática, el número seguirá siendo aproximado y el informe lo dirá.

Requisitos que cubre: REQ-10, REQ-11 (apartados 1 a 3; el 2 y el 4 ya están a medias desde la fase 2) y REQ-12 (deseable) de [`docs/spec.md`](../../../docs/spec.md), además de REQ-04 (el esquema crece) y RNF-04 (entrada no confiable: los analizadores reciben código hostil).

La métrica y sus reglas son las de *Cognitive Complexity: a new way of measuring understandability* (SonarSource, versión 1.7 de 2023). La especificación del cambio ([`spec.md`](spec.md)) fija los totales publicados como oráculo.

## Evidencia previa (comprobada antes de escribir esta propuesta)

Un programa de prueba, ya descartado, compiló las seis gramáticas a la vez en este equipo (macOS, Apple M1 Pro) y parseó una muestra de cada una:

| Crate | Versión | Licencia | ABI |
|---|---|---|---|
| `tree-sitter` | 0.27.2 | MIT | — |
| `tree-sitter-rust` | 0.24.2 | MIT | 15 |
| `tree-sitter-python` | 0.25.0 | MIT | 15 |
| `tree-sitter-typescript` (TypeScript y TSX) | 0.23.2 | MIT | 14 |
| `tree-sitter-javascript` | 0.25.0 | MIT | 15 |
| `tree-sitter-java` | 0.23.5 | MIT | 14 |
| `tree-sitter-kotlin-ng` | 1.1.0 | MIT | 14 |
| `tree-sitter-swift` | 0.7.4 | MIT | 15 |

Las seis compilan juntas en unos 12 s (28 s de CPU) y todas aceptan su muestra sin errores. El binario pasa de 2,3 MB a 13,4 MB con las seis. Quedan por medir, en el diseño, el peso de cada una por separado (decisión 14 de la spec) y su compilación en Windows con la CI.

## Alcance

### Dentro
- Crate nuevo `debtscope-structure`: motor de complejidad cognitiva **dirigido por una tabla de datos por lenguaje** (REQ-10.2), con una *feature* de Cargo por gramática, todas activas por defecto (REQ-10.3).
- **Hito 3.1:** Rust, Python y TypeScript/JavaScript (TS, TSX, JS y JSX).
- **Hito 3.2:** Java, Kotlin y Swift **como filas de la tabla, sin tocar el motor**.
- Tipos nuevos en `core` (`FileComplexity`, `FunctionComplexity`) e integración en `scan` (cálculo por archivo, en paralelo, puro).
- Complejidad por archivo como suma de sus funciones, con la peor función (REQ-10.4); archivos con errores de sintaxis como parciales (REQ-10.5); `Structural` o `Approximate` con su motivo (REQ-11.1).
- El informe marca cada archivo y resume el porcentaje de archivos con análisis estructural (REQ-11.3); las funciones más complejas del repositorio; salida en JSON (esquema versión 3) y en terminal.
- Los hotspots pasan a usar `Structural(total)` donde existe (el cálculo no cambia: la fase 2 ya agrupa por variante).
- **Hito 3.3 (deseable, REQ-12):** longitud y anidamiento máximo por función, sin influir en el score.
- Recalibración del umbral de hotspot con la complejidad cognitiva (compromiso del ADR-0006).

### Fuera
- Recursión (directa e indirecta; ver D-01), excepciones del Apéndice A del documento de SonarSource (funciones «declarativas» de JavaScript y decoradores de Python) y cualquier análisis entre archivos: ver «Diferencias conocidas».
- Complejidad ciclomática (REQ-12 la deja para después de longitud y anidamiento).
- Hotspots por función (exige `git log -L`; trabajo futuro de la spec).
- Excluir el código de pruebas de la complejidad.
- Análisis de lenguajes incrustados (bloques de código en Markdown, `<script>` en HTML).
- Dependencias, secretos e higiene (fase 4) e informe HTML (fase 5).

## Decisiones de alcance

| # | Decisión | Alternativa descartada | Motivo |
|---|---|---|---|
| 1 | **Unidad = función de nivel superior.** Las funciones anidadas y las expresiones lambda cuentan dentro de la que las contiene y suben el nivel de anidamiento, como en el documento de SonarSource. El código fuera de cualquier función es la unidad `<module>` | Una unidad por cada función anidada | Es la definición publicada y la que reproducen los ejemplos del oráculo |
| 2 | **Sin recursión, de ninguna clase** | Detectar la recursión directa de funciones sueltas y de métodos con `self` o `this` | La recursión directa de una función suelta es fácil, pero en los métodos exige saber de qué tipo es el receptor (`self.items.len()` delega y `self.left.visit()` recorre un árbol, y son sintácticamente iguales); la indirecta exige un grafo de llamadas entre archivos. Una versión parcial detectaría unos casos y no otros, con resultados difíciles de explicar (RNF-06). Se documenta como diferencia conocida (D-01) y como trabajo futuro |
| 3 | **Sin las excepciones del Apéndice A** | Implementarlas | Son lógica específica de un lenguaje y el motor no la admite (REQ-10.2). Se documentan (D-02) |
| 4 | **Los archivos con errores de sintaxis siguen siendo `Structural` con `partial: true`** | Pasarlos a `Approximate` | `tree-sitter` recupera la mayor parte de la estructura; se cuenta lo que se entiende y se avisa. Solo si el análisis agota el tiempo el archivo pasa a `Approximate` |
| 5 | **Un archivo `Approximate` dice por qué** (`no_grammar`, `feature_disabled`, `timeout`) | Solo la etiqueta | RNF-06: cada número indica su origen |
| 6 | **Esquema JSON versión 3** | Mantener la 2 con campos opcionales | ADR-0004: todo cambio de forma sube la versión. Nada de lo anterior se ha publicado como *release* |
| 7 | **El código de pruebas se cuenta** (incluidos los módulos `#[cfg(test)]` de Rust) | Excluirlo | Excluirlo exige reconocer pruebas por lenguaje, que es lógica fuera de la tabla. Se mide su efecto en la verificación y se documenta (D-03) |
| 8 | **Los operadores de coalescencia nula y de propagación de errores no cuentan** (`??`, `?.`, `?` de Rust, `?:` de Kotlin, `??` de Swift) | Contarlos | Lo dice el documento: son *shorthand* |
| 9 | **`let … else` de Rust y `guard` de Swift cuentan como un `if`** | Ignorarlos | Son bifurcaciones del flujo, y la tabla las trata como tales sin lógica especial |
| 10 | **El código dentro de macros de Rust no se inspecciona** | Reinterpretar las macros | `tree-sitter` solo ve *tokens*. Se documenta (D-04) |
| 11 | **Un límite de tiempo por archivo de 5 s** y recorrido **iterativo** (sin recursión) | Recorrido recursivo | Código hostil con anidamiento extremo no debe desbordar la pila ni colgar el análisis |

## Diferencias conocidas con SonarSource (se publican en el informe de verificación)

- **D-01.** Sin recursión: una función recursiva, directa o indirecta, puntúa menos que con SonarSource (+1 por función del ciclo). No se detecta ni siquiera la directa, para que el comportamiento sea uniforme en todos los lenguajes. Decisión del autor.
- **D-02.** Sin las excepciones del Apéndice A: una función de JavaScript que solo declara otras y un decorador de Python puntúan más.
- **D-03.** El código de pruebas cuenta: en Rust, los módulos de pruebas del mismo archivo elevan la complejidad del archivo.
- **D-04.** Macros de Rust: la lógica que solo existe dentro de una macro no se cuenta.

Los escenarios de aceptación evitan estos casos o los fijan explícitamente.

## Enfoque

1. **Tipos en `core`** (sin dependencias nuevas): `FileComplexity`, `FunctionComplexity` y el motivo de aproximación. `Complexity` y `score_files` no cambian.
2. **Motor en `debtscope-structure`:** recorre el árbol con un cursor (sin recursión) y aplica la tabla del lenguaje. La tabla describe, por *nombre de nodo*: qué es una función, qué incrementa (estructural, híbrido, fundamental), qué sube el anidamiento y qué operadores lógicos forman secuencias. Una prueba comprueba que cada nombre de la tabla existe en su gramática, para que una actualización de gramática que renombre un nodo falle en lugar de puntuar mal.
3. **Integración en `scan`:** `process_file` ya lee el texto; llama al motor cuando hay gramática y guarda la complejidad en `FileOutcome::Analyzed`. Sigue siendo una función pura por archivo.
4. **Informe y salidas:** `FileMetrics` gana la complejidad; `Report` gana el resumen y las funciones principales; `build_history` lee la complejidad del archivo en lugar de sus líneas.
5. **Todo con TDD**, tarea a tarea, con el corpus de ejemplos publicados reescritos en cada lenguaje, mutación por módulo y propiedades.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Una gramática no compila o cambia sus nombres de nodo | Las seis compilan hoy; versiones fijadas; prueba que valida cada nombre de la tabla contra la gramática; Kotlin es el primero del orden de recorte |
| Compilación en Windows o macOS limpios (compilador de C) | La CI ya cubre los tres sistemas; el README indica las herramientas de Xcode; una tarea inicial compila las seis en CI antes de escribir el motor |
| Tamaño del binario (2,3 → 13,4 MB con las seis) | *Feature* por gramática; se mide cada una en el diseño y se registra en un ADR |
| Código hostil: anidamiento extremo, archivos enormes, parseo lento | Recorrido iterativo, límite de tamaño de la fase 1 (1 MiB), límite de tiempo de 5 s con retroceso a `Approximate`, y escenarios de prueba con 1 MiB de `(` y 20 000 `if` anidados |
| Puntuar mal algún lenguaje sin darse cuenta | Los totales publicados como oráculo en cada lenguaje; propiedades (monotonía, el orden de entrada no importa); comparación informativa con otra herramienta si es viable (`rust-code-analysis`) |
| El esquema 3 rompe lo anterior | Esquema y pruebas de deformación actualizados a la vez; ADR |
| Hotspots distintos tras el cambio | Se esperan; se registran antes y después sobre `ripgrep`, `tokio` y `cargo`, y se recalibra el umbral |
| Derechos de autor de los ejemplos de SonarSource | Los escenarios reescriben cada ejemplo con otro código y la misma estructura de control, y citan solo los totales |

## Hitos y criterio de salida

- **3.1 Núcleo y tres lenguajes:** los ejemplos publicados dan sus totales en Rust, Python y TypeScript/JavaScript; hotspots con complejidad estructural; esquema 3 y terminal; sin pánicos con entrada hostil; resultado idéntico con cualquier número de hilos.
- **3.2 Tres lenguajes más sin tocar el motor:** Java, Kotlin y Swift añadidos solo con filas de tabla y su corpus; el diff del motor es **cero líneas**; los totales publicados de Java dan lo mismo.
- **3.3 Cierre:** métricas extra (si hay tiempo), ADR con el tamaño del binario y el tiempo de compilación de cada gramática, recalibración del umbral, `verify-report.md` con la matriz requisito → prueba y la CI en verde en los tres sistemas.

Orden de recorte dentro de la fase, de primero a último: métricas extra (3.3), Kotlin, Swift, Java.

## Plan de reversión

La fase añade un crate (`structure`), tipos y campos opcionales en `core`, la integración en `scan` y los bloques del informe. Revertir es quitar el crate y esos campos y volver a `schema_version` 2; los hotspots vuelven solos a la complejidad aproximada, porque la fase 2 ya la calcula como respaldo.

## Criterios de éxito

Los de la sección 11 de la spec para la fase 3:
- Coincide con los ejemplos de SonarSource.
- Java, Kotlin y Swift se añaden sin tocar el motor.
- El hotspot usa la nueva métrica.
- Hay un ADR con el tamaño del binario y el tiempo de compilación de cada gramática.
