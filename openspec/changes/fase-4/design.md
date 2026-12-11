# Diseño: fase 4

Las dependencias candidatas se han comprobado con programas de prueba descartados (sección 8). Los escenarios son los de [`spec.md`](spec.md) y la propuesta, [`proposal.md`](proposal.md).

## 1. Estructura de crates

| Crate | Paquete | Contenido nuevo | Dependencias |
|---|---|---|---|
| `crates/core` | `debtscope-core` | Tipos y funciones puras: modelo de dependencias, duplicados, resumen; tipos de hallazgos de secretos y su enmascarado; comprobaciones de higiene; `is_test_path`; los tres bloques del informe y el puerto `TrackedFiles` | **sin cambios** (`serde`, `thiserror`, `unicode-normalization`) |
| `crates/deps` (nuevo) | `debtscope-deps` | Lectores de texto → modelo: Cargo, Node, Python y, al final, Gradle y Swift; clasificación de `pin`; emparejado manifiesto ↔ lockfile | `debtscope-core`, `toml`, `serde_json`, `saphyr` |
| `crates/secrets` (nuevo) | `debtscope-secrets` | Tabla de reglas, motor, valores de relleno, entropía (al final) | `debtscope-core`, `regex` |
| `crates/registry` (nuevo, 4.4) | `debtscope-registry` | Puerto `RegistryClient`, doble de pruebas, caché y reglas de privacidad; el adaptador HTTP detrás de la *feature* `online` | `debtscope-core`; `ureq` solo con `online` |
| `crates/scan` | `debtscope-scan` | Clasifica manifiestos, lee archivos ocultos y de cualquier extensión, llama a `deps` y `secrets`, construye el comprobador de `.gitignore` | `debtscope-deps`, `debtscope-secrets`, `ignore` |
| `crates/history` | `debtscope-history` | `GitCli::tracked_files` (`git ls-files -z`), con el mismo endurecimiento que las demás llamadas a `git` | sin cambios |
| `crates/report` | `debtscope-report` | Esquema 4 en JSON y tres secciones de terminal | sin cambios |
| `crates/cli` | `debtscope-cli` | `--include-tests`; en 4.4, `--online` y la *feature* `online` | `debtscope-registry` (opcional) |

Ninguna de las dependencias de lectura (`toml`, `saphyr`, `regex`) entra en `core`: lo vigila `rnf_05`. Se añade una prueba hermana: **el árbol de dependencias del binario por defecto no contiene ningún cliente HTTP** (`ureq`, `reqwest`, `hyper`, `curl`, `isahc`, `attohttpc`, `minreq`, `native-tls`, `rustls`, `openssl`), lo que prueba REQ-19.1 de forma estática. Se escribe en T-01, cuando pasa trivialmente, para que proteja el resto de la fase.

## 2. Tipos de `core`

```rust
// core::deps
pub enum Ecosystem { Rust, Node, Python, Gradle, Swift }
pub enum DepKind { Runtime, Dev, Build, Optional, Peer }
pub enum DepSource { Registry, Path, Git }
pub enum Pin { Exact, Range, Any }              // None para Path
pub struct Dependency {
    pub name: String,
    pub requirement: Option<String>,             // el texto declarado
    pub kind: DepKind,
    pub source: DepSource,
    pub pin: Option<Pin>,
    pub resolved: Option<String>,                // versión del lockfile
}
pub struct Manifest {
    pub path: String,
    pub ecosystem: Ecosystem,
    pub partial: bool,                           // Gradle y Swift
    pub lockfile: Option<String>,
    pub declared: Vec<Dependency>,               // por sección y nombre, sin repetir (nombre, kind)
}
pub struct Lockfile { pub path: String, pub ecosystem: Ecosystem, pub packages: u64,
                      pub duplicates: Vec<Duplicate> }   // una vez por lockfile, no por manifiesto
pub enum DepErrorReason { Malformed, UnsupportedVersion, TooLarge, Unreadable }
pub struct DepError { pub path: String, pub reason: DepErrorReason, pub detail: Option<String> }
pub struct DependencyReport { pub manifests: Vec<Manifest>, pub lockfiles: Vec<Lockfile>,
                              pub errors: Vec<DepError>, pub summary: DepSummary }

// core::secrets
pub enum Confidence { High, Medium, Low }
pub struct Masked(String);                        // constructores que no admiten el valor completo
impl Masked {
    pub fn with_prefix(prefix: &str, len: usize) -> Self;        // "ghp_…[40]"
    pub fn length_only(len: usize) -> Self;                      // "…[24]"
    pub fn block(kind: &str, lines: usize) -> Self;              // "RSA PRIVATE KEY block…[26 lines]"
}
pub struct SecretFinding { pub rule: &'static str, pub confidence: Confidence, pub path: String, pub line: u32, pub masked: Masked }

// core::hygiene
pub enum CheckStatus { Pass, Fail, NotApplicable }
pub struct HygieneCheck { pub id: &'static str, pub status: CheckStatus, pub detail: String }
pub struct HygieneInput<'a> { pub paths: &'a [String], pub ecosystems: &'a [Ecosystem], pub lockless: &'a [String], pub ignores: &'a dyn Fn(&str) -> bool, pub tracked: Option<&'a [String]> }
pub fn evaluate(input: &HygieneInput) -> Vec<HygieneCheck>;
```

**`Masked` es la frontera de REQ-15.4.** Sus constructores reciben solo el prefijo fijo de la regla y una longitud, nunca el valor: no existe ninguna función de `core` que convierta un secreto en texto, así que el informe **no puede** contener uno. `with_prefix` verifica que el prefijo mida como mucho 12 caracteres.

`HygieneInput` abstrae lo que necesita de `scan`: la lista de rutas (con ocultos), los ecosistemas y los manifiestos sin lockfile (calculados por `deps`), un comprobador de `.gitignore` y la lista de archivos versionados (`None` si no hay Git). `evaluate` es pura y se prueba con listas de texto.

**Puerto `TrackedFiles`** (`fn tracked(&self) -> Result<Vec<String>, TrackedError>`): el adaptador es `GitCli`, y el doble de pruebas en memoria es necesario para probar `tracked_files` sin Git (regla de AGENTS.md). No se hace con `gix`: sin `git` la comprobación es `not_applicable`.

## 3. `debtscope-deps`

```rust
pub enum FileKind { CargoToml, CargoLock, PackageJson, PackageLock, PnpmLock, RequirementsTxt, PyprojectToml,
                    GradleCatalog, GradleBuild, PackageSwift, PackageResolved }
pub fn classify(path: &str) -> Option<FileKind>;                  // por nombre de archivo
pub fn parse(kind: FileKind, text: &str) -> Result<Parsed, ParseError>;   // pura, sin disco
pub fn assemble(files: Vec<(String, Parsed)>, errors: Vec<DepError>) -> DependencyReport;
```

- **`parse`** convierte texto en `Parsed::Manifest { declared, workspace_deps, package_name }` o `Parsed::Lock { packages, direct }`. Nunca devuelve texto del archivo en un error: `ParseError { reason, line: Option<u32>, column: Option<u32> }`. **Los mensajes de `toml` y `saphyr` incluyen un fragmento de la línea**, así que no se usa su `Display`: la línea y la columna se calculan a partir del *span* del error.
- **`assemble`** hace lo que exige ver varios archivos: empareja cada manifiesto con su lockfile (misma carpeta o la más cercana por encima), resuelve `workspace = true` con el `[workspace.dependencies]` del ancestro, rellena `resolved` y `locked_packages`, calcula `duplicates` y ordena todo por ruta. Es función de todos los archivos, no del orden en que llegan.
- **Clasificación de `pin`** en `pin.rs`: una función por ecosistema, sobre el texto del requisito. Sin dependencia de `semver`: las tablas de la sección 1.2 de la spec son pequeñas y cada ecosistema tiene su gramática (Cargo trata `1.2.3` como `^1.2.3`; npm no; PEP 440 tiene `~=`).
- **Duplicados:** por lockfile, agrupa `(nombre → versiones)` y deja los de dos o más versiones. En npm, el nombre es el último `node_modules/<nombre>` del camino; en pnpm se quita el sufijo *peer* `(…)` antes de comparar.
- **Cargo.** `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`, las mismas bajo `[target.*]` y `[workspace.dependencies]`; `package = "x"` cambia el nombre real; `optional = true` da `Optional`; `path` y `git` fijan `source`. Una dependencia directa se resuelve con la entrada `dependencies` del paquete raíz en `Cargo.lock` (`"syn 1.0.109"` desambigua cuando hay varias versiones).
- **Node.** `package.json` (`dependencies`, `devDependencies`, `optionalDependencies`, `peerDependencies`). `package-lock.json` v2 y v3: mapa `packages` (la clave vacía es el proyecto; las entradas con `link: true` no son paquetes); v1: árbol `dependencies`, recorrido con pila propia. `pnpm-lock.yaml` con `saphyr`: `importers` en la 9.0, y `dependencies` de nivel superior o `importers` en la 6.x; los `packages` dan el total.
- **Python.** `requirements.txt` a mano, por líneas (continuaciones con `\`, comentarios, opciones `-r`, `-c`, `-e`, `--hash`, extras, marcadores tras `;`, `nombre @ URL`); `pyproject.toml` con `toml`: PEP 621, `dependency-groups` (PEP 735) y Poetry.
- **Gradle y Swift (recortables).** Catálogo `libs.versions.toml` con `toml`; coordenadas y `.package(url:…)` con expresiones regulares acotadas sobre el texto; `Package.resolved` con `serde_json`. Todo `partial: true`.

**Límites.** Los manifiestos y lockfiles se leen con `MAX_MANIFEST_BYTES` = 16 MiB (constante, no opción). `serde_json` corta a 128 niveles; `toml` rechaza el anidamiento extremo y `saphyr` tiene un límite de recursión y un presupuesto de nodos de alias (sección 8). Ningún lector usa recursión sin cota sobre datos del archivo.

## 4. `debtscope-secrets`

- **Reglas como datos** (`rules.rs`): `{ id, confidence, pattern, prefix, charset, mask }`. Se compilan una vez (`OnceLock`) en una expresión regular por regla. Una prueba (como `req_10_every_table_compiles…`) exige que cada regla compile, tenga prefijo, y tenga casos positivos y negativos en el corpus.
- **Límites de palabra en código, no en la expresión:** el motor `regex` no tiene *lookaround* y `\b` falla con `-` y `_` al final de una clave. La regla encuentra el candidato y el código comprueba que el carácter anterior y el siguiente **no** pertenezcan al `charset` de la regla.
- **Escaneo:** un recorrido del texto completo por regla (sin límite de línea para las de prefijo; son de tiempo lineal) y la conversión de *offset* a número de línea con una tabla de inicios de línea y búsqueda binaria. La entropía se evalúa **solo línea a línea y en líneas de hasta 16 KiB**.
- **`private_key`:** la cabecera encontrada y, desde la línea siguiente, al menos 40 caracteres base64 antes de la línea `END` o del final del archivo. `masked` lleva el tipo de la cabecera y el número de líneas hasta `END`.
- **Valores de relleno** (`placeholder.rs`): los de la sección 2.3 de la spec, sin distinguir mayúsculas. Se aplican **antes** de enmascarar, así que el valor completo vive solo en la pila del motor.
- **Entropía** (T-22): el nombre de la asignación se parte en segmentos (por `_`, `-`, `.` y cambios de mayúscula) y alguno ha de ser `key`, `token`, `secret`, `password`, `passwd`, `credential` o `apikey` (así `monkey` no cuenta). Valor entre comillas, que no sea una referencia (`${…}`, `$VAR`, `os.environ`, `process.env`, una llamada), con la entropía de Shannon de la spec.
- **Supresión inline:** `debtscope:ignore` en el texto de la línea o de la anterior.

API: `Scanner::get()` (compilado una vez) y `scan_text(&self, path: &str, text: &str, options: ScanOptions) -> ScanResult { findings, suppressed }`. Los resultados salen ya ordenados por línea y regla.

## 5. Integración en `scan`

Hoy `process_file` no abre los archivos de un lenguaje no reconocido y `list_files` no entra en los ocultos. Cambia así:

1. **`list_files`** recorre **con** ocultos (excepto `.git/`, que ya filtra) y marca cada archivo como oculto si algún componente de su ruta empieza por `.`. `FileList` guarda `files` (los de siempre: no ocultos, o todos con `--hidden`) y `extra` (los ocultos que solo se leerán para secretos e higiene). **Los totales de líneas no cambian.**
2. **`process_file_full`** devuelve un `FileScan { outcome: FileOutcome, manifest: Option<Result<ParsedFile, DepError>> }` (y `process_file` sigue devolviendo solo el `outcome`, para no tocar a quien ya lo usa). Lee **una vez** el archivo (binarios y UTF-8 como hoy), y con esos bytes: cuenta líneas y calcula la complejidad si es de un lenguaje reconocido y cabe en `max_file_size`, y parsea si `deps::classify` lo reconoce. Los manifiestos y lockfiles se leen hasta `MAX_MANIFEST_BYTES` aunque pasen de `max_file_size` (se omiten para el conteo, no como manifiestos), y los de carpetas vendorizadas (`core::is_vendored_path`: `node_modules`, `vendor`, `dist`, `build`, `target`) no se leen: no son del proyecto. Un manifiesto que no se puede leer, que no es texto, que es demasiado grande o que está mal formado es un `DepError`, no un archivo omitido.
3. **`scan`** devuelve un `ScanOutput { outcomes, dependencies }` (y `scan_repository` sigue devolviendo solo los `outcomes`). La agregación (`deps::assemble`) se hace tras el `par_iter().collect()` indexado, de modo que **la salida no depende de `--jobs`**. El *pool* fija la pila de sus hilos en 4 MiB (`toml`, `serde_json` y `saphyr` recursan hasta un límite propio).
4. **Exclusiones de secretos:** la ruta (de prueba, `.example`, lockfile, generada o vendorizada) se decide **antes de abrir el archivo**: un archivo excluido no se lee para secretos.
5. **`.debtscope-ignore`** se lee una vez con `ignore::gitignore::GitignoreBuilder` y se aplica a las rutas antes de escanear. El comprobador de `.gitignore` de la higiene se construye también aquí, con el `.gitignore` de la raíz y `matched_path_or_any_parents`.
6. **Nada se ejecuta:** solo se lee texto. Una prueba lo comprueba con archivos centinela (F4-SC-13).

## 6. Informe y terminal

`core::build_report` recibe también `DependencyReport`, los hallazgos y las comprobaciones de higiene. `Report` gana los tres bloques (sección 4 de la spec); `schema_version` sube a **4**. Esquema: `additionalProperties: false`, `reason`, `pin`, `confidence`, `kind` y `status` con `enum`, y `masked` obligatorio. Terminal: tres secciones nuevas con la limpieza de texto de siempre (`printable()`), porque rutas y nombres de paquete son datos del repositorio.

**El valor completo de un secreto no puede llegar al informe** por construcción (`Masked`), y una prueba lo comprueba además por observación: recorre la terminal, el JSON y el *stderr* de un repositorio con claves sintéticas y exige la ausencia de cualquier fragmento de 8 o más caracteres (F4-SC-17).

## 7. `--online` (4.4)

`registry` define `trait RegistryClient { fn lookup(&self, ecosystem, name, version) -> Result<RegistryInfo, RegistryError> }` con dos implementaciones: el doble de pruebas (para todas las pruebas, sin red) y `HttpClient` (`ureq`, solo con la *feature* `online`). La caché (directorio de caché del usuario, un archivo por consulta, vigencia de 24 h) y las reglas de privacidad (solo nombre y versión) viven en el crate, fuera del adaptador. La petición tiene plazo de 10 s y respuesta de 1 MiB como máximo. Sin la *feature*, `--online` se rechaza con un mensaje claro. Las decisiones de `ureq` frente a otras opciones (TLS, tamaño, plataformas) se toman al empezar el hito, con su ADR.

## 8. Evidencia (programas de prueba descartados)

| Qué | Resultado |
|---|---|
| **YAML: `yaml-rust2` 0.13.2** | **Expande los alias**: una «bomba» de 7 niveles tardó **9,8 s** (exponencial). Descartado |
| **YAML: `saphyr` 0.4.1** | La misma bomba da el error `alias expansion exceeded the maximum node budget` en 6 ms; la bomba de 4 niveles, correcta. Anidamiento de 100 000 niveles: `recursion limit exceeded`. 200 000 claves: 0,1 s. **Elegido** |
| `toml` 1.2.3 | Anidamiento de 100 000 niveles (array, tabla en línea y cabecera): error en milisegundos. 1 000 000 de claves: 0,7 s. **Sus mensajes de error citan la línea del archivo**: se calculan línea y columna y no se usa el `Display` |
| `serde_json` | `recursion limit exceeded` a los 128 niveles (también con 1 000 000); 2 000 000 de números: 0,03 s |
| Dependencias `MIT OR Apache-2.0` | `toml` 1.2.3, `saphyr` 0.4.1, `regex` 1.13.2, `ureq` 3.6.0 (todas con rust-version ≤ 1.85) |

## 9. Plan de pruebas

| Qué | Cómo | Escenarios |
|---|---|---|
| Lectores | Ejemplos por formato y versión, y un archivo real mínimo de cada ecosistema como corpus | F4-SC-01 a 08 |
| Clasificación | Tabla de requisitos → `pin` por ecosistema, con casos límite | F4-SC-09 |
| Duplicados y emparejado | Lockfiles sintéticos; propiedades: el resultado no depende del orden de los archivos | F4-SC-10 |
| Errores y entrada hostil | Un archivo defectuoso por formato; los hostiles de la spec; mutación del corpus sin pánicos; ningún error contiene un fragmento del archivo | F4-SC-11, 12 |
| Sin ejecución | Archivos centinela con scripts de cada ecosistema | F4-SC-13 |
| Oráculos | `cargo metadata` en este repositorio, `ripgrep`, `tokio` y `cargo`; `npm ls` sobre un proyecto de Node real | F4-SC-14 |
| Reglas de secretos | Un positivo y varios negativos por regla, **fabricados por partes en la prueba** | F4-SC-16, 18 |
| No fuga | Recorrer terminal, JSON y *stderr* buscando cualquier fragmento de 8 caracteres | F4-SC-17 |
| Exclusiones y supresiones | Un archivo por caso; con y sin `--include-tests` | F4-SC-19 a 21 |
| Robustez | Líneas de 1 MiB, binarios, peor caso del motor, con plazo | F4-SC-22 |
| Calibración | Las reglas sobre cuatro repositorios reales; cada hallazgo se revisa a mano | F4-SC-24 |
| Higiene | Un repositorio sintético por comprobación; Git real en `tracked_files` | F4-SC-25 a 28 |
| Esquema y terminal | Instantáneas (`insta`) y deformaciones del esquema | F4-SC-29, 30 |
| Privacidad | Prueba del árbol de dependencias y *stderr* con texto dirigido a un agente | F4-SC-31, 32 |
| `--online` | Doble de pruebas; una comprobación manual con los registros reales (`just online-check`, fuera de la CI) | F4-SC-33, 34 |
| Determinismo | `--jobs 1` frente a `--jobs 8` | F4-SC-15 |
| Mutación | `cargo-mutants` en `core` (los módulos nuevos), `deps`, `secrets` y `scan` | todos |

## 10. Decisiones y riesgos de diseño

| # | Decisión | Motivo |
|---|---|---|
| D-01 | YAML con `saphyr`, no `yaml-rust2` ni `serde_yaml` | La evidencia de la sección 8: el único con defensa contra la expansión de alias; `serde_yaml` está obsoleto |
| D-02 | El enmascarado es un tipo (`Masked`) sin constructor que acepte el valor | REQ-15.4 se cumple por construcción y se comprueba por observación |
| D-03 | Los errores de lectura llevan categoría, línea y columna, nunca texto | Los mensajes de `toml` y de `saphyr` citan el archivo, que puede contener un secreto |
| D-04 | `pin` describe el requisito; `resolved`, el lockfile; el resumen cuenta aparte lo grave | Evita que `serde = "1"` de Cargo parezca «fijada» y que `^1` bloqueada parezca «sin fijar» a secas |
| D-05 | Los límites de palabra de los secretos se comprueban en código | El motor `regex` no tiene *lookaround* y `\b` falla junto a `-` y `_` |
| D-06 | Los archivos excluidos para secretos no se abren | Evita leer lo que no se va a mirar y deja una sola decisión por ruta |
| D-07 | Higiene: comprobaciones binarias de 1 punto, sin pesos | Pesos sin evidencia serían arbitrarios; el desglose basta para que se pueda discutir |
| D-08 | `tracked_files` solo con `git` | Una comprobación auxiliar no justifica un segundo adaptador; sin `git`, `not_applicable` |
| D-09 | Manifiestos hasta 16 MiB, sin opción | Un `package-lock.json` real pasa de 1 MiB; una opción más sin evidencia de necesidad no se añade |
| D-10 | `.gitignore` de la higiene: solo el de la raíz | Los de subcarpetas son raros; se documenta como límite L-06 |

| Riesgo | Efecto | Qué se hace |
|---|---|---|
| Leer todos los archivos de texto para secretos sube el tiempo | `analyze` más lento en repositorios grandes | Una sola lectura por archivo (compartida con la complejidad); medición con `ripgrep` y `cargo` frente a la fase 3, con el objetivo fijado tras la primera medición |
| `package-lock.json` de 16 MiB en memoria (`serde_json::Value`) | Pico de memoria por manifiesto | Se mide con un lockfile real grande; si hace falta, tipos con solo los campos necesarios en lugar de `Value` |
| Un secreto sintético de una prueba parece real y GitHub bloquea el empuje | No se puede subir el código | Todas se construyen por partes en tiempo de ejecución; una prueba de repositorio comprueba que ningún archivo contiene un literal con la forma de una regla |
| Falsos positivos de entropía | Pérdida de credibilidad | Es de confianza media o baja, recortable, y se calibra y revisa a mano antes de activarla por defecto |
| Cambios de formato de un lockfile | Un manifiesto sale como error | `unsupported_version` con su versión conocida; el corpus incluye cada versión |
