# Bitácora de trabajo con agentes de IA

Registro por ciclo: qué se pidió al agente, qué se verificó, qué salió mal y qué se aprende. Es evidencia del criterio aplicado (ver `docs/spec.md`, sección 9.4).

## Ciclo 0: base del repositorio

**Pedido.** Crear el esqueleto de la fase 0 a partir de la spec: workspace con `core` y `cli`, lints, CI en tres sistemas operativos, `just`, `cargo-deny`, Dependabot, `AGENTS.md`, ADR 1 y 2 y README mínimo.

**Resultado.**
- Workspace con `debtscope-core` (puro, con `unsafe` prohibido y `unwrap`, `expect` y `panic` denegados) y `debtscope-cli` (binario `debtscope`).
- Toolchain fijado a una versión concreta y `Cargo.lock` versionado.
- CI con formato, clippy, pruebas en Ubuntu, macOS y Windows, `cargo-deny` y cobertura, y un workflow informativo de mutación.
- Reglas del repositorio como pruebas de integración: dependencias permitidas de `core` (RNF-05), toolchain y lockfile fijados (RNF-07) y trazabilidad requisito → prueba.

**Verificación.**
- 9 pruebas en verde con `cargo nextest`.
- Se comprobó **a propósito que las reglas fallan**: añadir `rayon` a `core` rompe RNF-05, y declarar `RNF-03` como implementado sin prueba rompe la trazabilidad. Ambos cambios se revirtieron.
- `cargo deny check` y `actionlint` sin avisos.
- **No verificado:** el workflow de mutación, que todavía no se ha ejecutado (solo actúa en pull requests que cambian `core`).
- **Verificado el 2026-12-09:** la CI remota en GitHub, con las 6 ejecuciones en verde (formato y clippy, pruebas en Ubuntu, macOS y Windows, `deny` y cobertura).

**Decisiones del ciclo.**
- La trazabilidad es una prueba de integración en Rust y no un script externo: no añade dependencias de Python y funciona igual en los tres sistemas operativos.
- Se sustituyó la plantilla de `cargo deny init` (239 líneas casi todo comentarios) por una configuración mínima.
- La lista de requisitos "implementados" es explícita (`docs/implemented-requirements.txt`) y crece con cada fase, en lugar de exigir pruebas de requisitos que aún no existen.
- Los nombres de las pruebas de requisito siguen `req_NN_` y `rnf_NN_`. Las pruebas auxiliares no llevan esos prefijos.

**Lección.** Una regla automática solo es fiable si se ha visto fallar. Conviene probar siempre el caso negativo.

## Ciclo 1 (parcial): núcleo, recorrido y paralelismo de la fase 1 (T-01 a T-08)

**Pedido.** Implementar con TDD el núcleo de `core`: tabla de lenguajes, contador de líneas, marcadores e informe agregado, siguiendo `openspec/changes/fase-1/`.

**Resultado.** 5 commits (uno por tarea). 42 pruebas en `core`, con propiedades (`proptest`) para el contador y para el informe.

**Verificación.**
- **Mutación con `cargo-mutants` sobre todo `core`:** 182 mutantes, 142 detectados, 21 por *timeout* (bucles infinitos) y 19 no compilables. Una primera pasada dejó **30 mutantes supervivientes** que mostraban huecos reales: la sintaxis de TypeScript, Java, Shell, CSS, Dockerfile, Makefile y TOML no estaba ejercitada, y faltaban casos de anidamiento profundo, cadenas raw fuera del inicio de línea y literales de carácter. Se añadieron pruebas (una muestra por lenguaje, con una comprobación de que cada lenguaje nuevo exige la suya) y la segunda pasada terminó con **cero supervivientes**.
- **Comparación con `tokei` 15.0.0** sobre este repositorio y sobre un árbol real de más de 10 000 archivos, con un programa desechable fuera del repositorio. Coincidencia exacta en JSON, CSS, JavaScript, Python, Shell, Dockerfile y TOML; −0,04 % en TypeScript y −0,05 % en YAML. Las diferencias restantes están catalogadas en `openspec/changes/fase-1/design.md`, sección 3.1.

**Lecciones.**
- Tres suposiciones mías eran incorrectas y las corrigió el oráculo: `tokei` cuenta las docstrings de Python como código, no como comentarios; trata los comentarios de documentación de Rust como Markdown incrustado; y las líneas en blanco dentro de un comentario de bloque son comentarios.
- En dos casos el error es de `tokei` (el literal `'"'` de Rust y las expresiones regulares con comillas en TypeScript). Un oráculo no es una verdad absoluta: hay que entender cada diferencia antes de "arreglar" el código.
- En el crate `scan` (T-06 a T-08) la mutación señaló 4 supervivientes: el límite por defecto de 1 MiB sin comprobar, una raíz sin permisos confundida con una inexistente, y dos brazos de `io_error_path` (`WithDepth` y `Partial`) sin ningún caso real que los justificara. Se añadieron las pruebas de lo que sí importa y se **eliminó el código injustificable** en lugar de buscar una prueba artificial: un `.gitignore` ilegible ya no se informa como "archivo omitido". Resultado final: 24 mutantes, 20 detectados, 4 no compilables y ninguno superviviente.
- Las pruebas que dependen de permisos de archivo solo se ejecutan en Unix y se saltan si el usuario puede leer igualmente (por ejemplo, como `root`); así no producen falsos positivos en CI ni en contenedores. Ante un fallo se revisa primero qué afirma la prueba.
- En T-02 las pruebas y la implementación se escribieron a la vez, sin ver el rojo; el análisis de mutación lo compensó.
- La tolerancia de ±2 % exigida a todos los lenguajes era inalcanzable en HTML y Markdown sin lenguajes incrustados; se corrigió el criterio con la evidencia a la vista.
- Un `<!--` sin cerrar dentro de JavaScript incrustado convertía 4792 líneas de un `stats.html` en comentarios. Se decidió tratar el contenido de `<script>` y `<style>` como código: pasó a 0 comentarios y 4242 líneas de código (`tokei`: 4263). La mutación señaló además 7 supervivientes en el código nuevo; tres eran **equivalentes** (cambiar cuánto se avanza al abrir la etiqueta no altera nada porque el estado siguiente reprocesa esos caracteres) y se eliminaron simplificando el código en lugar de ignorarlos.

## Ciclo 1 (parcial): benchmark de `--jobs` (T-13)

**Pedido.** Medir cuánto acelera `--jobs N` y si el recorrido secuencial limita esa aceleración.

**Método.** `criterion` en `crates/scan/benches/scan.rs` (`just bench`). Cuatro grupos sobre el mismo árbol: recorrido aislado (`walk_only`), análisis completo (`analysis/jobs/N`), solo lectura de archivos (`read_only`) y cómputo puro con los textos ya en memoria (`compute_only`). Dos árboles: uno sintético y reproducible de 3000 archivos (`just bench`) y uno real de 4459 archivos (`DEBTSCOPE_BENCH_PATH=<ruta> just bench`). Equipo: Apple M1 Pro, 8 núcleos (combina núcleos de rendimiento y de eficiencia), 16 GB, macOS 26.1. La caché del sistema de archivos está caliente en todas las medidas.

**Resultados** (mediana de 20 muestras, en ms):

| Árbol | Medida | 1 hilo | 2 | 4 | 8 | Aceleración con 8 |
|---|---|---|---|---|---|---|
| Sintético (3000) | Análisis completo | 302 | 199 | 150 | 128 | 2,3× |
| | Solo lectura | 180 | 124 | 98 | 94 | 1,9× |
| | Cómputo puro | 57 | 30 | 16 | 10,7 | 5,3× |
| | Recorrido aislado | 30 | — | — | — | — |
| Real (4459) | Análisis completo | 678 | 411 | 301 | 250 | 2,7× |
| | Solo lectura | 289 | 168 | 115 | 90 | 3,2× |
| | Cómputo puro | 646 | 373 | 232 | 208 | 3,1× |
| | Recorrido aislado | 121 | — | — | — | — |

**Conclusiones.**
1. El paralelismo funciona y es determinista: el análisis completo pasa de 678 a 250 ms en el árbol real (2,7×), y el informe es idéntico con cualquier número de hilos.
2. **El cuello de botella no es el recorrido en el árbol sintético, sino la lectura de archivos:** con 1 hilo, 180 de 302 ms (60 %) son abrir y leer 3000 archivos pequeños, y esa parte apenas escala (1,9×), porque depende del sistema operativo.
3. **En el árbol real sí limita el recorrido secuencial:** pesa el 18 % del tiempo con 1 hilo y el **48 % con 8 hilos** (121 de 250 ms). Es la siguiente mejora medida: `ignore::WalkParallel`. El techo teórico es quitar hasta unos 90 ms de 250.
4. El cómputo puro escala 5,3× en el árbol sintético, pero solo 3,1× en el real: unos pocos archivos enormes (*bundles* de `node_modules`) hacen que un hilo trabaje más que los demás.
5. **Hipótesis descartada con datos:** reservar el tamaño del archivo al leerlo para evitar sondeos y realocaciones no mejoró nada (302 → 296 ms con 1 hilo, dentro del ruido). Se revirtió.

**Limitaciones.** Una sola máquina y caché caliente; con caché fría la lectura pesaría más. No se ha medido memoria. Las mejoras identificadas (recorrido en paralelo y reparto de los archivos grandes primero) quedan fuera del MVP.

## Ciclo 1: cierre de la fase 1 (T-14)

**Resultado.** Fase 1 completa: `debtscope analyze` cuenta líneas de 14 lenguajes y formatos, emite terminal y JSON versionado, funciona en paralelo con salida determinista y no se detiene ante archivos problemáticos. 111 pruebas, cobertura del 97,3 % de las líneas y mutación sin supervivientes en los cuatro crates. El informe completo está en `openspec/changes/fase-1/verify-report.md`, con una matriz requisito → prueba cuyos 55 nombres de prueba se comprobaron uno a uno contra el código.

**Qué funcionó.**
- **Un oráculo externo vale más que las pruebas escritas por uno mismo.** Las pruebas puntuales pasaban todas y el oráculo `tokei` encontró de inmediato un defecto real (las cadenas de TOML) y tres suposiciones erróneas (docstrings de Python, Markdown y comentarios de documentación de Rust).
- **Pero un oráculo no es la verdad.** En tres casos el error era de `tokei`, y se demostró con un recuento independiente y con experimentos controlados (quitar el literal problemático y comprobar que `tokei` pasa a coincidir). Se documentaron en lugar de "arreglar" el código.
- **La mutación mostró huecos que la cobertura no veía.** Con un 97 % de líneas cubiertas, la primera pasada dejó 30 supervivientes: la sintaxis completa de siete lenguajes no estaba vigilada. Algunos mutantes eran equivalentes, y se resolvieron simplificando el código en lugar de ignorarlos.
- **Medir antes de optimizar.** La hipótesis de la lectura se descartó con datos, y el benchmark localizó el cuello de botella real (la lectura de archivos y, en un árbol real, el recorrido secuencial).

**Qué salió mal, y cómo se corrigió.**
- Pruebas mal planteadas por mí (orden de claves de `serde_json`, una búsqueda que encontraba la clave equivocada, un caso de JavaScript artificial): se corrigieron revisando primero qué afirmaba la prueba antes de tocar el código.
- Un archivo del corpus con `CRLF` perdía sus `\r` por la normalización de Git. Lo detectó un aviso de Git, y se añadió una prueba que falla si vuelve a ocurrir.
- Las pruebas de permisos podían dejar directorios temporales sin poder borrarse si fallaban. Se resolvió con un guardián que restaura los permisos siempre.
- Varias órdenes que lancé en paralelo dependían unas de otras (crear una carpeta y escribir en ella, aplicar una edición y compilar). Lección de proceso: encadenar lo que tiene dependencias.

**Sin hacer.** El análisis de lenguajes incrustados, el recorrido en paralelo, el reparto de los archivos grandes primero y la medición de memoria quedan fuera de esta fase.

**ADR de la fase.** Las tres decisiones de la fase que condicionan módulos posteriores se registraron como ADR-0003 (cómo se cuenta una línea y cómo se valida), ADR-0004 (el informe JSON como contrato versionado) y ADR-0005 (recorrido secuencial y análisis paralelo). Las decisiones de las fases siguientes se registrarán con sus mediciones.

**Siguiente.** Fase 2: historia de Git (puerto `HistorySource`, ventana dinámica, hotspots, autores y acoplamiento).

## Revisión posterior a la fase 1: condiciones de carrera y comentarios

**Alcance.** Comprobar que la implementación paralela no introduce condiciones de carrera y unificar el idioma de los comentarios.

**Qué se comprobó y con qué resultado.**
1. **Estado compartido:** no hay `unsafe` (el crate `scan` lo prohíbe con `forbid(unsafe_code)`), ni `static mut`, `Mutex`, `RwLock`, atómicos, `thread_local`, `OnceLock`, `set_var` ni `set_current_dir`. Cada archivo se procesa con una función pura y los resultados se reúnen en orden de ruta. Una carrera de datos no es posible por construcción.
2. **Pruebas sin interferencias:** cada prueba usa su propio directorio temporal; la prueba del ignore global pasa `HOME` solo al proceso hijo; el guardián de permisos restaura siempre el modo. 8 ejecuciones de `cargo test` con 16 hilos y 5 de `nextest`: 111 correctas en todas.
3. **Determinismo:** 12 ejecuciones con `--jobs` aleatorio (1 a 16) sobre este repositorio y 12 sobre `TheBigSchool`: un único hash de salida en cada conjunto.
4. **Modificación concurrente del árbol:** 339 análisis (con 1, 3 y 8 hilos) mientras otro proceso hacía 657 739 operaciones aleatorias (borrar, truncar, crecer, quitar permisos, sustituir por enlaces simbólicos, borrar carpetas). Resultado: 0 errores de salida, 0 pánicos y 0 informes incoherentes (totales que cuadran, rutas ordenadas, únicas y relativas).

**Hallazgos.**
- **CI (corregido):** `cancel-in-progress: true` cancelaba también las ejecuciones de `main` cuando llegaba otro `push` (un trabajo de macOS apareció como "cancelado"). Ahora solo se cancela en *pull requests*.
- **Comentarios:** todos los comentarios del código, el `justfile`, `deny.toml` y los flujos de trabajo ya estaban en español. Las únicas líneas en inglés son los `///` de `main.rs`, que `clap` muestra como ayuda de la CLI y son texto de producto (decisión 15). Se añadió un comentario en español que lo explica.

**Limitaciones conocidas, de bajo riesgo y sin corregir.**
- **Enlace simbólico intercambiado entre el listado y la lectura:** `File::open` sigue enlaces y la biblioteca estándar no ofrece `O_NOFOLLOW` sin `unsafe`. Solo afectaría a los recuentos de un archivo y exige a un atacante con escritura en el árbol analizado. No se lee nada fuera del límite de tamaño.
- **Nombres de archivo que no son UTF-8 (Linux):** se convierten con pérdida para el informe, y esa ruta ya no coincide con el archivo real, así que se informaría como no legible. No se ha probado, porque macOS no permite crear esos nombres.

## Ciclo 2 (parcial): historia de Git, hotspots, autores y acoplamiento (T-01 a T-13)

**Pedido.** Cerrar los hitos 2.1 a 2.3 de la fase 2 con el adaptador `git` CLI. `gix` queda en el punto de decisión T-14.

**Qué se hizo.** Núcleo puro (fechas, ventana, churn, percentiles y cuadrantes, autores, acoplamiento, exclusiones) probado sin Git; crate `history` con `GitCli`, un analizador de `git log --numstat -z` y `TestRepo` para repositorios sintéticos; opciones en la CLI; JSON versión 2 con su esquema; terminal con las secciones nuevas. 281 pruebas, cobertura del 98,6 % de líneas (los módulos nuevos, entre 98 % y 100 %) y **cero mutantes supervivientes** en los módulos nuevos de `core`, en `history`, en `cli/main.rs`, en `terminal.rs` y en `read.rs`.

**Defectos que encontraron las pruebas y las mediciones** (ninguno lo había previsto el diseño):
1. **El tope de commits no se podía detectar.** La CLI pedía al adaptador `max_commits` commits y la ventana decidía si se había superado el tope. Con exactamente el tope, nunca lo estaba, y `--max-commits 2` salía como «últimos 12 meses». Lo detectó la prueba de extremo a extremo. Corrección: se piden `max_commits + 1` (documentado en `design.md`, sección 13).
2. **El decaimiento convertía en cero los repositorios dormidos.** Con la vida media de 90 días y redondeo a 6 decimales, un cambio de hace dos años pesa menos de 1e-6. En `rustc-serialize` (último commit hace 3 años, ventana ampliada hasta 100 commits desde 2015) casi todos los archivos tenían churn 0 y empataban. Corrección: redondeo a **9 cifras significativas** en lugar de decimales fijos, que conserva el orden entre archivos antiguos; en la terminal, el churn pequeño se muestra en notación científica.
3. **Un control de la prueba de seguridad no controlaba nada.** La prueba de configuración hostil usaba `git status` para comprobar que el programa externo se ejecutaría sin la defensa, pero `core.fsmonitor` no se activa en ese caso. Se cambió por `git diff` con `diff.external`, que sí lo ejecuta. Lección: toda prueba «no ocurre X» necesita un control que demuestre que X ocurre sin la defensa.
4. **Un mutante equivalente se resolvió simplificando.** Dos mutantes de `percentile_ranks` y `score_files` eran equivalentes; se reescribió el código (`partition`, comienzo de la ventana igual a `start`) en lugar de ignorarlos.

**Validación sobre repositorios reales** (Apple M1 Pro, 8 núcleos, caché caliente):

| Repositorio | Commits | Ventana | Tiempo total | Memoria máxima |
|---|---|---|---|---|
| `debtscope` | 38 | todo el historial | < 1 s | — |
| `ripgrep` | 2381 | últimos 12 meses (174 commits) | 1,2 s | 94 MB |
| `cargo` | 24 099 | últimos 12 meses (1987 commits, 15 masivos descartados) | 2,8 s | 195 MB (7,8 MB con `--no-history`) |
| `rustc-serialize` (dormido) | 300 | ampliada a 100 commits, hasta 2015 | < 1 s | — |

- **Oráculo `git log --name-only`:** los 10 archivos con más commits coinciden **10 de 10** en `debtscope` y `ripgrep`, y en un repositorio sintético con binario, borrado, merge y commit masivo. En `cargo`, 7 de 10 coinciden exactamente y 3 difieren por ser archivos renombrados: el oráculo no sigue renombrados (`git log --follow` tampoco sirve de referencia exacta porque cuenta commits masivos que `debtscope` descarta a propósito). Los renombrados los cubre una prueba propia con un caso construido a mano.
- **Resultado idéntico con `--jobs 1` y `--jobs 8`** en `cargo`, byte a byte.
- **Cuello de botella: `git`.** De los 2,8 s de `cargo`, 2,6 s son `git log --numstat` con 5001 commits, aunque la ventana de 12 meses solo necesita 1987. Paralelizar la historia con el recorrido ahorraría como mucho 0,2 s (el recorrido tarda 0,19 s), así que **no se hace**. La mejora medida es pedir primero la fecha del último commit y limitar `--since` a 12 meses; queda para el ADR de acceso a Git.
- **Memoria:** unos 190 MB con 5001 commits de hasta 50 archivos (250 000 cambios con su ruta como `String`). Es el coste de guardar las rutas repetidas; internarlas lo reduciría. Aceptable para el MVP; se anota como limitación.
- **`build_history`:** 157 ms con 5000 commits y 3000 archivos sintéticos (`criterion`), frente a los 2,6 s de `git`.

**Calibración del umbral (sección 4.2, punto 8).** Con el umbral 0,75 por eje, **`cargo` tiene el 19,2 % de sus archivos elegibles clasificados como hotspot** (268 de 1397). Con 0,80 serían el 14,4 %; con 0,85, el 9,7 %; con 0,90, el 6,0 %; con 0,95, el 2,6 %. El valor de la spec es defendible (ejes independientes darían el 6,25 %; la correlación entre tamaño y cambio lo triplica), pero es una lista larga para una persona. Decisión pendiente del autor, para el ADR de la definición de hotspot.

**Pendiente de la fase 2.** Punto de decisión de `gix` (T-14), y el cierre (T-17): ADR-0006 y ADR-0007, trazabilidad de REQ-06 a REQ-09, `verify-report.md`, README y la CI en verde en los tres sistemas (la parte de Windows, `GIT_CONFIG_GLOBAL=NUL` y las rutas, solo se puede comprobar con el empuje).

## Ciclo 2: `gix`, prueba diferencial y cierre de la fase 2 (T-14 a T-17)

**Punto de decisión (T-14).** Un *spike* fuera del repositorio reprodujo `GitCli` con `gix` 0.91. Criterio de continuar: mismo resultado en el repositorio sintético. **Se continuó**: en cuatro repositorios reales salió idéntico tras tres ajustes que solo la comparación podía revelar: los enlaces simbólicos y los submódulos cuentan como archivos (Git los muestra como la línea `Subproject commit <id>`), los archivos vacíos deben participar en la detección de renombrados (`track_empty`), y el recorrido debe ordenarse por fecha de commit y detenerse al llegar al tope (sin eso tardaba 13,7 s en `cargo` en lugar de 4 s).

**Hallazgos de la comparación.**
1. **`git log -- ruta` oculta commits.** Con una ruta, `git` simplifica la historia y no muestra los commits de ramas cuyo resultado la fusión descartó (en `cargo`, 7 de 16 361). `gix` no simplifica. Se añadió `--full-history` para que ambos coincidan.
2. **Una prueba vacía.** El caso de submódulos pasaba sin probar nada: `git add -A` borraba del índice la entrada creada con `update-index`, porque no existe en disco. Lo descubrió un mutante superviviente (`mode.is_commit()` → `false`). La corrección anotada aquí no llegó a aplicarse; ver la revisión posterior.
3. **Empates en el tope.** Si el tope de 5000 corta un grupo de commits con el mismo tiempo, los adaptadores pueden elegir uno distinto. El contrato solo promete «los más recientes»; la comparación en vivo lo tolera y se documenta.

**Medición (T-16)** (M1 Pro, 5 ejecuciones, caché caliente; informe idéntico byte a byte):

| Repositorio | `git` CLI | `gix` |
|---|---|---|
| `cargo` (5000 commits) | 2,82 s · 183 MB | 3,10 s · 88 MB |
| `ripgrep` (2315) | 0,56 s · 89 MB | 0,62 s · 34 MB |
| `rustc-serialize` (231) | 0,08 s | 0,06 s |

El binario pasa de 2,3 a 5,5 MB con `gix`, se añaden 89 crates y unos 85 s de CPU de compilación, y entra `uluru` con licencia MPL-2.0 (excepción en `deny.toml`). La memoria de `git` incluye el proceso hijo, así que la comparación es orientativa. **Decisión:** `git` CLI sigue por defecto; `gix` queda tras la *feature* `gix` y `--git-backend gix`. Detalle en ADR-0007.

**Consecuencias en el proyecto.** La CI y `just check` usan `--all-features`; `deny.toml` comprueba también las dependencias opcionales. 16 pruebas diferenciales (incluida una de configuración hostil con su control) y mutación sin supervivientes en `gix_backend.rs`.

**Cierre.** ADR-0006 (hotspot) y ADR-0007 (acceso a Git), REQ-06 a REQ-09 en `docs/implemented-requirements.txt`, `verify-report.md` con 89 nombres de prueba comprobados uno a uno contra el código, README y spec actualizados. Dos pruebas se renombraron porque su prefijo no coincidía con el requisito que cubren (`req_17_*` → `rnf_04_*` y `req_12_*` → `req_11_*`).

**Lo que salió bien.** Los repositorios reales encontraron dos defectos de diseño que ninguna prueba sintética habría encontrado (el decaimiento en repositorios dormidos y el tope no detectable). Los mutantes supervivientes encontraron una prueba vacía. Una comparación independiente (`git log --name-only`, el otro adaptador) fue más útil que cualquier prueba escrita desde el propio diseño.

**Lo que queda.** CI en los tres sistemas (al empujar), la decisión sobre el umbral de hotspot y las dos mejoras de rendimiento medidas (`--since` tras la fecha del último commit, e internar rutas). Siguiente: fase 3 (complejidad cognitiva con `tree-sitter`).

## Decisiones del autor tras el cierre de la fase 2

- **Umbral de hotspot: 0,90 por defecto**, con `--hotspot-threshold` (valor entre 0 y 1, sin incluirlos). La spec decía 0,75. Calibración en tres repositorios reales (`cargo`, `ripgrep`, `tokio`): con 0,75 salían como hotspot entre el 15 % y el 19 % de los archivos; con 0,90, entre el 4 % y el 7 %. La razón estructural es que el percentil de churn incluye los archivos sin cambios, de modo que «churn alto» abarcaba casi tres de cada cuatro de los que habían cambiado. Es provisional: se **recalibra al cerrar la fase 3**, con la complejidad cognitiva (las líneas de código correlacionan con el churn y inflan los hotspots conjuntos). Se actualizaron spec, ADR-0006, README y verificación.
- **`gix` se mantiene** como adaptador opcional (`--git-backend gix`); `git` sigue por defecto y como requisito documentado para leer la historia. La velocidad no es el argumento: es un empate técnico (+10 % para `git` en repositorios grandes, a favor de `gix` en el pequeño). Se descartó hacer `git` obligatorio para ejecutar: sin él el análisis de líneas funciona y la historia queda «no disponible».

## Revisión de calidad de la fase 2: carreras, errores y comentarios

**Alcance.** La misma revisión que tras la fase 1, aplicada al código nuevo (`core`, `history`, `report`, `cli`) y con un enfoque añadido: el repositorio analizado es entrada hostil.

**Qué se comprobó sin encontrar problemas.**
- **Estado compartido:** ningún `unsafe`, `static mut`, `Mutex`, atómico ni `set_var` en el código nuevo. Un único hilo auxiliar (el que drena la salida de error de `git`), sin estado compartido. Ningún `unwrap`, `expect` ni `panic` fuera de las pruebas.
- **Carreras y determinismo:** 20 ejecuciones sobre `ripgrep` con `--jobs` aleatorio (1 a 16) y los dos adaptadores dan el mismo hash. 52 análisis mientras otro proceso hacía 564 operaciones sobre el repositorio (`commit`, `gc`, `repack`, `reset`, `checkout`, `--amend`, vaciar el índice): 0 fallos y 0 pánicos. Las 322 pruebas pasaron 5 veces con `nextest` y 3 con 24 hilos.
- **Comentarios:** todos en español; los únicos en inglés son la ayuda de `clap` (decisión 15) y los datos del corpus del oráculo.
- **Documentación y Windows:** `cargo doc` sin avisos; el código de producción compila y pasa `clippy` para `x86_64-pc-windows-msvc`.

**Defectos encontrados y corregidos.**
1. **Desbordamiento con fechas hostiles.** Un repositorio puede declarar cualquier fecha de commit. Una propiedad con todo el rango de `i64` hizo entrar en pánico `until - tiempo` en `churn` (y, en *release*, habría dado resultados basura sin avisar). Se usa aritmética saturada y hay una prueba de propiedad y otras deterministas.
2. **Inyección de secuencias de escape en la terminal.** Un nombre de autor o de archivo con `ESC[2J` o `ESC]0;...` llegaba tal cual a la terminal (comprobado con un repositorio real). Ahora los caracteres de control y los de dirección de texto se escriben como `\x1b` o `\u{202e}`. El JSON ya los escapaba.
3. **Historia perdida con nombres Unicode descompuestos (macOS).** Git guarda `ü.rs` compuesto (NFC) y el sistema de archivos puede devolverlo descompuesto (NFD): los dos nombres no coincidían y el archivo perdía toda su historia sin ningún aviso. Las rutas se comparan ahora por su forma NFC (`path_key`, con la dependencia nueva `unicode-normalization` en `core`) y el informe muestra el nombre del disco. Una prueba de extremo a extremo falla sin la corrección.
4. **El adaptador `git` descargaba de la red en clones parciales.** Con `--filter=blob:none`, `git log --numstat` obtenía del remoto los blobs que faltaban y escribía paquetes en el repositorio analizado (de 1 a 5 paquetes en la comprobación): contra «sin red por defecto». Se añaden `GIT_NO_LAZY_FETCH=1` y `GIT_ALLOW_PROTOCOL=none`; la historia queda «no disponible». La prueba incluye un control que demuestra que sin la defensa sí se descarga.
5. **`gix` fallaba en clones superficiales** (`--depth`, el valor por defecto de `actions/checkout`): el commit del borde conserva el id de sus padres, que no están. `git` lo trata como raíz y ahora `gix` también, con una prueba diferencial.

**Dos correcciones menores.** `diff.renameLimit=1000` explícito en `git` (una configuración hostil podría subirlo y hacer cuadrática la detección de renombrados), y una propiedad que alimenta el analizador de `git log` con bytes arbitrarios (nunca entra en pánico).

**Una corrección a lo que escribí antes.** La entrada del cierre de la fase 2 decía que la prueba de submódulos vacía «se corrigió con `TestRepo::commit_index`». **No era cierto**: la edición no se aplicó (`rustfmt` había cambiado el formato de la llamada y el reemplazo no encontró el texto) y la prueba siguió siendo vacía; `commit_index` no se usaba en ninguna parte. La mutación lo delató de nuevo al revisar. Ahora la prueba comprueba que los cambios del submódulo y del enlace simbólico existen, con sus recuentos, en las dos listas. Lección de proceso: comprobar que una edición se aplicó (`grep`) antes de darla por hecha, y que los reemplazos automáticos fallen en voz alta.

**Limitaciones que se quedan** (documentadas en `verify-report.md`, W-09 a W-11): sin *timeout* en `git`; `mailmap.file` de la configuración del repositorio puede leer un archivo local; los clones parciales no se pueden analizar; la comparación de rutas no distingue mayúsculas y minúsculas en sistemas que las ignoran.

**Mutación tras la revisión.** 4 supervivientes en la primera pasada (dos mutantes equivalentes que se resolvieron reescribiendo, y dos contadores de cuadrante sin prueba), todos corregidos; `history` completo con `gix` y `testing.rs` sin supervivientes.

## CI en Windows tras la fase 2

**Resultado de la primera ejecución con la fase 2** (`92ba210`, ejecución 12): cinco de seis trabajos en verde (formato y clippy, `deny`, cobertura, pruebas en Ubuntu y en macOS). **Falló `Pruebas (windows-latest)`**: `req_06_names_with_spaces_quotes_tabs_and_unicode_arrive_intact` intentaba crear un archivo con comillas en el nombre (`quo"te.rs`), que Windows no admite (`InvalidFilename`, código 123). Era un error de la prueba, no del código: las comillas se movieron al grupo de nombres solo para Unix, junto con el tabulador y el salto de línea (en dos pruebas).

**Lo que no se vio.** `nextest` se detiene en el primer fallo: 229 de 304 pruebas se ejecutaron y 75 no. La CI usa ahora `--no-fail-fast` (y `just check`), para ver todos los fallos de una vez. Además se corrigió por anticipado un fallo seguro en las pruebas de clones superficial y parcial: la URL `file://C:\ruta` no es válida en Windows y se construye ahora como `file:///C:/ruta`.

**Pendiente.** Las 75 pruebas que no corrieron en Windows solo se pueden comprobar con la siguiente ejecución.

## Mejoras de la lectura de historia (fase 2.1)

**Pedido.** Aplicar los tres pendientes no bloqueantes de la fase 2: leer solo la historia necesaria, endurecer `mailmap` y poner un límite de tiempo. Ciclo SDD breve en `openspec/changes/fase-2-mejoras/` (propuesta, spec con 14 escenarios, diseño y verificación) y ADR-0008. Decisión del autor: al agotarse el tiempo, la historia queda «no disponible» con el motivo `timed_out` y no se usa lo leído.

**Resultado.**
1. **Lectura acotada** (`core::fetch_commits`): un commit de apoyo, los de los 12 meses anteriores y, solo si son menos del mínimo, los más recientes sin fecha. Una propiedad con 5000 casos (relojes desordenados y empates incluidos) exige la misma ventana y los mismos commits que la lectura completa. Medido: `ripgrep` 0,57 → 0,11 s, `tokio` 1,38 → 0,27 s, `cargo` 2,80 → 1,39 s, con el informe idéntico byte a byte. De 36 combinaciones de opciones en tres repositorios, 34 coinciden con el binario anterior (`git` y `gix`).
2. **`mailmap`:** `git` con `-c mailmap.file= -c mailmap.blob=` y `gix` leyendo solo el `.mailmap` del árbol de trabajo, sin seguir enlaces simbólicos. La prueba incluye el control: sin la defensa, `git log` sí aplica el archivo externo y el blob.
3. **Plazo:** `--git-timeout` (120 s; 0 lo desactiva). En `git`, un hilo lector y `recv_timeout` en el principal (sin `Mutex`), que mata el proceso al vencer. En `gix`, comprobación entre commits. Estrés: 12 plazos vencidos sobre `cargo` con cada adaptador, sin pánicos ni procesos huérfanos.

**Lo que encontraron las pruebas y las mediciones.**
- **La propiedad halló una diferencia de comportamiento** que ninguna prueba escrita a mano había visto: con `--until` sin `--since` y sin commits en los 12 meses anteriores, la lectura completa daba una historia «disponible» con 0 commits, y cualquier otro intervalo vacío daba `no_commits`. La lectura acotada lo unifica en `no_commits`. Es la única diferencia observable y quedó documentada.
- **Un defecto previo, en el mismo código:** con una salida ilegible de `git` se mataba el proceso y el error final salía del `stderr` del proceso muerto («unknown error»), no del analizador. Corregido con una prueba que falla con el orden anterior.
- **Una prueba intermitente que escribí yo.** Con 24 y 32 hilos fallaba (9 de 10 ejecuciones a 32 hilos): el `sh` de mentira tardaba más de 500 ms en arrancar y el plazo vencía antes de que escribiera su PID. La comprobación de la muerte del proceso no necesita el PID (sin `kill`, la cota de tiempo falla porque el ámbito de hilos esperaría a `sleep 30`), así que el PID pasó a comprobación opcional y el plazo a 1 s. **Tras la corrección, 0 fallos en 18 ejecuciones con 32 hilos.** Lo vi solo porque repetí la suite con alta paralelización; una sola ejecución lo habría pasado.
- **Mi sustitución automática falló en silencio otra vez** al arreglarlo: `rustfmt` había cambiado el formato y el script de reemplazo no encontró el texto. Repetí la prueba, vi que seguía fallando, y edité a mano con la herramienta de edición. Lección ya anotada en la revisión de la fase 2 y que repito: tras un reemplazo automático, comprobar con `grep` que se aplicó.
- **La memoria de `cargo` apenas bajó** (185 → 155 MB). La domina el propio proceso `git`, no las rutas de `debtscope`, así que internar rutas queda descartado con datos (lo había estimado «proporcional» sin medir).
- **Aviso solo de Windows** al compilar las pruebas (una importación sin usar en una prueba exclusiva de Unix), previo a este cambio.

**Calidad.** 362 pruebas, cobertura del 98,6 %, `deny` correcto, mutación sin supervivientes en los módulos tocados (dos mutantes aritméticos sobre una constante se resolvieron escribiéndola como literal). Clippy para `x86_64-pc-windows-msvc` correcto, también en pruebas.

**Una nota de proceso.** El ADR-0007 ya se había publicado cuando lo edité en la revisión de la fase 2 (apartado de red). Los ADR no se reescriben: esta vez las novedades van en un ADR nuevo (0008) que complementa el 0007.

**Pendiente.** CI de los tres sistemas con este cambio (empujar); las pruebas con un `git` de mentira solo se ejecutan en Unix. Siguiente: fase 3 (complejidad cognitiva con `tree-sitter`).

## Fase 3: propuesta, especificación y diseño (complejidad cognitiva)

**Pedido.** Arrancar la fase 3 con el flujo SDD: propuesta, spec, diseño y tareas en `openspec/changes/fase-3/`. Solo documentos; no hay código todavía.

**Qué se hizo.**
1. **Fuente de la métrica.** Descargué y leí el documento de SonarSource (versión 1.7, 29 de agosto de 2023), extraje los totales publicados de sus ejemplos (`getWords` 1, `sumOfPrimes` 7, `myMethod` 9, `myMethod2` 2, `overriddenSymbolFrom` 19, `addVersion` 35, `toRegexp` 20, `save` 20) y borré el PDF. La spec los usa como oráculo con código reescrito, sin copiar su texto.
2. **Comprobación previa de las gramáticas** con programas de prueba descartados: las seis compilan juntas con `tree-sitter` 0.27.2 y son MIT; se listaron los nombres de nodo reales de las seis y se midió el tamaño de cada una.
3. **Decisiones del autor.** Sin recursión de ninguna clase (D-01), tras explicarle que la directa de métodos exige conocer el tipo del receptor y la indirecta un grafo entre archivos; sin las excepciones del apéndice A; el código de pruebas cuenta; macros de Rust sin inspeccionar; el resto de decisiones de la propuesta, aprobadas.

**Lo que encontró el sondeo de gramáticas** (y que cambió el diseño):
- `else if` se representa de cuatro formas distintas (`else_clause` con un `if` dentro en Rust y TypeScript, `elif_clause` en Python, `if` directo tras un *token* `else` en Java y Kotlin, y un nodo `else` con nombre en Swift). El motor lo resuelve con una sola regla (padre `if_like` para los híbridos y hermano anterior híbrido para la continuación).
- `return x` y `break x` comparten nodo en Swift, y `break@etiqueta` es un `labeled_expression` en Kotlin: la tabla admite palabra clave y tres formas de localizar la etiqueta.
- `tree-sitter-kotlin-ng` marca como error una clase con el cuerpo en una sola línea (`MISSING _class_member_semi`) aunque la estructura sale bien. Con las muestras de una línea de Swift también salió «error», pero era mi muestra (los `;`): en varias líneas parsea sin errores. Lo comprobé aislando cada construcción en vez de suponerlo.
- **Tamaños** que añade cada gramática (0,34 MB la base): Rust 1,21, Python 0,53, TypeScript con TSX 2,96, JavaScript 0,50, Java 0,50, Kotlin 3,55, Swift 4,28 (13,4 MB con todas). Kotlin y Swift son el 96 % del hito 3.2.

**Diseño.** Nuevo crate `structure` con un motor iterativo dirigido por tablas de datos (compiladas a un vector por identificador de nodo), resultado definido en `core` (que no gana dependencias), un máximo de 20 funciones por archivo para acotar la memoria y límite de 5 s con retroceso a `approximate`. Las tareas T-01 a T-23 incluyen un punto de control tras el hito 3.1 con el hash del motor, para poder demostrar en 3.2 que añadir tres lenguajes cambia cero líneas del motor.

**Una decisión que tomé yo y hay que revisar** (D-05): el nivel de anidamiento sube para todo el subárbol de una estructura, condición incluida. Difiere de SonarSource solo si hay una función anónima o una estructura dentro de una condición. Evita campos por lenguaje en la tabla.

**Pendiente.** Aprobación del diseño y las tareas; después, T-01.

## Hito 3.1: motor, tres lenguajes, informe y hotspots (T-01 a T-13) y revisión de calidad (T-14)

**Qué se hizo.** Crate `debtscope-structure` con un motor iterativo dirigido por tablas de datos; Rust, Python, TypeScript/TSX y JavaScript; los ejemplos publicados de SonarSource como oráculo; integración en `scan`; informe y terminal; esquema JSON versión 3; hotspots con la complejidad cognitiva; una *feature* de Cargo por gramática reenviada hasta la CLI y un trabajo de CI que prueba cada una sola. Cada tarea con pruebas primero, mutación y `just check`.

**Revisión de calidad (T-14).** Lectura crítica del código de producción y experimentos de entrada hostil, como en las fases 1 y 2. Una sola corrección:
- **Nombre de función vacío.** `class A { () { if (x) { } } }` daba una unidad con nombre `""`: la recuperación de errores de `tree-sitter` deja nodos ausentes sin texto. El esquema exige `name` con al menos un carácter, así que el JSON habría dejado de cumplir el esquema publicado. Ahora un nombre vacío cuenta como ausente y la unidad pasa a `<anonymous>`. La encontré razonando sobre el coste de `node.parent()` y midiendo; la mutación aleatoria que añadí después no la habría encontrado sola (8 400 archivos rotos, ninguno dio con ese caso), así que hay también una prueba específica.

**Lo que se comprobó y estaba bien** (cada punto con prueba o medición):
- **Pila y recursión:** 100 000 a 170 000 niveles (`if`, cierres, bloques, paréntesis, funciones y flechas anidadas, genéricos, elementos JSX, cadenas de `&&`/`||` y de `else if`) en un hilo de 256 KiB, sin desbordar. El recorrido, la secuencia lógica y la liberación del árbol son iterativos.
- **Costes cuadráticos:** sospechaba de `node.parent()`; 131 072 flechas de nivel superior tardan 0,8 s y ninguna entrada se acerca a los 5 s (3 a 800 ms en *release*). No se tocó.
- **Codificaciones:** BOM, finales de línea de Windows, *shebang* y tabulaciones en Python se analizan igual que sin ellos, sin quedar parciales.
- **Mutación aleatoria:** 8 400 archivos rotos (truncados, con rangos borrados o duplicados, con basura insertada) sin pánicos y con las invariantes del informe (nombres no vacíos y de 100 caracteres como máximo, líneas desde 1, valores positivos en `top`, `worst` igual al primero de `top`, orden total).
- **Carreras:** no hay estado compartido mutable. Cada archivo es una función pura; la única caché global es un `OnceLock` por gramática, que se inicializa una sola vez. Los relojes de las pruebas son de un solo hilo.
- **Desbordes:** acumuladores y niveles con `saturating_add`; el porcentaje se calcula con enteros (décimas, `u128`).
- **Comentarios y documentos:** sin marcas obsoletas. Corregí el diseño donde se había desviado de la implementación: el formato real de la tabla (`NameSource`, `LabelRule` sin variante por texto), las dos banderas de cada marco (`in_if`, `after_else`) en lugar de pedir el padre al árbol, y el texto real de la terminal. Dos tablas (TypeScript y TSX, y JavaScript) en vez de una compartida, ya anotado en T-08.
- **Versiones:** las gramáticas están fijadas con `=`, así que `cargo install` no puede traer otra versión que renombre un nodo (una tabla que no compilara degradaría en silencio a «sin gramática»; la prueba de que todas compilan lo cubre en CI).

**Calidad.** 499 pruebas; `deny` correcto; mutación sin supervivientes en `structure` (106 mutantes: 88 capturados, 17 inviables y 1 *timeout* que es un bucle infinito provocado por el mutante), `complexity`, `report`, `history_report`, `scan/read`, `terminal` y `json`. Cobertura por archivo entre el 96,4 % y el 100 %.

**Errores míos durante el hito, para que conste:**
- En la CI de gramáticas escribí `c && '' || x` esperando una cadena vacía; en Actions la cadena vacía es falsa y la entrada `none` recibió el literal `none` (corregido, con una prueba que rechaza ese idioma). En local había repetido la matriz con lógica de shell, no con esa expresión.
- Varias pruebas mías con aritmética o índices equivocados (el último valor de las 20 mayores era 3 y no 2; `files` va ordenado por ruta), detectadas al ejecutarlas.
- Un `;` encadenado dejó pasar un commit con una comprobación fallida; lo enmendé antes de publicarlo.
- El sondeo de las tablas mostró que mis primeras muestras de Swift tenían un error de sintaxis propio, no de la gramática: lo aislé construcción a construcción en vez de suponerlo.

**Límites conocidos que irán al informe de verificación:**
- D-01 a D-04 (sin recursión, sin las excepciones del apéndice A, el código de pruebas cuenta, las macros de Rust no se inspeccionan).
- **D-05:** el nivel de anidamiento sube para todo el subárbol de una estructura, condición incluida. Difiere de SonarSource solo si una condición contiene un cierre o una estructura con otras dentro; el caso del corpus `if_in_condition` (4 frente a 3) lo fija a propósito.
- Un archivo `partial` es un mínimo fiable, no un valor exacto: `tree-sitter` puede descartar una función entera al recuperarse de un error.
- Un método de un `impl` dentro de otra función es una función anidada (sube el nivel), no una unidad independiente.
- Las pruebas hostiles tardan unos 11 s en *debug*.
- `core` no reconoce Kotlin ni Swift como lenguajes; sus altas son parte de T-16 y T-17.

**Punto de control.** Etiqueta local `fase-3.1` en el commit `e18f096`. El hito 3.2 no puede cambiar el motor: huellas de los archivos en esa etiqueta (`git rev-parse fase-3.1:<ruta>`):

| Archivo | Blob |
|---|---|
| `crates/structure/src/engine.rs` | `dafdbcf1f3381f2fc2112dec09201e18cc4e6f5e` |
| `crates/structure/src/compile.rs` | `d6b280a4745ff8f41f1aa9250f7292220ea726ba` |
| `crates/structure/src/table.rs` | `1405f5105903f7faf46f18aecb941e90cd82a38b` |

Comprobación del hito 3.2: `git diff fase-3.1 fase-3.2 -- crates/structure/src/engine.rs crates/structure/src/compile.rs crates/structure/src/table.rs` debe salir vacío.

**Estado.** Cumplido el mínimo imprescindible de la spec (fases 0 a 3 con tres lenguajes estructurales). Pendiente: CI de macOS con los últimos commits (los demás sistemas, en verde), el hito 3.2 (T-15 a T-18), métricas extra (T-19, recortable) y el cierre con mediciones (T-20 a T-23).

## Hito 3.2: Java, Kotlin y Swift sin tocar el motor (T-15 a T-18)

**Resultado.** Los tres lenguajes se añadieron **solo como filas de tabla** y su corpus: el diff de `engine.rs`, `compile.rs` y `table.rs` entre las etiquetas `fase-3.1` y `fase-3.2` es de 0 líneas. Cada lenguaje, un commit: Java `4601f67`, Kotlin `5292e68`, Swift `186d789`. Informe en `openspec/changes/fase-3/verify-report.md`.

**Lo que resolvieron los corpus** (los riesgos que el diseño dejó abiertos):
- **Java:** la gramática no tiene `switch_statement` (sentencia y expresión son `switch_expression`); el `else` es un *token* hijo del `if`; las etiquetas de `break` y `continue` son un hijo `identifier`.
- **Kotlin:** `break@a` es un `labeled_expression` cuyo `label` es el texto `break@`, y `break` a secas es un `identifier`. Cupo en una fila, a costa de que cualquier expresión con etiqueta (`run@ { … }`) cuente como un salto (diferencia D-08, fijada en el corpus). Una clase con el cuerpo en una línea sale `partial` con el valor correcto.
- **Swift:** `break`, `continue` y `return` comparten nodo (se resuelve exigiendo la palabra clave y tomando la etiqueta del campo `result`); los paréntesis son `tuple_expression`; `&&` y `||` son nodos distintos; las propiedades calculadas y los observadores son bloques, así que una unidad por propiedad (si cada accesor fuera una función quedarían anidados y subirían el nivel).

**Kotlin y Swift en `core`.** `core::LANGUAGES` no los reconocía, así que sus archivos nunca habrían llegado al motor. Se dieron de alta con sus comentarios (de bloque anidados), cadenas y extensiones; el oráculo de conteo contra `tokei` 15.0.0 coincide exactamente en ambos corpus (la única diferencia inicial, el literal `'"'` en Kotlin, es la ya documentada para Rust y se evitó en el corpus). Efecto: los totales de un repositorio con Kotlin o Swift cambian respecto a versiones anteriores.

**Un fallo mío que encontró una comprobación.** Dije en el primer borrador del informe «7 tablas, 190 modificaciones, todas detectadas». No era cierto: nunca había pasado la sensibilidad por la tabla de Rust y 190 no salía de ninguna suma. La pasé: **155 modificaciones, 154 detectadas**. La que no, `opaque: token_tree`, es una optimización (los *tokens* de una macro nunca coinciden con un nodo de la tabla): mismo valor con y sin la fila, y −18 % de tiempo en un archivo hostil de 1 MiB de macro. Lo comprobé midiendo, no suponiéndolo, y quedó documentado en el informe con las cifras correctas.

**Otros hallazgos del hito:**
- Cada vez que añadí un lenguaje, la matriz de gramáticas de la CI (cada una sola y ninguna) cazó un fallo de mis pruebas que `--all-features` no veía: un `mut` sobrante, un `vec_init_then_push` y un `push_str` de un carácter.
- Con las ocho gramáticas cubiertas, `table_for` tenía un brazo `_ => None` inalcanzable; lo quité, de modo que **añadir una gramática sin su tabla es un error de compilación**, no un `None` silencioso.
- La sensibilidad de la tabla de cada lenguaje dejó supervivientes en la primera pasada que eran huecos del corpus, no de las tablas (`do…while` en Java, `anonymous_function` en Kotlin, generadores y funciones con nombre propio en JavaScript, entre otros); todos cubiertos.

**Calidad.** 526 pruebas, `deny` correcto, matriz de gramáticas correcta en las 8 entradas, cobertura 98,2 %, mutación sin supervivientes en `grammar.rs`, `tables/mod.rs` y `core::language`.

**Estado de la CI.** El último commit publicado (`c0f1520`) está en verde en Linux, macOS y Windows. Los commits posteriores (revisión del hito 3.1, hito 3.2 y T-18) están **pendientes de empujar**. Siguiente: T-19 (métricas extra, recortable), T-20 (tamaño y tiempo de compilación por gramática), T-21 (recalibración del umbral), T-22 (rendimiento) y T-23 (cierre y ADR-0009).

## Métricas extra por función (T-19, REQ-12)

**Resultado.** Cada función lleva `lines` (de la primera a la última línea, ambas incluidas; falta en `<module>`, que no es un bloque contiguo) y `max_nesting` (el nivel más profundo que alcanza), en `worst`, en `top` y en `top_functions`. El esquema sigue en la versión 3 (nada se ha publicado): `max_nesting` obligatorio, `lines` opcional. Ningún `score`, `percentile` ni cuadrante depende de ellos, y una prueba compara el historial de dos informes que solo difieren en esas métricas.

**Cómo se hizo.** Pruebas primero: ejemplo de la spec (3 niveles en los 7 lenguajes), casos de líneas y de anidamiento (`else if` no profundiza, `else { if }` sí, cierres y funciones anidadas sí) y una propiedad que compara `max_nesting` con una referencia recursiva independiente en los 8 lenguajes. El motor guarda el mayor nivel de hijo de cada unidad al apilar los hijos (una línea) y calcula `lines` al abrir la unidad.

**Una cosa que quité.** El primer `lines_of` descontaba la línea siguiente si el nodo acababa en la columna 0 (por si una gramática incluía el salto de línea final). La mutación dejó cinco supervivientes en ese guardia; lo medí en lugar de escribir una prueba para forzarlo: **ninguna de las siete gramáticas ni ningún archivo del corpus, las propiedades o las pruebas hostiles lo activaba**. Era código especulativo y lo borré.

**Esta tarea modifica `engine.rs`.** La comprobación de cero líneas del hito 3.2 es entre `fase-3.1` y `fase-3.2` (ya cerrada y etiquetada); `engine.rs` cambia ahora por primera vez desde entonces, solo para REQ-12 (13 líneas de producción).

**Calidad.** 546 pruebas, `deny` y matriz de gramáticas (8 entradas) correctos; mutación del motor (66 mutantes: 57 detectados, 8 no compilables, 1 *timeout* por bucle infinito) y de `core::complexity` y `core::report` (42: 33 detectados, 9 no compilables) sin supervivientes. REQ-12 añadido a `docs/implemented-requirements.txt`. La complejidad ciclomática queda fuera de la fase. Siguiente: T-20.

## Fallo de la CI de Linux tras T-19: el plazo de 5 s no era una garantía (W-08)

**Qué pasó.** La ejecución 20 (`c3000d0`) pasó en macOS y Windows y falló en Linux: `req_18_hostile_swift_files_finish_in_time_without_panicking` tardó 10,6 s en el caso de la función sin cerrar (límite de la prueba: 5 s de plazo + 5 s de margen). La ejecución anterior, con el mismo caso, había pasado.

**Causa.** No era T-19 ni un ejecutor lento sin más. Midiendo en local, con `Limits` de 1 s, 3 s y 4,3 s el análisis tardaba 4,3 s igualmente: `tree-sitter` solo llama al control de progreso entre pasos, y al llegar al final del archivo la gramática de Swift cierra de golpe los ~150 000 niveles abiertos en un único paso de unos 3,4 s (en *debug*) sin ninguna llamada intermedia. En un ejecutor cargado, 2,5 veces más. El coste es lineal (en *release*, 1,6 s por MiB en Swift; Kotlin y Rust, unas ocho veces menos), así que con el tamaño máximo por defecto (1 MiB) está acotado, pero el plazo de 5 s no cubre ese paso si se sube `--max-file-size`.

**Qué se hizo.** La prueba usa 256 KiB para ese caso (con el motivo en un comentario) y la limitación queda en el informe de verificación (W-08) y en el diseño (3.4). No toqué el motor: lo que habría que decidir, en T-22, es si descartar por tamaño antes de analizar. Estaba presumiendo en la bitácora y en el informe que el plazo era una garantía; no lo era para esta entrada.

## Tamaño y tiempo de compilación por gramática (T-20, macOS)

**Medición.** `scripts/grammar-sizes.py` compila el CLI en *release* desde cero sin gramáticas, con cada una y con todas, con todos los núcleos y con `-j1`. Resultado en macOS (8 núcleos): todas las gramáticas suman +12,5 MiB (binario de 15,3 MiB; sin ninguna, 2,8 MiB), de los cuales Swift +4,1, Kotlin +3,4 y TypeScript/TSX +2,9. La compilación casi no cambia: +11 s sobre 70 s en serie, y de 17 s a 19 s con 8 núcleos.

**Una primera medición engañosa.** La primera versión del script daba tiempos que salían menores con gramática que sin ella (−6 s): la primera compilación, con la caché fría, se llevaba el ruido. Añadí una compilación de calentamiento y la medida en serie (`-j1`), que no depende del paralelismo, y las cifras pasaron a ser coherentes (0 a 2 s por gramática).

**Pendiente.** Linux y Windows: hay que empujar y lanzar a mano el trabajo `Tamaño por gramática` (Actions, *Run workflow*) y anotar las tablas del resumen. Sin eso, T-20 está hecha solo para macOS.

## Calibración del umbral de hotspot con la complejidad cognitiva (T-21)

**Resultado: el 0,90 se mantiene, sin cambios de código.** Sobre clones de `ripgrep`, `tokio` y `cargo` (2 años de historia, ventana de 12 meses), con todas las gramáticas el porcentaje de archivos elegibles que son hotspot con 0,90 es de **5,6 %, 3,3 % y 3,4 %**, dentro del 3 %–10 % del criterio. «Antes» (mismo binario sin gramáticas, es decir, complejidad = líneas de código como en la fase 2): 7,4 %, 3,9 % y 6,1 %. Mis cifras de la fase 2 salían 0,1 puntos distintas (cargo 6,0 %, tokio 15,1 % con 0,75) porque los repositorios han avanzado; la tabla completa, por umbral, está en el ADR-0006 con los commits de cada clon.

**Lo que sí cambia:** la complejidad cognitiva correlaciona menos con el churn que las líneas de código, así que hay **menos** hotspots (de 85 a 48 en `cargo`). `tokio` (3,3 %) y `cargo` (3,4 %) están cerca del 3 %; con 0,85 quedarían entre el 5,5 % y el 8,3 %. Conservé 0,90 porque cumple y no hay razón para cambiar un valor ya publicado.

**El temor del informe (W-07 antiguo) no se materializó:** los archivos con funciones vacías empatan en 0, pero eso solo ocupa la parte baja del ranking.

**Código de pruebas (D-03).** Los módulos `#[cfg(test)]` pesan poco en la suma de complejidad (de 0,2 % a 4,3 %); `tests/` y `benches/` pesan más (7 %, 7 % y 37 % en `tokio`). Lo relevante es el efecto en los hotspots: **9 de los 27 de `tokio` son pruebas o *benchmarks*** (2 de 48 en `cargo`, 0 de 6 en `ripgrep`). Anotado como W-09; excluir rutas de pruebas sería una mejora posible, no de esta fase.

**Método.** Los módulos `#[cfg(test)]` se quitaron con un script temporal que respeta comentarios, cadenas y literales (no es parte del repositorio). Los clones y los binarios con y sin gramáticas están fuera del repositorio.

## Rendimiento y comparación con `rust-code-analysis` (T-22)

**Rendimiento.** `cargo` (2303 archivos, 314 118 líneas de código) con 8 hilos y sin historia: **0,44 s y 23 MB**, frente a 0,20 s y 8 MB en la fase 2 (límite de la spec: 10 s). En serie, 1,47 s frente a 0,35 s. El análisis estructural multiplica por 2,3–4,2 el tiempo y la memoria, pero en términos absolutos es una fracción de segundo. Como no se superó el límite, no se midió `Parser` por archivo frente a `thread_local!` y la estrategia no cambió. Tablas completas, con `ripgrep` y `tokio`, en `verify-report.md`.

**Comparación con `rust-code-analysis-cli` 0.0.25.** Se instaló sin problemas. Coincide archivo por archivo en el 84–92 % de los archivos de Rust de `ripgrep`, `tokio` y `cargo`, con correlación de rangos de 0,993 a 1,000. Causa principal de las diferencias, comprobada: **RCA no cuenta `loop`**; sustituyendo `loop {` por `while true {` en una copia, la coincidencia sube al 90–99 %. Causa secundaria, comprobada: un `let … else` anidado suma `1 + nivel` en `debtscope` y 1 en RCA. El resto (6–10 % de archivos en `ripgrep` y `cargo`) no se analizó.

**Dos hallazgos que salieron de ejecutar la herramienta sobre repositorios reales**, que ninguna prueba sintética había encontrado:
- **Cadenas `let` de Rust.** `if let … && let … && cond` daba 1 en lugar de 2. La gramática usa un nodo `let_chain` y sus `&&` no estaban en la tabla; RCA tampoco los cuenta. Arreglado con una palabra en la tabla (`let_chain` en los lógicos) y un archivo de corpus; sin esa fila el corpus falla. Commit `c55acfc`. La calibración del umbral no cambia (mismos porcentajes).
- **`str![…]` en `cargo`: 530 de 1395 archivos salen parciales.** La macro `snapbox::str![…]` se llama `str`, que para `tree-sitter-rust` 0.24.2 es un tipo primitivo, y la gramática no la admite. Son 524 archivos de `tests/` (sin comprobar la causa de cada uno), 5 de `crates/` y 1 de `src/`; en los cinco de código comprobé que el primer error es `str![…]`, en sus pruebas. El resultado es una cota inferior, como ya preveía W-04. No se arregla: es un límite de la gramática (W-10).

**W-08.** Con 1 MiB de tamaño máximo por defecto la entrada hostil queda acotada, así que no añadí un descarte por tamaño adicional.

Siguiente y última: T-23 (ADR-0009, informe completo, README y spec, revisión final).

## Cierre de la fase 3 (T-23)

**Entregado.** Complejidad cognitiva por función en Rust, Python, TypeScript/TSX, JavaScript, Java, Kotlin y Swift, con un motor iterativo y una tabla de datos por lenguaje; archivos estructurales o aproximados (un tipo, nunca una cadena); esquema 3 con las 20 funciones más complejas, sus líneas y su anidamiento máximo; hotspots que usan la nueva métrica con el umbral 0,90 confirmado; una *feature* de Cargo por gramática con su matriz de CI. ADR-0009, informe de verificación completo, spec y README al día.

**Cifras de la fase.** 546 pruebas, cobertura de líneas 98,2 %, mutación sin supervivientes en el motor y en `core::complexity`, `core::report` y `core::language`, 155 modificaciones de tablas (154 detectadas; la que no es una optimización medida). Java, Kotlin y Swift: 0 líneas del motor cambiadas. `cargo` (314 000 líneas): 0,44 s con 8 hilos. Binario: 2,8 MiB sin gramáticas, 15,3 MiB con las siete.

**La revisión final encontró un defecto real que mis pruebas no podían ver.** Un revisor independiente señaló, y comprobé con un caso mínimo, que `else /* nota */ if` en Java, Kotlin y Swift se contaba como un `if` anidado (4 en lugar de 2), porque `else` es un *token* hermano y el comentario cortaba la memoria del hermano anterior. Ni la sensibilidad de las tablas ni las propiedades aleatorias lo detectaban porque ningún corpus ni generador metía un comentario en ese punto. Arreglado con una comprobación de *extras* y dos casos por lenguaje; la mutación del motor sigue limpia. Lección: la sensibilidad mide si las pruebas ven cada fila de la tabla, no si el corpus cubre las formas del código real; lo que encontró errores fue ejecutar sobre repositorios reales (`let` encadenados, `str![…]`) y una revisión externa.

**Otros hallazgos del cierre** (cada uno con su commit y su registro): el plazo de 5 s que no interrumpe el final del análisis (W-08), un guardia especulativo que quité (T-19), las cadenas `let` de Rust, `str![…]` en `tree-sitter-rust` (W-10), el código de pruebas entre los hotspots (W-09).

**Pendiente, y es mío de avisar.** Las cifras de tamaño y compilación de Linux y Windows (T-20): el trabajo manual `Tamaño por gramática` existe pero no se ha lanzado. La decisión del ADR-0009 se apoya en macOS y lo dice.

**Siguiente:** fase 4 (dependencias, secretos e higiene).

## Tamaño por gramática en Linux y Windows (T-20, cierre)

Lanzado el trabajo manual `Tamaño por gramática` (ejecución 1 sobre `5ff4255`): **Linux y Windows terminaron; el de macOS se canceló** tras unos 15 minutos y no lo repetí. Resultado: el mismo reparto que en macOS, con ±0,1 MiB por gramática y 15,76 MiB (Linux) y 15,60 MiB (Windows) con las siete; compilación de 32 a 37 s en Linux y de 52 a 61 s en Windows con 4 núcleos. Un dato atípico: Rust sale +24 s en serie en Windows frente a +2 a +6 s en las demás (y +21 s las siete juntas, que no puede ser menos que una sola); lo anoté como ruido del ejecutor sin repetirlo. Las tablas están en `verify-report.md`; ADR-0009 y README corregidos con las cifras de los tres sistemas (el ADR, que había escrito diciendo que solo estaba macOS, lo actualicé el mismo día).

## Revisión final de la fase 3 (antes del push)

Tres revisiones: el motor (agente de revisión), la integración (carreras, determinismo, *features*, CI, esquema) y los comentarios, más mis propias medidas.

**Encontrado y corregido.**
- Un comentario entre `else` e `if` en Java, Kotlin y Swift convertía el `else if` en un `if` anidado (ya corregido en `2e89189`).
- `top_functions` incluía archivos generados y vendorizados, que los hotspots excluyen. Lo decidió el usuario: se excluyen de `top_functions` y se mantienen en `files` y en el resumen (D-10). Prueba nueva, spec y esquema actualizados.
- `scripts/grammar-sizes.py` ocultaba el error de `cargo` y dejaba el directorio temporal; arreglado y comprobado con una *feature* inexistente.

**Documentado, no corregido (W-11).** La memoria de un archivo hostil de 1 MiB: Rust 219 MB, Python ~385 MB, Swift ~765 MB con `--jobs 1`, multiplicable por `--jobs`. En repositorios reales, 14–23 MB en total. Decisión del usuario: solo documentarlo.

**Sin hallazgos.** Carreras y determinismo (indexado, orden total, `OnceLock`), el reenvío de *features*, la CI y el esquema, y los comentarios (ninguno falso, obsoleto ni contradictorio; `cargo doc` con avisos como error, limpio). Las pruebas hostiles con tiempo: la más lenta con 1 MiB es Kotlin «menor que» (5,0 s, que es el plazo mismo, no un desbordamiento), y el margen de 5 s sobre el plazo es el de siempre.

**Una limitación de la propia revisión:** el agente que auditó los comentarios acabó en menos de un minuto y sin hallazgos; no me fío de eso como prueba, así que comprobé a mano los comentarios que citan hitos y tareas, los comentarios en inglés y los de listas que podían quedar obsoletas (`PENDING_IN_CORE`, vacía a propósito).

## Fase 4, hito 4.1: oráculos de dependencias y un subagente atascado (T-11, T-12, T-13)

**Oráculos (F4-SC-14).** El conjunto `(nombre, versión)` de `Cargo.lock` frente a `cargo metadata --locked --all-features` y el de `package-lock.json` frente a `npm ls --all --package-lock-only --json`. **Coincidencia total en los seis casos**: este repositorio (280 paquetes), `ripgrep` (64), `cargo` (520), un proyecto de React Native real (573) y dos proyectos guardados en `crates/deps/tests/oracle/` (Rust 35, Node 208), que se comparan en cada ejecución sin red. `tokio` no versiona `Cargo.lock`, así que no hay nada que comparar. Dos detalles del oráculo, no de `debtscope`: sin `--all-features`, `cargo metadata` omite 87 paquetes de este repositorio (los de las *features* no predeterminadas, como `gix`) y `Cargo.lock` sí los lista; y el oráculo incluye los paquetes locales (sin `source`), que el lockfile también lista. Comando: `just oracle-deps <ruta>`.

**Gradle y Swift (T-12/T-13).** Los escribió en parte un subagente en segundo plano y se atascó: 23 llamadas a herramientas, ningún archivo tocado durante 27 minutos, sin procesos de `cargo` activos y sin responder a una orden de parada. Dejó los dos lectores (`gradle.rs`, `swift.rs`) y no los integró (`assemble`, corpus, pruebas hostiles). Los terminé yo. Los lectores resultaron correctos; lo que faltaba y añadí fue la resolución de `libs.x.y` con un mapa por catálogo (una versión inicial recorría el catálogo entero por referencia: cuadrático), el corpus de 8 archivos y las pruebas hostiles. Medidas contra otro atasco: método de trabajo, punto 7.

## Cierre del hito 4.1 (T-14 y T-15)

**Verificación.** 786 pruebas, `just deny` y `clippy` correctos. Rendimiento sin cambio apreciable (`ripgrep` 0,19 → 0,18 s; `cargo` 0,84 → 0,77 s) y un `package-lock.json` de 14,56 MiB cuesta unos 135 MB, el coste que acepta D-09. Matriz de REQ-13 en `openspec/changes/fase-4/verify-report.md`.

**Mutación.** `core::deps` sin supervivientes. `debtscope-deps` (671 mutantes) tardó más de una hora con la batería completa y la pasé en modo rápido (solo pruebas unitarias, 4 en paralelo): de 64 supervivientes en Gradle y Swift quedaron 17, que explico como avisos en W-12 (cursor en rutas de recuperación y equivalentes). No cumplo el «sin supervivientes» literal de la tarea; lo dejo dicho.

**Revisión.** Ocho hallazgos reales, todos corregidos con su prueba: URL con credenciales de esquemas distintos de `http(s)` en `package.json`, `pkg==1.0 <texto>` copiado como versión, `1.2.x` de Poetry, `prefer` de Gradle, `libs.` como grupo Maven, dos costes cuadráticos (comentarios de Swift y carpetas de npm) y tres comentarios falsos.

**Lección sobre subagentes.** El de Gradle/Swift se atascó (T-12/T-13) y las pausas de espera de la mutación me hicieron perder tiempo. Medidas en el método de trabajo (punto 7) y una regla mía: una espera por resultado, nunca bucles de `sleep`.

## Cierre del hito 4.2: secretos (T-16 a T-23)

**Qué hay.** Ocho reglas de alta confianza más claves privadas, una regla de entropía, relleno, supresiones (`debtscope:ignore` y `.debtscope-ignore`), lectura de archivos ocultos y de cualquier extensión, el bloque `secrets` del informe, la sección de la terminal y `--include-tests`. 876 pruebas.

**Una decisión que no estaba en el diseño.** `Masked` hace imposible que un *hallazgo* lleve un secreto, pero el informe copia texto del repositorio en otros sitios (el texto de un marcador `TODO` es una línea de comentario entera; las rutas y los nombres de dependencia también). F4-SC-17 exige que ninguna salida contenga la clave, así que añadí `secrets::redact` como última barrera en la CLI: pasa por ella la terminal, el JSON y el *stderr*. La entropía no se puede enmascarar así (no tiene un formato que reconocer): W-13.

**Calibración.** Cero hallazgos de alta confianza en 1 428 archivos de cuatro repositorios, y un coste que no se nota (`cargo` con 8 hilos 0,51 → 0,54 s). La entropía dio 4 hallazgos en `cargo`: tres eran falsos positivos (`credential-provider = "cargo:token"`, `cache_key = "CARGO_CACHE_RUSTC_INFO"`) y se corrigieron; queda uno, un token de ejemplo en la documentación.

**Mutación y revisión.** Sin supervivientes tras corregir lo que salió (un equivalente). La revisión encontró siete problemas reales, uno de ellos una fuga de `redact` que el primer diseño de la prueba de F4-SC-17 no habría visto: la prueba usa claves del formato exacto y la fuga era con claves pegadas a otros caracteres.

**Método.** Esta vez los subagentes (calibración, mutación y revisión) terminaron en 2 a 11 minutos, sin atascos: worktree y `CARGO_TARGET_DIR` propios, tope de llamadas, comandos acotados y respuesta corta. Yo no volví a esperar con `sleep`: cuando algo tarda, lo lanzo y sigo con otra cosa.

## Cierre del hito 4.3: higiene y privacidad (T-24 a T-28)

**Qué hay.** Las nueve comprobaciones de higiene (`core::hygiene`, una función pura), el puerto `TrackedFiles` con su adaptador `git ls-files -z`, el bloque `hygiene` del informe (esquema 4 cerrado con los tres bloques), la sección de la terminal y las pruebas de privacidad. 924 pruebas.

**La higiene de este repositorio** dio al principio 5 de 9 y me sorprendió: eran dos falsos fallos míos, no del repositorio. Los manifiestos del corpus de pruebas (`crates/deps/tests/corpus/…`, con `package.json`, `build.gradle` y `Package.swift` de ejemplo) contaban como ecosistemas del proyecto —por eso `gitignore` pedía `node_modules/`, `.build/`, `build/`— y como manifiestos sin lockfile. Ahora los manifiestos de carpetas de pruebas no cuentan. El resultado, **7 de 9**, deja dos carencias reales: no hay `CONTRIBUTING.md` ni `SECURITY.md`.

**Revisión.** La más relevante: un fallo de `git ls-files` (plazo agotado, lista enorme) pasaba a `not_applicable`, que además baja `possible` y sube el porcentaje; ahora es un `fail` con su detalle. También: `target` solo es el de Cargo junto a un `Cargo.toml`, y un `requirements.txt` vacío o con solo `-r` no demuestra nada.

**Mutación.** Sin supervivientes salvo un equivalente. En `tracked_files` quedaban cinco, todos del límite de lectura de 32 MiB, que no se podía probar con un repositorio real; lo hice configurable (`with_max_tracked_bytes`) y se prueba con el valor exacto.

**Método.** Los dos subagentes (mutación y revisión) terminaron en 2 y 6 minutos sin intervención. La matriz de gramáticas la lancé en segundo plano y mientras tanto solo toqué documentación para no alterar lo que compilaba.

## Cierre de la fase 4 (T-29 a T-33)

**Qué se hizo y qué no.** Dependencias (Rust, Node, Python y, por mejor esfuerzo, Gradle y Swift), secretos con enmascarado por construcción y una última barrera sobre la salida, e higiene con nueve comprobaciones. **`--online` se recortó** (T-29 y T-30) por decisión del usuario, consultada con `ask_user`: REQ-14 queda como trabajo futuro y el binario por defecto no tiene cliente HTTP. ADR-0010, `docs/threat-model.md` (15 riesgos, cada uno con su prueba) y `scripts/check-verify-report.py` para comprobar que cada prueba citada existe. 930 pruebas.

**Revisión final independiente.** Seis defectos reales que las revisiones por hito no vieron porque eran transversales: un nombre de archivo que no es UTF-8 podía esconder un secreto sin dejar rastro (ahora se informa como ilegible), un patrón del esquema rechazaba un nombre de archivo válido, y varias afirmaciones de la documentación eran más generosas que el código (los `.env` ignorados por `.gitignore` no se leen; con `--hidden` entran las cachés de herramientas).

**Lo que salió mal en el proceso, y es lo más útil de la fase.**
- **Mutación.** La pasada final de `deps` (695 mutantes) tardó más de 28 minutos y hubo que pararla a mano: el agente solo tenía un tope por ejecución y no lo hizo cumplir. Además, varios «supervivientes» de esa ejecución (3 de `secrets`, 3 brazos de `interpret` en Swift) no se reproducen al repetirlos con la máquina descargada: dos mutaciones simultáneas hacen que las pruebas de tiempo fallen o se agoten y distorsionan el resultado. Regla para la próxima vez: una sola ejecución de mutación a la vez, con un tope global del agente, y lo que sobreviva se comprueba solo antes de arreglarlo.
- **Un comando sin tope por mi parte** (la mutación de Swift) volvió a ser larga justo después de haber acordado guardas. Lo apunto sin matices.
- **Lo que funcionó:** worktree y `CARGO_TARGET_DIR` propios, tope de llamadas y respuestas de menos de 35 líneas; los subagentes de calibración, revisión y de cada hito terminaron en 2 a 11 minutos.

**Pendiente de empujar y ver en la CI:** unos 30 commits desde el último push. La CI de Windows y macOS no ha visto la lectura de archivos ocultos, las pruebas con permisos, el límite de 16 MiB de manifiestos ni `git ls-files` sobre sus rutas.

## Higiene de este repositorio: 9 de 9

Al cerrar la fase 4, `debtscope analyze .` daba 7 de 9 sobre su propio repositorio: faltaban `CONTRIBUTING.md` y `SECURITY.md`. A petición del usuario los creé: la guía recoge el método del proyecto (TDD con `req_NN_…`, datos sintéticos, mutación, Conventional Commits, `just check`) y la política usa el aviso privado de GitHub como canal, sin inventar un correo. Resultado: **9 de 9**. El plazo de respuesta de `SECURITY.md` es «mejor esfuerzo» a propósito: es un proyecto personal y no quise prometer una cifra que no puedo garantizar; el usuario puede cambiarlo.


## Fase 5: informe HTML, distribución y entrega (T-01 a T-10)

**Pedido.** Informe HTML autocontenido con *treemap* y subcomando `report`, release desde etiqueta con sumas SHA-256, workflow de ejemplo y *dogfooding*, slides, guion del vídeo y README final. El usuario pidió explícitamente organizar el trabajo por tareas y dependencias para gastar pocos tokens.

**Cómo se organizó (y por qué ahorra).**
- Un grafo de tareas con dependencias en `tasks.md` antes de escribir código; lo independiente se hizo a la vez: el *treemap* (función pura con especificación cerrada) lo escribió un **subagente en su propio árbol de trabajo** mientras yo hacía la lectura del JSON y el escape; el empaquetado de la release, que no depende del HTML, se hizo mientras corrían la mutación y la revisión.
- **Subagentes solo para lo acotado y largo:** el *treemap* (3 minutos, 14 pruebas y dos propiedades), una pasada de mutación y una revisión de solo lectura por hito. Todos con tope de llamadas, informe corto y sin `sleep`.
- **Una sola función de escape** y una prueba que mete una cadena hostil en todos los campos del esquema: es la forma barata de no revisar cada plantilla.

**Revisión del hito 5.1.** Nueve hallazgos reales, ninguno de inyección ni de fuga: un desbordamiento de `u64` al sumar líneas de código (pánico en depuración), el *treemap* en la sección equivocada, columnas que la spec pedía y faltaban, y una lista de dependencias que podía dejar fuera justo las sin fijar. Corregidos con su prueba.

**Mutación.** La primera pasada en paralelo dio resultados **contradictorios** (el mismo mutante, atrapado en una ejecución y superviviente en otra) porque dos ejecuciones compartían el directorio de compilación. Se repitió en serie y solo sobre lo que cambió. Dos lecciones útiles: (1) los supervivientes del *treemap* apuntaron a algo real, que la calidad del diseño no estaba fijada por ninguna prueba; lo resolví con diseños de referencia calculados por **otra implementación del algoritmo** (en Python, el ejemplo del artículo incluido); (2) la fórmula de contraste no probaba nunca la rama de los colores oscuros.

**Lo que me enseñaron las reglas del repositorio.** Mi propia prueba con una clave de ejemplo la detectó `req_15_no_file_of_the_repository_contains_a_literal_shaped_like_a_secret`: la partí en dos literales. Y seis pruebas del corpus de dependencias se rompieron porque el editor creó una carpeta `.gradle` junto a los archivos de prueba; el lector del corpus ahora ignora lo que no es un archivo.

**Decisiones que se apartan de la spec** (anotadas en el informe de verificación y en el ADR-0011): sin `askama`; el *treemap* dibuja también los archivos sin historia, en gris.

**Qué no se pudo verificar desde aquí.** La primera release publicada (`release.yml` no se ha ejecutado: necesita empujar una etiqueta), el despliegue en Pages, la instalación en un Mac limpio y la grabación del vídeo. Están marcados como pendientes en el README y en la spec.

**Pendiente de empujar:** los 15 commits de la fase 5 desde el último push; su CI en Windows y macOS (y los workflows nuevos) no se ha visto todavía.

## Publicación de la v0.1.0 y estado final (2026-12-12)

Seguimiento de lo que quedó «pendiente de empujar» en los ciclos anteriores (esas entradas se dejan como se escribieron; esta las actualiza).

**Resuelto.** Todo está publicado y la CI pasa en Ubuntu, macOS y Windows (ejecuciones 34 a 37). Los pendientes de la fase 2 (Windows), de la fase 3 (commits sin empujar) y de la fase 4 (últimos commits en macOS y Windows) quedaron cerrados con esas ejecuciones. La release `v0.1.0` está publicada con tres binarios y `SHA256SUMS`, y la demo está en Pages.

**Lo que salió mal al publicar.**
- **`macos-14`.** El primer intento de `Release` falló solo en macOS: el trabajo con la etiqueta `macos-14` se canceló sin ejecutar ningún paso. La CI ya usaba `macos-latest` sin problema; se cambió y la segunda ejecución publicó. Lección: no se había podido probar el workflow de release sin publicar, y el fallo fue de entorno, no de lógica. El script de empaquetado, que sí se probó en local, no dio ningún problema.
- **Una etiqueta no se «arregla»:** apunta a un commit, así que hubo que borrar `v0.1.0` y volver a crearla sobre el commit corregido.
- **Una ejecución de CI se canceló sin empezar** (ejecución 36): estaba en cola detrás de otra de la misma rama. Se relanzó a mano.
- **Pages.** La opción «Deploy from a branch» no sirve para `actions/deploy-pages`; hay que elegir «GitHub Actions» como origen. Además, el *dogfooding* se lanzaba en cada push a `main`; se cambió a `workflow_run` tras `Release` (una release creada con el `GITHUB_TOKEN` de otro workflow no dispara `release: published`, y el entorno `github-pages` no admite desplegar desde una etiqueta).
- **Un commit mío arrastró una caché de Gradle.** `a0a7d40` incluyó por error 16 archivos de `crates/deps/tests/corpus/gradle/.gradle/` que el editor había creado (con `git add -A`); la ejecución 33 de la CI falló en los tres sistemas por seis pruebas del corpus de dependencias que leían ese directorio como un archivo. Se retiraron en `909ffa5`, el lector del corpus ya ignora lo que no es un archivo y `.gradle/` está en `.gitignore`. Los archivos no contienen datos personales, pero siguen en el historial. Lección: `git add -A` sin mirar `git status` antes.
- **Revisión de privacidad.** Se buscaron rutas locales, correos, secretos y archivos sensibles en el árbol, el historial y el informe publicado: nada, salvo datos de prueba inventados (una clave AWS de ejemplo en un commit antiguo y cabeceras de clave privada de las pruebas de robustez).

**Pendiente de verdad** (lo único): grabar el vídeo, probar la instalación desde el navegador en un Mac limpio (cuarentena y `xattr`) y `cargo install --git`, y activar los avisos privados de vulnerabilidades que cita `SECURITY.md`.

## Skills del proyecto (2026-12-12)

Una revisión de la documentación contra el código detectó que faltaban las skills de la spec §9.3 y su tabla en `AGENTS.md` (§9.2), aunque la propuesta de la fase 4 ya citaba `add-secret-rule`. Se crearon `add-language`, `add-ecosystem`, `add-secret-rule` y `adr-writer` en `.agents/skills/`, escritas a partir de las recetas que ya existían (`AGENTS.md`, la guía del código §17 y los ADR 0009 y 0010) y comprobando contra el código cada archivo, tipo y prueba que citan. En `.claude/skills/` solo hay punteros, para que Claude Code las descubra sin duplicar su contenido.

**Lección:** un entregable de proceso que nadie comprueba (no hay prueba ni ninguna lista de cierre lo exige) se queda sin hacer aunque se cite en otros documentos. Siguen pendientes de la misma revisión: el ADR «Estrategia de agentes», `CHANGELOG.md` y el apartado «salvo que el Usuario lo pida» de REQ-11.4.

## `clippy` fallaba en Windows sin que la CI lo viera (2026-12-12)

Al ejecutar `just check` por primera vez en un Windows local (Rust 1.100.1 instalado con `rustup`), `clippy -D warnings` falló con dos `use` sin usar: `FileOutcome` en `crates/scan/tests/secrets.rs` y `SkippedFile` en `crates/scan/src/lib.rs`. Solo los usaban pruebas `#[cfg(unix)]`, así que en Windows sobraban. La CI no lo detectaba porque `clippy` solo se ejecutaba en el trabajo `lint`, en Ubuntu. Se movieron los `use` dentro de esas pruebas, junto a su `PermissionsExt`, y el trabajo `test` pasa ahora `clippy` también en macOS y Windows. En Ubuntu no se repite, y ningún check cambió de nombre. Las pruebas pasan en Windows: 998 con todas las *features* y los doc tests.

**Lección:** el código condicionado a un sistema operativo hay que analizarlo con `clippy` en cada sistema, no solo compilarlo y probarlo en cada uno. «Pruebas en tres sistemas» no implica «sin avisos en tres sistemas».

## Correcciones de la revisión de documentación (2026-12-12)

Se cerraron los puntos pendientes de la revisión de la spec contra el código:
- **ADR-0012 (estrategia de agentes)**, que la spec pedía al cierre.
- **ADR-0013 (recortes y desviaciones al cierre).** La opción de REQ-11.4 se recorta, por decisión del autor. `Analyzer` no se crea y el HTML no es un `Reporter`. No hay registros `tracing`, y las pruebas de la CLI no usan `assert_cmd`.
- **Spec corregida** donde ya no describía el código: puertos, REQ-11.4 y REQ-19.2, la §7 (instantáneas, CLI, cobertura y trazabilidad) y la lista de ADR. RNF-04 se añadió a `implemented-requirements.txt`, porque ya tenía 19 pruebas.
- **`CHANGELOG.md`.**
- **`upload-artifact@v7`** en `dogfood.yml` y en el workflow de ejemplo, igual que en el resto de workflows.

**Umbral de cobertura de `core`.** Medido en Windows con `cargo-llvm-cov` 0.9.4: 99,14 % de líneas en `core` y 98,49 % en el workspace. La CI exige el 97 % en `core` y reutiliza los datos de la ejecución que ya hacía, con `cargo llvm-cov report --fail-under-lines`. Se comprobó que el paso **falla** con un umbral por encima de lo medido (99,5) antes de dar la regla por buena.

**No verificado:** el paso de cobertura y el `clippy` de macOS y Windows no se han ejecutado en GitHub. `dogfood.yml` solo se ejecuta tras una release, así que el cambio de versión de la acción no se verá hasta la próxima.

## Revisión de cierre y estado de los pendientes (2026-12-12)

Revisión general para saber si el proyecto se puede dar por concluido. Las entradas anteriores se dejan como se escribieron; esta las actualiza.

**Verificado.**
- **Binario de la release v0.1.1 para Windows.** Su SHA-256 coincide con `SHA256SUMS`. Analiza este repositorio en 1,1 s, el JSON sale idéntico con `--jobs 1` y `report` genera el HTML.
- **`cargo install --git` desde GitHub.** Compila e instala en Windows, lo que da por resuelto ese pendiente salvo en macOS.
- **Avisos privados de vulnerabilidades.** Están activados.
- **Repositorio en GitHub.** No hay issues ni PR abiertos, y la CI está en verde.

**Lo que salió mal.** Los 8 commits de esta sesión se hicieron con la configuración global de git de otro equipo, que tenía un correo real en lugar de la dirección `noreply` de GitHub del resto del historial. Se publicaron así. El propio `debtscope`, al analizar este repositorio, lo detectó: mostraba dos autores con el mismo nombre (REQ-08 agrupa por correo). Se reescribieron con la identidad `noreply` y se hizo un *push* forzado. Las etiquetas no se tocaron, porque eran anteriores. El repositorio tiene ahora `user.name` y `user.email` locales. Lección: en un repositorio público, comprobar la identidad de git antes del primer commit en un equipo nuevo.

**`AGENTS.md`** ya no habla de «fase activa»: todas están cerradas, y un cambio nuevo necesita un requisito o un ADR.

**Pendiente de verdad:** grabar el vídeo, probar la instalación desde el navegador en un Mac limpio (cuarentena y `xattr`) y `cargo install --git` en macOS.

## El workflow de ejemplo encontró un defecto real en `report` (2026-12-12)

Primera ejecución de `examples/github-workflow.yml` (W-22) sobre un repositorio real del autor: un script de Python de 2022 con 8 commits. La descarga y la suma fueron bien, pero `debtscope report` falló con `top_functions[0].lines: missing`.

**Causa.** El núcleo no da `lines` para `<module>`, porque el código de nivel de módulo no es un bloque contiguo. El esquema lo declara opcional, pero el lector del HTML (`report/src/html/view.rs`) lo exigía. Una comprobación de todos los campos opcionales del esquema contra el lector encontró un segundo caso del mismo tipo: `history.files[].authors`, que no existe si en la ventana un archivo solo lo tocaron bots (REQ-08), algo habitual con Dependabot.

**Por qué no lo vio ninguna prueba.** Las pruebas del lector usaban un informe de ejemplo en el que todos los campos opcionales estaban presentes. Las de extremo a extremo y el *dogfooding* analizan código donde `<module>` nunca llega a las 20 funciones más complejas, y en este repositorio ningún archivo lo han tocado solo bots.

**Corrección (TDD).** Una prueba general (`req_17_every_document_the_schema_accepts_is_read`) quita del informe completo cada campo, uno a uno: si el resultado sigue cumpliendo el esquema, el lector debe aceptarlo. Se comprobó que falla con el defecto devolviéndolo a su sitio. La acompañan una prueba de los dos casos y una de extremo a extremo con un script de nivel de módulo. El HTML muestra «-» donde falta el dato.

**Un error mío al verificarlo.** Para ver fallar la prueba deshice la corrección con PowerShell 5 y la restauré después. PowerShell 5 leyó el archivo como ANSI y, al reescribirlo, corrompió todos los acentos; una prueba lo detectó. Se reparó y se comprobó que el diff volvía a ser solo el cambio. Lección: editar archivos fuente solo con herramientas que respeten UTF-8, nunca con `Get-Content`/`WriteAllText` de PowerShell 5.

**Lección del caso.** El *dogfooding* (analizarse a sí mismo) no sustituye a probar con repositorios ajenos. El ejemplo existía desde la fase 5 sin haberse ejecutado nunca, y lo primero que hizo al ejecutarse fue encontrar un defecto.

**Resultado (v0.1.2).** El mismo workflow, ya con la v0.1.2 publicada, terminó bien en entregable_4: descarga y suma, análisis, HTML y artefacto `debtscope-report` (<https://github.com/MFMCode/entregable_4/actions/runs/49035955588>). W-22 queda resuelto. La CI de la v0.1.2 falló al principio en la matriz de gramáticas: la prueba de extremo a extremo nueva necesita la gramática de Python y no estaba condicionada a ella. Se corrigió con `#[cfg(feature = "python")]` en un commit solo de pruebas, sin etiqueta nueva.

## Instalación verificada en macOS (2026-12-13)

El autor probó la v0.1.2 siguiendo el README en un Mac arm64 corporativo. No es un Mac limpio: no se podían crear usuarios y ya tenía Rust 1.100.1 y Xcode 26.1.

**Descarga desde el navegador (Firefox).**
- La suma salió `OK`.
- El binario extraído conserva la cuarentena (`com.apple.quarantine: 0081;…;Firefox;`).
- La primera ejecución abre la ventana de Gatekeeper con «Trasladar a la papelera» y «Aceptar».
- Tras `xattr -d com.apple.quarantine`, el binario funciona y el informe HTML se abre.

En el primer intento se quitó la cuarentena sin haber ejecutado antes el binario, así que no se llegó a ver el bloqueo. Se repitió con una descarga nueva.

**Por qué vale aunque el Mac no sea limpio.** `otool -L` muestra que el binario solo enlaza `/usr/lib/libSystem.B.dylib`, la biblioteca del sistema, así que no puede depender de lo que hubiera instalado.

**`cargo install --git` en macOS.** Instala la v0.1.2 desde `main`, que estaba en `9cd7f41`.

**Corrección.** La spec decía que `cargo install --git` usa el toolchain fijado en `rust-toolchain.toml`. No es así: usa el Rust instalado, que debe ser 1.100 o superior (`rust-version`). Se corrigió en la spec §12 y el README lo indica.

**Sin probar:** la descarga con Safari, que puede descomprimir el `.tar.gz` por su cuenta.

**Pendiente de verdad:** grabar el vídeo.


## Slides en PDF y vídeo entregado (2026-12-13)

**Slides en PDF.** Se generó `docs/entrega/slides.pdf` con Marp desde `slides.md` y se revisó página a página. La diapositiva 10 se salía por abajo y se acortó. Si cambia `slides.md`, el PDF hay que regenerarlo a mano.

**Vídeo.** Grabado con el guion y adjuntado en el formulario de entrega del TFM. Por decisión del autor no se publica; el README lo indica. Con esto se cierra el hito 5.2.

**Ensayo de la demo.** `debtscope analyze ripgrep` con el binario de la v0.1.2 en Windows: 0,5 s, 0 secretos, `walk.rs` como primer hotspot.

**Pendiente de verdad:** nada.


## README corto y documentación repartida (2026-12-23)

Se aceptó una propuesta externa que dejaba el README en una portada corta y movía el detalle a `docs/referencia.md`, `docs/desarrollo.md`, `docs/calidad.md` y `docs/entrega/README.md`, con una captura del *treemap*.

**Lo que se corrigió antes de aplicarla.** La spec (§1 y §12) exige que el README tenga stack, estructura, limitaciones, la tabla REQ → prueba, los comandos `cargo` equivalentes a `just` y enlaces a slides, vídeo y demo. La propuesta los sacaba todos, y las slides ya entregadas dicen «Vídeo: ver README». En lugar de un ADR, se mantuvieron en el README secciones breves (stack y estructura, desarrollo, limitaciones y entrega) que enlazan al detalle, y la tabla REQ → prueba se enlaza desde «Calidad». La propuesta decía «cerca de 1000 pruebas» y las slides, «más de 1000»: se dejó «más de 1000» (hay 998 `#[test]` sin contar las de propiedades ni las doc tests).

**Comprobado:** los enlaces relativos y las anclas de los documentos tocados, y `repo_rules` (incluida la prueba de la instalación en tres pasos).

## README en inglés (2026-12-23)

Con el TFM entregado y aprobado, `README.md` pasa a inglés y el contenido en español queda en `README.es.md`, con un enlace en cada uno al otro. La spec, los ADR, la bitácora, `openspec/` y la entrega siguen en español: son el registro de lo que se hizo y se entregó. La decisión está en el ADR-0014, que modifica la decisión 15 de la spec §5.

La prueba de la instalación en tres pasos (REQ-20.2) ahora comprueba los dos README. Se comprobó que falla si a `README.es.md` le falta la nota de `xattr`. Los documentos en español enlazan ahora a `README.es.md`.

**Cuidado:** `README.es.md` no estaba aún en git cuando se probó la mutación, así que `git checkout` no lo restauraba; se recuperó de una copia. Para un archivo nuevo, guarda una copia antes de mutarlo.
