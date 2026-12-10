# Diseño: fase 2

## 1. Estructura de crates

| Crate | Paquete | Contenido nuevo | Dependencias |
|---|---|---|---|
| `crates/core` | `debtscope-core` | Tiempo, tipos de historia y puerto `HistorySource`, ventana, churn, percentiles y cuadrantes, autores, acoplamiento, exclusiones, `build_history` | `serde` y `thiserror` (sin cambios) |
| `crates/history` (nuevo) | `debtscope-history` | Adaptador `GitCli` (y después `Gix`), analizador de la salida de `git log`, ayudante de pruebas con repositorios sintéticos | `debtscope-core`; `gix` solo si pasa el punto de decisión |
| `crates/scan` | `debtscope-scan` | Marca `generated` por archivo | sin cambios |
| `crates/report` | `debtscope-report` | Bloque `history` en JSON y terminal | sin cambios |
| `crates/cli` | `debtscope-cli` | Opciones de historia y conexión | `debtscope-history` |

- El puerto vive en `core` (lo define el núcleo; lo implementa la infraestructura, ADR-0002). La regla «un `trait` nuevo exige dos implementaciones reales o un doble de pruebas necesario» se cumple con `GitCli` y un doble en memoria para las pruebas de la CLI; `Gix` es la segunda real.
- `core` sigue dependiendo solo de `serde` y `thiserror`. Las fechas se calculan con aritmética propia (sección 2) para no añadir `chrono` ni `time`.

## 2. Tiempo (`core::time`)

Todo instante es un `i64` de segundos Unix en UTC.

- `civil_from_unix(i64) -> (year, month, day, h, m, s)` y `unix_from_civil(..)`, con el algoritmo de días civiles de Howard Hinnant (sin tablas ni bucles por año).
- `format_rfc3339(i64) -> String` con la forma `AAAA-MM-DDTHH:MM:SSZ`.
- `parse_date("AAAA-MM-DD") -> Result<i64, TimeError>` valida mes y día (incluidos bisiestos).
- Propiedad: `unix_from_civil(civil_from_unix(t)) == t` para el intervalo de años 1970–2200.

## 3. Ventana (`core::window`)

```rust
pub enum WindowRequest { Auto, Range { since: Option<i64>, until: Option<i64> } }
pub struct WindowParams { pub request: WindowRequest, pub min_commits: usize /*100*/, pub max_commits: usize /*5000*/ }
pub enum WindowReason { Last12Months, ExtendedToMinCommits, WholeHistory, CappedAtMaxCommits, UserRange }
pub struct Window { pub since: i64, pub until: i64, pub reason: WindowReason }
pub fn select_window<'a>(commits: &'a [Commit], params: &WindowParams) -> Option<(Window, Vec<&'a Commit>)>
```

Los commits se ordenan por `(tiempo desc, id)`. «12 meses» son **365 días** (31 536 000 s): es una constante, no depende del calendario.

**`Auto`** (`fin` = tiempo del commit más reciente; `n12` = commits con tiempo ≥ `fin − 365 d`):

| Condición | Commits usados | `since` | Motivo |
|---|---|---|---|
| `n12 > max_commits` | los `max_commits` más recientes | tiempo del último de ellos | `CappedAtMaxCommits` |
| `n12 ≥ min_commits` | los `n12` | `fin − 365 d` | `Last12Months` |
| `total ≥ min_commits` | los `min_commits` más recientes | tiempo del último de ellos | `ExtendedToMinCommits` |
| otro caso | todos | tiempo del más antiguo | `WholeHistory` |

**`Range`**: `until` = el indicado (día completo, hasta las 23:59:59) o el commit más reciente; `since` = el indicado o `until − 365 d`; se usan los commits del intervalo, con el tope `max_commits` (motivo `CappedAtMaxCommits` si se supera) y **sin** ampliar hasta el mínimo; motivo `UserRange`.

Lista vacía → `None` (el llamador informa `no_commits`).

## 4. Tipos de historia y puerto (`core::history`)

```rust
pub struct Commit { pub id: String, pub time: i64, pub author: Author, pub files_changed: usize, pub changes: Vec<FileChange> }
pub struct Author { pub name: String, pub email: String }
pub struct FileChange { pub path: String, pub previous_path: Option<String>, pub added: u64, pub deleted: u64 }

pub struct HistoryQuery { pub since: Option<i64>, pub until: Option<i64>, pub max_commits: usize, pub max_files_per_commit: usize }
pub enum HistoryError { NotARepository, GitNotFound, NoCommits, Unusable(String) }
pub trait HistorySource { fn commits(&self, query: &HistoryQuery) -> Result<Vec<Commit>, HistoryError>; }
```

**Contrato del puerto** (lo comprueban las pruebas de cada adaptador):
1. Devuelve **solo commits sin merges**, con tiempo del `committer`, como máximo `max_commits` y dentro de `[since, until]` si se indican. No garantiza orden: `core` ordena.
2. `files_changed` es el número real de archivos del commit. `changes` solo se rellena si `files_changed ≤ max_files_per_commit`; en otro caso va vacía. Así la memoria no depende de los commits masivos (RNF-02) y `core` los reconoce.
3. Las rutas son relativas a la carpeta analizada y con `/` (`--relative`); las de renombrado llevan `previous_path`.
4. Los archivos binarios cuentan como cambio con `added = deleted = 0`.
5. Nombre y email de autor ya pasan por `.mailmap`. El mensaje **nunca** se lee.
6. Los errores no fatales (`NotARepository`, `GitNotFound`, `NoCommits`, `Unusable`) se convierten en «historia no disponible» y no detienen el análisis.

## 5. Exclusiones (`core::exclude`) y tipo de lenguaje

```rust
pub fn is_excluded_path(path: &str) -> bool;        // ruta y nombre (sección 4.2, punto 4)
pub fn is_generated_text(text: &str) -> bool;       // cabecera: primeras 10 líneas
pub enum LanguageKind { Code, Data }                // campo nuevo de LanguageSpec
```

- **Por ruta:** algún componente de directorio es `node_modules`, `vendor`, `dist`, `build` o `target`. **Por nombre:** `Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `poetry.lock`, `uv.lock`, `*.min.js`, `*.min.css`.
- **Por cabecera:** las 10 primeras líneas contienen, respetando mayúsculas, `@generated`, `DO NOT EDIT` o `Code generated`. Se calcula en `scan` (`process_file`) y se guarda en `FileOutcome::Analyzed { generated }` y en `FileMetrics.generated` (se omite del JSON si es `false`). El conteo de líneas no cambia, así que el oráculo de `tokei` sigue igual.
- **Tipo:** `Data` para Markdown, JSON, YAML y TOML; `Code` para el resto (incluidos HTML, CSS, Shell, Dockerfile y Makefile).
- Un archivo **elegible para hotspots** es `Code`, no generado y no excluido por ruta o nombre. Los **excluidos por ruta, nombre o cabecera** tampoco cuentan para autores ni acoplamiento; los de tipo `Data` sí cuentan para autores y acoplamiento, pero no para el ranking.

## 6. Churn (`core::churn`)

1. Se parte de los commits de la ventana, ordenados de más reciente a más antiguo.
2. Los de `files_changed > max_files_per_commit` se descartan y se cuentan (`discarded_too_large`).
3. **Renombrados:** se recorre del más reciente al más antiguo con un mapa `alias: BTreeMap<String, String>`. Para cada cambio, `actual = alias[path]` o `path`; si trae `previous_path`, se anota `alias[previous_path] = actual`. Así los cambios anteriores a un renombrado se atribuyen al nombre actual, también con renombrados encadenados.
4. Solo se conservan las rutas que existen en el recorrido y no están excluidas. Lo demás (borrados, fuera del árbol) se ignora.
5. Por archivo: `commits`, `added`, `deleted` y `churn = Σ (added + deleted) × 0,5^(edad / vida_media)`, con `edad = (fin_de_ventana − tiempo) / 86 400` en días, nunca negativa. La suma se hace en el orden fijo del punto 1 y el resultado se **redondea a 9 cifras significativas** (no a decimales fijos: con la vida media de 90 días, un cambio de hace años pesa menos de 1e-6 y se convertiría en cero, empatando todos los archivos de un repositorio dormido; lo midió el repaso sobre un repositorio real, ver `docs/bitacora.md`).
6. Un archivo con el mismo commit tocado dos veces por un renombrado se cuenta una vez por commit (se agrupan los cambios del commit por ruta actual).

Propiedades: la vida media de 90 días da peso 0,5 a 90 días y 0,25 a 180; el churn ponderado nunca supera al bruto; el churn es monótono respecto a añadir un cambio positivo.

## 7. Percentiles, score y cuadrantes (`core::hotspot`)

```rust
pub enum Complexity { Structural(u64), Approximate(u64) }   // JSON: {"kind": "approximate", "value": 120}
pub enum Quadrant { Hotspot, ActiveSimple, ComplexStable, Stable }
pub fn percentile_ranks(values: &[f64]) -> Vec<f64>
```

- **Rango percentil de rango medio:** `p = (menores + 0,5 × iguales) / n`, con los valores redondeados a 9 cifras significativas para que los empates sean estables. Está siempre en (0, 1), un solo archivo da 0,5 y los empates reciben el mismo valor. Con ceros en el churn, `p` nunca supera 0,5, por lo que **un archivo sin cambios jamás llega al umbral**.
- **Población:** todos los archivos elegibles (también los de churn 0), para que el percentil refleje su posición real en el repositorio.
- **Complejidad en la fase 2:** `Approximate(líneas_de_código)` para todos. `percentile_ranks` se aplica **por grupo de variante** (`Structural` y `Approximate` por separado); con un solo grupo da el ranking global.
- `score = churn_p × complexity_p`.
- **Cuadrante** (umbral 0,90 por defecto, cambiable con `--hotspot-threshold`; la calibración inicial con 0,75 daba el 15–19 % de hotspots): ambos altos → `Hotspot`; solo churn → `ActiveSimple`; solo complejidad → `ComplexStable`; ninguno → `Stable`.
- **Motivo en texto** (RNF-06), con etiquetas en inglés en un único módulo. Ejemplo: `churn percentile 0.97 >= 0.9 and complexity percentile 0.94 >= 0.9 (lines of code, approximate)`.

## 8. Autores (`core::authors`)

- **Identidad:** email en minúsculas (tras `.mailmap`). **Nombre mostrado:** el más frecuente de esa identidad en la ventana, con desempate por orden alfabético.
- **Bots:** nombre o email que contiene `[bot]`, o nombre en minúsculas igual a `dependabot`, `renovate` o `github-actions`. No cuentan como autores (sí cuentan para el churn).
- **Por archivo** (commits usados, sin bots): `count`, `top` (nombre), `top_share = commits_del_principal / commits_totales` y `bus_factor`: el menor `k` tal que los `k` autores con más commits suman al menos el 80 % (comparación con enteros: `acumulado × 10 ≥ total × 8`). Orden: commits descendentes e identidad.
- **Global:** los 20 autores con más commits (`authors.top`), con `commits` y `files`, y `authors.total`.
- **Anonimización:** `author-N`, con `N` por commits descendentes y desempate por identidad. Los emails nunca salen de `core` hacia el informe: el tipo del informe **no tiene** campo de email.

## 9. Acoplamiento (`core::coupling`)

- Entrada: commits usados, con rutas actuales y filtradas (sección 6) y deduplicadas por commit.
- `commits_X` = commits usados que tocan X. **Poda:** solo se forman parejas entre archivos con `commits_X ≥ min_shared` (5), porque una pareja no puede compartir más de lo que tiene cada uno. Con 50 archivos por commit como máximo, el coste por commit es de 1225 parejas.
- Contadores en un `HashMap<(u32, u32), u32>` con identificadores enteros por ruta, y salida **ordenada**, por lo que el orden de iteración del mapa no afecta al resultado.
- `shared ≥ 5` y `degree = shared / ((commits_A + commits_B) / 2) ≥ 0,30`.
- `cross_directory = carpeta_padre(A) != carpeta_padre(B)`.
- El informe incluye las 100 primeras parejas ordenadas por `degree`, `shared` y rutas, y `pairs_total`. Cada pareja se guarda con `a < b` (orden de ruta).

## 10. Ensamblado (`core::history_report`)

```rust
pub struct HistoryOptions { pub window: WindowParams, pub max_files_per_commit: usize, pub half_life: HalfLife,
                            pub anonymize_authors: bool, pub hotspot_threshold: f64, pub coupling: CouplingParams }
pub fn build_history(files: &[FileMetrics], commits: &[Commit], options: &HistoryOptions) -> History
```

Es **pura** y no depende del orden de `commits` ni de `files`. `Report.history` es siempre un `History` (`build_report` lo deja como `Unavailable { Disabled }` y quien calcula la historia lo sustituye). `HalfLife` es un tipo validado: un número finito mayor que cero.

```rust
#[serde(tag = "status", rename_all = "snake_case")]
pub enum History { Unavailable { reason: UnavailableReason }, Available(HistoryReport) }
pub enum UnavailableReason { Disabled, NotARepository, GitNotFound, RepositoryUnusable, NoCommits }
```

`HistoryReport`:

```
window:   { since, until (RFC 3339), reason, half_life_days }
commits:  { used, discarded_too_large, max_files_per_commit }
quadrants:{ hotspot, active_simple, complex_stable, stable }       // sobre archivos elegibles
files:    [ { path, commits, added, deleted, churn,
              authors: { count, top, top_share, bus_factor },
              hotspot?: { complexity, complexity_percentile, churn_percentile, score, quadrant, reason } } ]
authors:  { total, top: [ { name, commits, files } ] }
coupling: { pairs_total, pairs: [ { a, b, shared, commits_a, commits_b, degree, cross_directory } ] }
```

- `files` solo contiene archivos con al menos un commit en la ventana, ordenados por `score` descendente (los que no tienen `hotspot`, al final), después por `churn` y por ruta.
- Los reales (`f64`) hacen que `Report` deje de implementar `Eq` (solo `PartialEq`).
- `schema_version = 2` y `docs/report-schema.json` se actualiza a la vez (ADR-0004).

## 11. Adaptador `git` CLI (`debtscope-history`)

```
git -C <ruta> -c core.fsmonitor=false -c core.quotepath=false -c diff.external= \
    -c log.showSignature=false -c diff.renameLimit=1000 \
    log --no-merges --full-history --no-ext-diff --no-textconv --no-show-signature \
    --numstat -z -M --relative \
    --format=%x1e%H%x1f%ct%x1f%aN%x1f%aE \
    [--since=<n>] [--until=<n>] [-n <max>] -- .
```

- **Sin shell:** `std::process::Command` con argumentos separados. Entorno: `GIT_CONFIG_GLOBAL` apunta al dispositivo nulo del sistema, `GIT_CONFIG_NOSYSTEM=1`, `GIT_PAGER=cat`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`, y se quitan las variables que redirigen `git` a otro repositorio (`GIT_DIR`, `GIT_WORK_TREE`…).
- **Sin red:** `GIT_NO_LAZY_FETCH=1` (Git 2.44 o posterior) y `GIT_ALLOW_PROTOCOL=none` (versiones anteriores). Sin ellos, `git log --numstat` sobre un clon parcial (`--filter=blob:none`) descarga los blobs que faltan del remoto y escribe paquetes en el repositorio analizado; la historia queda «no disponible».
- **`--full-history`:** sin él, con una ruta, `git` oculta los commits de ramas cuya fusión descartó el resultado, y `gix` no.
- **`diff.renameLimit=1000`:** una configuración hostil podría subirlo y volver cuadrática la detección de renombrados de un commit enorme.
- **Sin límite de tiempo:** un repositorio hostil puede hacer que `git` tarde mucho; el análisis espera. Es una limitación conocida (ver `verify-report.md`).
- **Sin mensajes:** el formato no incluye `%s` ni `%b`. Las separaciones usan `0x1e` y `0x1f`, que no pueden aparecer en nombres de Git.
- **Streaming:** la salida se analiza línea a línea con un `BufRead`; un commit con más archivos que el límite conserva el recuento y descarta la lista. La función `parse_log` es pura sobre `impl BufRead` y se prueba con muestras escritas a mano y con salida real.
- **Errores:** código 128 con «not a git repository» → `NotARepository`; ejecutable ausente → `GitNotFound`; «dubious ownership» u otro fallo → `Unusable(mensaje)`; salida vacía → `NoCommits`. El mensaje de `Unusable` se recorta a una línea y 200 caracteres.
- **Rutas no UTF-8:** se convierten con pérdida, con la misma limitación que el recorrido (ver `docs/bitacora.md`).
- **Ayudante de pruebas:** `TestRepo` (módulo `testing`, activado por la *feature* `testing`, usada como dependencia de desarrollo por `cli`) crea un repositorio con `git init`, identidad y fechas fijas por variables de entorno y un método `commit(fecha, autor, cambios)`. Sin reloj ni identidad del usuario.

## 11 bis. Rutas y normalización Unicode

Git guarda los nombres compuestos (NFC) y el sistema de archivos puede devolverlos descompuestos (NFD, por ejemplo en macOS con nombres creados por otras herramientas). `core::history::path_key` normaliza a NFC (con atajo para ASCII) y es la clave con la que `resolve_commits` y `build_history` comparan las rutas de la historia con las del recorrido; el informe siempre muestra el nombre del disco. Sin ello, la historia de `ü.rs` no encontraba el archivo y se perdía en silencio. Obliga a una dependencia nueva en `core` (`unicode-normalization`, MIT o Apache-2.0, pura y sin E/S).

## 12. Adaptador `gix` (sujeto a punto de decisión)

1. **Spike (T-14):** con `gix`, recorrer los commits sin merges de un repositorio sintético, sacar autor con `.mailmap`, comparar árboles con detección de renombrados y contar líneas añadidas y borradas (diferencia de blobs).
2. **Criterio de continuar:** el resultado coincide con `GitCli` en el repositorio sintético del escenario F2-SC-16 en un día de trabajo. Si no, se abandona, se registra el motivo en el ADR de acceso a Git y se aplica el orden de recorte de la spec.
3. **Si continúa:** `Gix` implementa el mismo puerto y el mismo contrato; la prueba diferencial compara las listas de commits campo a campo y el informe byte a byte; el benchmark compara tiempo y memoria sobre un repositorio real. El adaptador por defecto solo cambia si el benchmark lo justifica.

## 13. CLI

```
debtscope analyze [PATH] [--format terminal|json] [--jobs N] [--max-file-size BYTES] [--hidden]
    [--no-history] [--since AAAA-MM-DD] [--until AAAA-MM-DD] [--max-commits N]
    [--half-life DÍAS] [--max-files-per-commit N] [--hotspot-threshold P] [--anonymize-authors]
    [--git-backend git|gix]
```

- Valores por defecto: ventana `auto`, `--max-commits 5000`, `--half-life 90`, `--max-files-per-commit 50`.
- Errores de uso (código 2): fecha mal escrita, `--since` posterior a `--until`, y cero en `--max-commits`, `--half-life` o `--max-files-per-commit`.
- La CLI pide al adaptador `max_commits + 1` commits y a la ventana el tope `max_commits`: con exactamente el tope, la ventana no puede saber si había más, y no indicaría `capped_at_max_commits`. Lo detectó la prueba de extremo a extremo de `--max-commits`.
- La historia no disponible **no** cambia el código de salida (0); se escribe una línea en la salida de error con el motivo, salvo con `--no-history`.
- La historia se pide **después** del recorrido, en secuencia. Lanzarla en un hilo aparte mientras se recorre queda como mejora que se decide con la medición de T-12.

## 14. Terminal

Tras la tabla de lenguajes de la fase 1: ventana (con su motivo) y commits usados y descartados; los 10 primeros hotspots (`score`, churn, líneas, percentiles, cuadrante); recuento por cuadrante; los 10 autores con más commits; las 10 parejas de carpetas distintas con más acoplamiento. Texto plano, etiquetas en inglés, sin colores. Las pruebas usan instantáneas (`insta`).

## 15. Estrategia de pruebas

| Nivel | Qué | Dónde |
|---|---|---|
| Unitarias | Una prueba por regla y por escenario F2-SC-01 a 14 sobre listas de commits construidas a mano | `core` |
| Propiedades (`proptest`) | Fechas ida y vuelta; el percentil está en (0, 1) y es monótono; el churn es monótono; el resultado de `build_history` no depende del orden de commits ni de archivos; simetría del acoplamiento; la ventana `auto` nunca devuelve una lista vacía si hay commits | `core` |
| Analizador | Muestras de `git log` escritas a mano, con nombres con comillas, tabuladores, saltos de línea y renombrados con `-z` | `history` |
| Adaptador real | Repositorios sintéticos: merge, commit masivo, binario, renombrado, `.mailmap`, bot, subcarpeta, vacío, no es repositorio, configuración hostil (F2-SC-17) | `history` |
| Esquema | JSON contra `docs/report-schema.json` y deformaciones del bloque `history` | `report` |
| Extremo a extremo | Binario con repositorio sintético, `--jobs 1` frente a `8`, opciones y códigos de salida | `cli` |
| Oráculo independiente | Los 10 archivos con más commits frente a `git log --name-only` (F2-SC-19) y receta `just oracle-history` | `history` y `justfile` |
| Diferencial | `GitCli` frente a `Gix` (F2-SC-16) | `history` |
| Mutación | `cargo mutants` por módulo nuevo, sin supervivientes (o equivalentes justificados) | todos |
| Benchmark | `criterion` con `build_history` sobre una historia sintética de 5000 commits y medición del adaptador en repositorios reales (tiempo y memoria) | `core`, `history` |

- Las pruebas que crean repositorios requieren `git` en el `PATH` (está en los tres sistemas de la CI). Si no está, fallan con un mensaje claro, no se omiten en silencio.
- Las pruebas de configuración hostil son solo Unix (programa externo de shell).

## 16. Trazabilidad

Al cerrar la fase se añaden a `docs/implemented-requirements.txt`: REQ-06, REQ-07, REQ-08 y REQ-09. Si `gix` se abandona, REQ-06 se añade igualmente, con su apartado 6 marcado como parcial en el `verify-report.md` y en la spec. REQ-11 (apartados 2 y 4) se implementa de forma parcial y se añade a la lista en la fase 3, cuando exista la variante `Structural`.

## 17. Decisiones tomadas y por qué

| Decisión | Alternativa descartada | Motivo |
|---|---|---|
| Fecha del `committer` | Fecha del autor | Coincide con `--since`, `--until` y el orden de recorrido de Git; la del autor no es monótona tras un *rebase* |
| Percentil de rango medio | Percentil con `(rango − 1)/(n − 1)` | Siempre en (0, 1), definido con un solo archivo y los ceros nunca alcanzan el umbral |
| `score = churn_p × complexity_p` | `churn × complejidad` crudo (Tornhill) | Los percentiles son comparables y explicables; el producto crudo lo domina el archivo más grande |
| Complejidad por líneas en la fase 2 | Esperar a la fase 3 | Sin ella no hay hotspot ni hito 2.1; la variante `Structural` entra sin cambiar el cálculo |
| El adaptador filtra merges y masivos | Filtrarlos en `core` | Acota la memoria; el contrato del puerto lo comprueba cada adaptador |
| `--relative` | Rutas del repositorio entero | Las rutas coinciden con el recorrido y la historia se limita a lo analizado |
| Aritmética de fechas propia | `chrono` o `time` | `core` solo admite `serde` y `thiserror`; es un algoritmo corto con propiedades comprobables |
| `git` sin leer mensajes y con entorno limpio | Formato por defecto | El repositorio es entrada no confiable (SC-09, RNF-04) |
| JSON v2 con `additionalProperties: false` | Campo opcional sin subir versión | Mantiene el contrato de ADR-0004 |
| `gix` tras un *spike* con criterio de abandono | Comprometerse a `gix` desde el principio | Es el punto de mayor incertidumbre y el primero del orden de recorte |
| Historia en secuencia tras el recorrido | En paralelo desde el principio | Más simple; se mide y solo se paraleliza si compensa |
