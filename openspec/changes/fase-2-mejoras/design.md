# Diseño: mejoras de la lectura de historia

## 1. Lectura acotada (`core::fetch`)

```rust
pub fn fetch_commits(
    source: &dyn HistorySource,
    window: &WindowParams,
    max_files_per_commit: usize,
) -> Result<Vec<Commit>, HistoryError>
```

Sustituye a `AnalyzeArgs::history_query` de la CLI. Pide al puerto el **mínimo conjunto que contiene** los commits que `select_window` va a elegir; después `build_history` aplica exactamente la misma lógica que antes.

**Convención del `+1`.** Siempre se pide un commit más que el tope (`max_commits + 1`): con exactamente el tope, la ventana no sabría si había más y no indicaría `capped_at_max_commits` (lo detectó la prueba de `--max-commits` en la fase 2). Esa convención pasa de la CLI a esta función.

**`WindowRequest::Auto`** (`min_eff = min(min_commits, max_commits)`):

1. **Apoyo:** una consulta con `max_commits = 1` y sin fechas da el instante `t` del commit más reciente. Sin commits (`NoCommits`) o con cualquier error, se devuelve tal cual.
2. **Año:** una consulta con `since = t − 365 d` y `max_commits + 1`. Contiene todo lo que `select_window` necesita si el año tiene al menos `min_eff` commits o más del tope. Aunque con relojes desordenados el commit de apoyo no sea el más reciente, `t ≤ newest`, así que el intervalo pedido es un **superconjunto** del que usa la ventana.
3. **Ampliación:** si la consulta del año devuelve menos de `min_eff` commits, una tercera consulta sin fecha con `max_commits = min_eff` da los `min_eff` más recientes (o todos, si hay menos): lo mismo que habría elegido la lectura completa.

**`WindowRequest::Range { since, until }`:** `since` y `until` se pasan al puerto como antes. Si falta `since`, se usa `until − 365 d`, que es lo que hace `range_window`; si faltan los dos, se usa el instante de apoyo en lugar de `until`.

**Diferencia deliberada.** Con `Range { since: None, until: Some(u) }` y sin commits en `[u − 365 d, u]`, la lectura completa devolvía los commits anteriores y `range_window` los descartaba: historia «disponible» con 0 commits. La lectura acotada recibe `NoCommits` del adaptador, como con cualquier intervalo vacío. La propiedad trata «ventana sin commits» como `NoCommits` en los dos lados.

**Verificación.** Una propiedad (`proptest`) construye historias aleatorias y compara `select_window(todos)` con `select_window(fetch_commits(InMemoryHistory))` para cualquier `min`, `max` y solicitud: la ventana y los identificadores de los commits en orden deben coincidir. Una segunda prueba cuenta las consultas y sus parámetros en los escenarios F2M-SC-01 a 05.

## 2. `mailmap`

- **`git`:** `-c mailmap.file= -c mailmap.blob=`. Comprobado con `git` 2.50: el valor vacío anula la configuración del repositorio y no emite avisos. El `.mailmap` del árbol de trabajo sigue aplicándose (y `git` rechaza uno que sea un enlace simbólico).
- **`gix`:** deja de llamar a `repo.open_mailmap()`, que lee también `mailmap.file` y `mailmap.blob`. Lee `.mailmap` en la raíz del árbol de trabajo con `symlink_metadata` (un enlace simbólico o un archivo que no es regular se ignoran), con un límite de 4 MiB, y lo interpreta con `gix::mailmap::Snapshot::from_bytes`.
- Prueba diferencial: con configuración hostil, los dos adaptadores devuelven el mismo nombre; control con `git log` sin la defensa.

## 3. Límite de tiempo

```rust
HistoryError::TimedOut(Duration)          // Display: "reading the history took longer than N s"
UnavailableReason::TimedOut               // JSON: "timed_out"; terminal: "timed out"
GitCli::with_timeout(Option<Duration>)
Gix::with_timeout(Option<Duration>)
```

**`git`.** El hilo principal espera con `recv_timeout` un canal por el que un hilo lector envía el resultado de `parse_log`. Si el plazo vence, mata el proceso (`child.kill()`) y lo recoge (`wait`); el hilo lector ve el final de la salida y termina; se devuelve `TimedOut`. No hay `Mutex` ni espera activa. Lo leído hasta entonces **se descarta**. Los plazos sin límite (`None`) usan `recv()`.

**`gix`.** Es una biblioteca en el mismo proceso: no se puede interrumpir, así que el plazo se comprueba **entre commits**. Un solo commit enorme puede superarlo (limitación documentada).

**CLI.** `--git-timeout SEGUNDOS`, entero sin signo; por defecto 120; 0 desactiva. La salida de error añade la sugerencia de `--max-commits`, `--since`, `--git-timeout` o `--no-history` solo para este motivo. El código de salida sigue siendo 0.

**Esquema.** `docs/report-schema.json` añade `timed_out` al `enum` de `historyUnavailable.reason`; `schema_version` sigue en 2.

## 4. Estrategia de pruebas

| Nivel | Qué | Dónde |
|---|---|---|
| Propiedad | La lectura acotada es equivalente a la completa | `core::fetch` |
| Unitarias | Consultas exactas de los escenarios F2M-SC-01 a 05 con un espía del puerto | `core::fetch` |
| Adaptador `git` | Un `git` de mentira (script) que no termina o que escribe commits y después se cuelga; comprobación de que el proceso muere | `history` (solo Unix) |
| Adaptador `gix` | Plazo cero y plazo desactivado | `history/tests/differential.rs` |
| `mailmap` | Configuración hostil con control, enlace simbólico, `.mailmap` normal; los dos adaptadores | `history` |
| Esquema y salidas | `timed_out` válido; un motivo desconocido, rechazado | `report` |
| Extremo a extremo | `--git-timeout`, aviso, código 0, informe completo en líneas | `cli` |
| Mutación | Sin supervivientes en `fetch`, el plazo y los cambios de `terminal` | todos |
| Medición | `cargo`, `ripgrep` y `tokio` antes y después; informe idéntico | bitácora |

## 5. Trazabilidad

Las pruebas siguen los nombres `req_06_*`, `req_08_*` y `rnf_04_*`; no hay requisitos nuevos que añadir a `docs/implemented-requirements.txt`.
