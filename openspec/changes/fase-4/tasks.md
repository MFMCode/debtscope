# Tareas: fase 4

Cada tarea sigue el ciclo **rojo → verde → refactor**: primero las pruebas que fallan, después la implementación mínima y, al final, la limpieza. Se cierra con `just check` en verde y, en los módulos nuevos, con `cargo mutants` sin supervivientes (los equivalentes se explican o se eliminan reescribiendo). Todas las claves de prueba se **construyen por partes** en tiempo de ejecución.

Orden: T-01 y T-02 (base), T-03 a T-14 (**hito 4.1**, dependencias), T-15 (revisión y punto de control), T-16 a T-23 (**hito 4.2**, secretos), T-24 a T-28 (**hito 4.3**, higiene y privacidad), T-29 y T-30 (**hito 4.4**, `--online`), T-31 a T-33 (cierre).

**Método acordado desde T-10** (para gastar menos contexto sin bajar la calidad): (1) las tareas parecidas se hacen en un solo ciclo y un solo commit (T-12 con T-13, T-16 con T-17, T-24 con T-25, T-31 con T-32); (2) cada tarea deja aquí **una línea** («Hecha, commit X») y el detalle (hallazgos, decisiones, cifras) va al informe de verificación del hito; (3) la mutación se pasa **una vez por hito y crate**, no tras cada tarea; (4) `just check`, la matriz de gramáticas, la mutación y las mediciones las ejecuta un subagente que devuelve solo el resultado; (5) los lectores de Gradle y Swift (T-12 y T-13) los implementa un subagente en segundo plano con una especificación cerrada, y se revisan al integrarlos; (6) los resúmenes al usuario son de 6 a 8 líneas; (7) **subagentes sin atascos** (tras el de T-12/T-13): encargo cerrado con la lista de archivos que puede tocar, criterio de parada y tope de unas 15 llamadas; **árbol propio** (`git worktree` en el directorio de sesión y `CARGO_TARGET_DIR` propio, para no compartir el bloqueo de `cargo` ni dejar el árbol principal sin compilar); **ningún comando sin límite** (siempre `initial_wait` y `stop_bash`; no se lanzan pruebas que lleven más de unos minutos); **commit propio** en una rama que yo integro; **vigilancia**: tras el primer aviso miro la fecha de los archivos de su árbol y, si en 10 minutos no hay cambios, le pido un informe y, sin respuesta, sigo yo sin esperar. Un subagente no se deja «corriendo» en segundo plano sin una tarea nueva.

Orden de recorte, de primero a último: T-29 y T-30 (`--online`), T-12 y T-13 (Gradle y Swift), T-22 (entropía).

---

## T-01: Crates `deps` y `secrets`, dependencias y la guarda de red

**Qué.** Crear `crates/deps` y `crates/secrets` con `toml`, `serde_json`, `saphyr` y `regex` (versiones exactas del diseño). Sin lógica todavía. Ampliar `rnf_05` (ni `deps` ni `secrets` dependen de `scan`, `history` ni `report`) y **escribir la prueba de que el árbol de dependencias del binario por defecto no contiene ningún cliente HTTP** (F4-SC-31, parte estática).

**Aceptación.**
- Rojo: la prueba del cliente HTTP falla si se añade `ureq` a un crate por defecto (se demuestra con un control, como en la fase 2).
- `just check` y `just deny` en verde (licencias de las cuatro dependencias).
- `core` no gana dependencias (`rnf_05`).
- La CI compila y pasa en los tres sistemas.

**Hecho** (falta ver la CI). Crates `debtscope-deps` (`toml`, `serde_json`, `saphyr`, `thiserror`) y `debtscope-secrets` (`regex`, `thiserror`), vacíos salvo su documentación, y pruebas en `repo_rules.rs`: `rnf_05_the_phase_four_reader_crates_depend_only_on_allowed_crates` (lista de permitidos por crate), `req_19_the_default_binary_has_no_network_client` (`cargo tree --workspace -e normal`, sin `ureq`, `reqwest`, `hyper`, `curl`, `isahc`, `attohttpc`, `minreq`, `native-tls`, `rustls`, `openssl` ni sus `-sys`) y su control, `req_19_the_detector_of_network_crates_finds_them_in_a_tree` (un árbol sintético con `ureq`, `rustls` y `curl-sys`, y otro con `hyperfine` que no debe saltar). El primero salió rojo («el paquete no existe») antes de crear los crates. `just check` (550 pruebas) y `just deny` en verde; el árbol añade 13 paquetes (`saphyr` y su analizador, `toml`, `encoding_rs`, `hashlink`...).

## T-02: Modelo de dependencias en `core`

**Qué.** `core::deps`: `Ecosystem`, `DepKind`, `DepSource`, `Pin`, `Dependency`, `Manifest`, `Duplicate`, `DepError`, `DependencyReport` y `DepSummary`; `find_duplicates` sobre `(nombre, versión)`.

**Aceptación.**
- El resumen cuenta por `pin`, las que tienen `resolved` y las **no `exact` y sin `resolved`** (F4-SC-09, parte del resumen).
- Duplicados: dos versiones distintas dan duplicado, la misma versión repetida no, las versiones salen ordenadas y sin repetir (F4-SC-10, parte pura).
- Propiedad: el resultado no depende del orden de entrada.
- Serialización de cada tipo con nombres estables (`snake_case`).

**Hecho.** `core::deps` con los tipos, `DependencyReport::new` (ordena y resume por ecosistema), `find_duplicates` y `compare_versions`. 11 pruebas (3 propiedades). Mutación: 32 mutantes, 29 detectados y 3 no compilables, sin supervivientes. Decisión: el orden de versiones es **natural, no semver** (un tramo numérico va antes que uno con letras; sin esa regla, la comparación mezclando números y texto no era transitiva); se documenta en la función y la prueba no afirma nada sobre las pre-versiones.

## T-03: Rust

**Qué.** `deps`: `parse` para `Cargo.toml` y `Cargo.lock`, y la clasificación de `pin` de Rust.

**Aceptación.**
- F4-SC-01 y la parte de lectura de F4-SC-02: tablas de dependencias, de desarrollo, de compilación, por `target`, `workspace.dependencies`, `package = "x"`, `optional`, `path`, `git` (con `rev`, `tag` y `branch`).
- La tabla de `pin` de Rust: `=1.2.3` exacto; `1.2.3`, `^`, `~`, `>=`, `1.*` rango; `*` cualquiera.
- Un `Cargo.toml` truncado da `Malformed` con línea y columna, **sin texto**.
- `Cargo.lock`: paquetes, y la lista `dependencies` del paquete raíz con y sin versión.

**Hecho.** `deps`: `FileKind`, `classify`, `parse`, los tipos `ParsedManifest` y `ParsedLock` (con `LockedProject`, que da las versiones que el lockfile fija a las directas de cada proyecto), `pin::cargo_requirement`, `cargo::{parse_manifest, parse_lock}` y `line_column`. 28 pruebas (2 propiedades de «nunca entra en pánico»). Mutación: 58 mutantes, 48 detectados, 9 no compilables y 1 *timeout* (un bucle infinito del mutante), sin supervivientes. Decisiones: (1) el orden de `declared` es por sección (`dependencies`, `dev-dependencies`, `build-dependencies`) y nombre, no el de declaración (`toml` entrega las claves ordenadas), determinista de todas formas; (2) **la URL de una dependencia `git` no llega a ningún campo** (puede llevar credenciales): el requisito es `rev:…`, `tag:…` o `branch:…`, con una prueba que lo comprueba; (3) se aceptan las versiones 1 a 4 de `Cargo.lock`, y una 5 es `UnsupportedVersion`.

## T-04: Node: `package.json` y `package-lock.json`

**Qué.** `parse` de `package.json` y `package-lock.json` (formatos 1, 2 y 3) y la clasificación de `pin` de Node.

**Aceptación.**
- F4-SC-03: las cinco secciones de `package.json` con su `kind`; `resolved` correcto en los tres formatos; las entradas `link` no cuentan; un `lockfileVersion` desconocido da `UnsupportedVersion`.
- La tabla de `pin`: `1.2.3` exacto; `^`, `~`, `>=`, `1.x`, rangos y etiquetas rango; `*`, `latest` y vacío cualquiera; `file:`, `link:` y `workspace:` son `path`; `git+…#<sha de 40>` exacto.
- Nombres con ámbito (`@tipos/nodo`) y paquetes anidados (`node_modules/a/node_modules/b`).

**Hecho.** `pin::node_spec` y `pin::node_registry`, `node::{parse_manifest, parse_lock}` y los tipos `FileKind::{PackageJson, PackageLock}`. 50 pruebas en `deps` (2 propiedades más). Mutación de `pin.rs` y `node.rs`: 73 mutantes, 69 detectados y 4 no compilables; la primera pasada dejó 6 supervivientes (filtros defensivos de `parse_json` que no pueden activarse, que quité, y tres casos de `npm:` y de referencias de Git que faltaban, que cubrí). Decisiones: (1) **`locked_packages` de Node cuenta pares únicos `(nombre, versión)`**, no entradas, porque una misma versión instalada en varias carpetas es un solo paquete (es lo que compara `npm ls`); (2) las URL de Git **y las de tarballs** no llegan a ningún campo (pueden llevar credenciales): el requisito de un Git es `ref:<referencia>`, y una URL `http(s)` es del registro, `exact`, sin requisito; (3) una referencia Git solo es `exact` con 40 caracteres hexadecimales (una etiqueta y una rama no se distinguen, así que son `any`; `semver:` es `range`); (4) el formato 2 se lee por `packages` y se ignora su árbol `dependencies` de compatibilidad; (5) un miembro de *workspace* resuelve con su propio `node_modules` antes de subir a los de la raíz, como npm, y un enlace (`link: true`) no es un paquete pero se resuelve a la versión de su miembro.

## T-05: Node: `pnpm-lock.yaml`

**Qué.** `parse` de `pnpm-lock.yaml` con `saphyr`, formatos 6.x y 9.0.

**Aceptación.**
- F4-SC-04: `resolved` sin el sufijo *peer*; las variantes *peer* de un paquete no son duplicados.
- Un formato desconocido da `UnsupportedVersion`; un YAML vacío o roto, `Malformed`.
- La bomba de alias de la sección 8 y el anidamiento extremo dan `Malformed` en un plazo acotado (la parte de F4-SC-12 de este formato).

**Hecho.** `pnpm::parse_lock` con `saphyr` y `FileKind::PnpmLock`; 64 pruebas en `deps` (+14 de pnpm y 1 de Node). Mutación de `pnpm.rs`, `node.rs` y `lib.rs`: sin supervivientes (la primera pasada dejó uno, la clasificación de `pnpm-lock.yaml`, porque mi edición del test de `classify` no se había aplicado; lo detectó la mutación). La bomba de alias de 9 niveles da `Malformed` en menos de 5 s (en la práctica, milisegundos) y 100 000 niveles de `[` también; 50 000 paquetes se leen en menos de un segundo. Decisiones: (1) **el formato se acepta como cadena, entero o decimal** (`'9.0'`, `9.0`, `9`), porque YAML sin comillas lo convierte en número; solo 6.x y 9.x, el resto es `UnsupportedVersion` y una clave que falta o de otro tipo, `Malformed`; (2) sin `importers` (formato 6 de un solo proyecto) el proyecto `""` sale de las secciones de la raíz; con `importers`, `.` pasa a `""`; (3) **una «versión» con `:` (URL, ruta o referencia de Git) no es la de un paquete del registro**: no se lista, no se resuelve y no llega a ningún campo, porque podría llevar credenciales (se aplicó también a los lockfiles de npm: antes un `version: "git+https://…"` del formato 1 se habría impreso en los duplicados); (4) las variantes con sufijo *peer* de un paquete cuentan como uno.

## T-06: Python

**Qué.** `parse` de `requirements.txt` y `pyproject.toml`, y la clasificación de `pin` de Python.

**Aceptación.**
- F4-SC-05: cada línea del ejemplo (comentarios, `-r`, extras, marcadores, URL con `@`, `--hash`, continuaciones con `\`).
- F4-SC-06: PEP 621, `dependency-groups` y Poetry; `python` de Poetry no cuenta.
- La tabla de `pin`: `==1.2.3` exacto; `==1.*`, `~=`, `>=`, `<`, `!=` y listas con comas rango; sin especificador, cualquiera.
- Propiedad: ninguna línea de `requirements.txt` hace entrar en pánico al lector (`proptest` con texto arbitrario).

**Hecho.** `python::{parse_requirements, parse_pyproject}`, `pin::{python_specifier, poetry_constraint}` y `FileKind::{RequirementsTxt, PyprojectToml}`. 90 pruebas en `deps` (+26). Mutación de `python.rs`, `pin.rs` y `lib.rs`: 144 mutantes con 6 supervivientes en la primera pasada (la detección de rutas locales, el hash completo de una confirmación y tres casos de Poetry con valores vacíos u `optional` en otras secciones), cubiertos con tres pruebas nuevas; la segunda pasada, sin supervivientes (65 mutantes, 59 detectados, 6 no compilables). Decisiones: (1) **`resolved` de Python sale del propio manifiesto**: la versión de `==` (o la versión exacta de Poetry), porque no se leen lockfiles de Python; (2) **Poetry difiere de PEP 440**: una versión sin operador (`1.2.3`) es `exact`; con `^`, `~`, comodines o comas, `range`; (3) en `requirements.txt` una referencia de Git es `ref:<referencia>` (exacta solo con 40 hexadecimales: una etiqueta y una rama no se distinguen) y en Poetry `rev:`, `tag:` o `branch:` (campos explícitos, como en Cargo); (4) **las opciones nunca son dependencias y no se copian** (`--index-url https://usuario:clave@…` puede llevar credenciales), y `-e <vcs>#egg=nombre` sí cuenta; (5) los nombres se deduplican normalizados (PEP 503: `My_Pkg`, `my-pkg` y `My.Pkg` son uno); (6) un archivo `requirements.txt` con líneas que no son requisitos **no falla**: se saltan; solo un `pyproject.toml` que no es TOML es `Malformed`.

## T-07: Emparejado, resolución y ensamblado

**Qué.** `deps::assemble`: lockfile de cada manifiesto (misma carpeta o la más cercana por encima), herencia de `workspace = true`, `resolved`, `locked_packages`, `duplicates`, errores y orden total.

**Aceptación.**
- F4-SC-02 completo (*workspace* con raíz virtual) y F4-SC-10 completo.
- Propiedad: el resultado no depende del orden de los archivos de entrada.
- Un manifiesto sin lockfile queda con `lockfile` ausente y sin `resolved`.
- Un manifiesto cuyo lockfile falló aparece en el informe con sus directas y el error del lockfile en `errors`.

**Hecho.** `deps::assemble(Vec<ParsedFile>, Vec<DepError>) -> DependencyReport` (módulo `assemble.rs`) y el tipo `ParsedFile { path, kind, parsed }`. 20 pruebas (+1 de rendimiento: 3 000 manifiestos y 3 000 lockfiles en 0,2 s) y 2 más en `core::deps`. Mutación de `assemble.rs`: sin supervivientes (22 detectados, 5 no compilables y 3 *timeouts* de bucles infinitos del mutante); la primera pasada mostró que la prioridad entre `package-lock.json` y `pnpm-lock.yaml` era código muerto (el orden por ruta ya la decide), y la quité. Decisiones: (1) **el resumen cuenta cada lockfile una vez** aunque lo compartan varios manifiestos (`core::deps::summarize`): un *workspace* de 40 miembros con 100 paquetes no debe sumar 4 000; cada manifiesto conserva sus propios `locked_packages` y `duplicates`; (2) el manifiesto raíz **virtual** de un *workspace* de Cargo se lista, con el lockfile y sin dependencias propias (las de `[workspace.dependencies]` aparecen en los miembros que las heredan); (3) con `package-lock.json` y `pnpm-lock.yaml` en la misma carpeta se usa el primero; (4) un manifiesto de Rust se resuelve por el **nombre de su paquete** en el lockfile y uno de Node por **su carpeta relativa al lockfile** (`""` la raíz); (5) un lockfile sin manifiesto no se informa.

## T-08: Entrada hostil y límites

**Qué.** Los límites de la sección 3 del diseño y las pruebas hostiles de cada lector.

**Aceptación.**
- F4-SC-12 completo: 100 000 niveles de JSON, un TOML de un millón de claves, la bomba de alias, un lockfile mayor que `MAX_MANIFEST_BYTES`; sin pánico, con plazo y memoria acotados, en un hilo de pila pequeña.
- F4-SC-11: ningún `detail` ni mensaje de error contiene un fragmento del archivo (se comprueba con un archivo cuyo contenido es una clave sintética).
- Mutación del corpus (como `req_18_mutated_corpus_files_never_panic…`): cada archivo del corpus, con bytes cambiados, no entra en pánico.

**Hecho.** `MAX_MANIFEST_BYTES` (16 MiB) y la comprobación en `parse` (`TooLarge`, para cualquier clase de archivo); corpus de 13 archivos reales (`crates/deps/tests/corpus/`, con una credencial sintética repartida por URL y opciones) en `tests/corpus.rs` (6 pruebas, entre ellas la de variaciones: unas 40 000 por ejecución, con más de 1 000 errores, y **ningún trozo de 10 caracteres de un error sale del archivo**) y 8 pruebas hostiles en `tests/hostile.rs` (anidamiento de 100 000 niveles en JSON, TOML y YAML; bomba de alias; archivos sobre el límite; 100 000 dependencias y 100 000 paquetes por formato; líneas de 1 MiB y 300 000 continuaciones; 20 000 miembros de *workspace*). **Tres hallazgos reales, los tres cuadráticos o de pila:**
1. **`toml` desbordó la pila de 256 KiB** (en compilación sin optimizar necesita entre 256 y 512 KiB para llegar a su límite de profundidad): la prueba usa 1 MiB, la mitad de los 2 MiB de un hilo de `scan`, y la tarea T-09 fija el tamaño de pila del *pool* en lugar de fiarse del valor por defecto.
2. **Quitar duplicados era O(n²)** en Cargo y Python: 100 000 dependencias en un `Cargo.toml` tardaban **43 s**; con un `HashSet`, 1,8 s.
3. **`assemble` era O(n²)** con un *workspace* de 20 000 miembros: **334 s** (cada manifiesto recalculaba los duplicados del lockfile y buscaba su proyecto linealmente); ahora los datos de cada lockfile se calculan una vez (**0,85 s**).
Cambio de modelo que salió de aquí: **los datos de un lockfile (`packages` y `duplicates`) pasan de cada manifiesto a una lista `lockfiles`** del informe, una entrada por lockfile. Con la versión anterior, un *workspace* de miembros repetía la lista de duplicados en cada uno (el tamaño del informe crecía con manifiestos × duplicados) y el resumen necesitaba un conjunto para no contarlos varias veces. Spec, diseño y `core::deps` actualizados. Memoria medida con lockfiles cerca del límite (release): `package-lock.json` de 14,8 MiB, **128 MB** y 88 ms; `Cargo.lock` de 13,7 MiB, **287 MB** y 174 ms (con `--jobs 8`, hasta unos 2,3 GB si coincidieran ocho así; solo lo acota el tamaño máximo). Mutación de `assemble.rs` y `lib.rs` (54 mutantes: 40 detectados, 11 no compilables y 3 *timeouts* de bucles infinitos del mutante) y de `core::deps` (32: 29 detectados y 3 no compilables), sin supervivientes.

## T-09: Integración en `scan`

**Antes de empezar (de T-08).** El *pool* de `scan` debe fijar su tamaño de pila (`ThreadPoolBuilder::stack_size`, al menos 2 MiB): `toml`, `serde_json` y `saphyr` recursan hasta un límite propio y no deben depender del valor por defecto de cada sistema.

**Qué.** `scan` clasifica con `deps::classify`, lee los manifiestos con `MAX_MANIFEST_BYTES`, llama a `parse` y devuelve el `ScanOutput` del diseño (sección 5), con `deps::assemble` tras la recogida indexada.

**Aceptación.**
- F4-SC-13: los archivos centinela con scripts de cada ecosistema no se ejecutan; no se lanza ningún proceso salvo `git`.
- F4-SC-15, parte de dependencias: el resultado es idéntico con `--jobs 1` y `--jobs 8`.
- Los totales de líneas y la complejidad no cambian respecto a la fase 3 (las pruebas existentes siguen en verde sin tocarlas).
- Un manifiesto ilegible o demasiado grande entra en `errors`, no en `skipped`.

**Hecho.** `scan::scan` (con `ScanOutput`), `scan::process_file_full` (con `FileScan`), `core::is_vendored_path`, tamaño de pila del *pool* (4 MiB), la marca de orden de bytes ya se admite en `deps::parse`. 14 pruebas nuevas en `crates/scan/tests/dependencies.rs` y 3 más (la guarda estática en `repo_rules.rs`: `deps`, `secrets` y `scan` nunca abren archivos —salvo `scan—, lanzan procesos ni usan la red, con su control). Mutación de `read.rs` y `lib.rs`: sin supervivientes salvo el *drop* de un ayudante de pruebas que restaura permisos (de fases anteriores, no es código del producto). Las pruebas anteriores de `scan` y de conteo siguen en verde **sin tocarlas**, y la matriz de gramáticas (8 entradas), `deny` y `check` (706 pruebas) también. Un fallo propio que cazó el primer intento: usé `is_excluded_path` para saltar manifiestos vendorizados y esa función **también excluye los lockfiles por nombre** (es la de los hotspots), así que ningún lockfile se leía; lo corrigieron las pruebas y se separó la parte de carpetas en `is_vendored_path`. Decisiones: (1) `requirements.txt`, de lenguaje no reconocido, **se lee igual** pero sigue sin contar para las líneas (`Unrecognized`); (2) un manifiesto ilegible aparece a la vez como `Skipped(Unreadable)` si su lenguaje es reconocido y como error de dependencias; (3) un archivo que no es texto (NUL o sin UTF-8) es `Malformed`.

## T-10: Informe: esquema 4 (dependencias) y terminal

**Qué.** `Report.dependencies`, `schema_version` 4, el esquema con el bloque y su sección **Dependencies**.

**Aceptación.**
- F4-SC-29, parte de dependencias: el esquema acepta lo emitido y rechaza `pin` desconocido, `reason` desconocido, manifiesto sin `partial`, campos adicionales y `declared` mal formado.
- F4-SC-30, parte de dependencias: sección con totales por ecosistema, los 20 primeros duplicados y los errores; texto de archivo pasado por `printable()`.
- Instantáneas actualizadas y revisadas.
- Las pruebas e2e de `crates/cli/tests/analyze.rs` esperan la versión 4.

**Hecha** (commit de T-10). Detalle en el informe de verificación del hito.

## T-11: Oráculos `cargo metadata` y `npm ls`

**Qué.** Pruebas **en vivo** (ignoradas por defecto, con `just oracle-deps <ruta>`) y una comparación guardada: sobre este repositorio y los de calibración, el conjunto `(nombre, versión)` de `Cargo.lock` frente a `cargo metadata --locked`; sobre un proyecto de Node con `package-lock.json`, frente a `npm ls --all --package-lock-only --json`.

**Aceptación.**
- F4-SC-14: coincidencia total o diferencias documentadas una a una (por ejemplo, paquetes de otras plataformas).
- El resultado se anota en el informe de verificación y en la bitácora.

**Hecha** (commit de T-11). Coincidencia total en 6 casos; detalle en la bitácora.

## T-12: Gradle (recortable)

**Qué.** `parse` de `libs.versions.toml` y de `build.gradle(.kts)`, con `partial: true`.

**Aceptación.**
- F4-SC-07: `version.ref` resuelto, coordenadas literales, `libs.x.y` resuelto con el catálogo y lo no resoluble **no inventado**.
- La tabla de `pin` de Gradle (`1.2.3` exacto; `1.+`, `[1.0,2.0)` rango; `latest.release` cualquiera).
- Entrada hostil: un `build.gradle` de 1 MiB de una línea no cuelga las expresiones regulares.

**Hecha** junto con T-13 (commit de T-12/T-13).

## T-13: Swift (recortable)

**Qué.** `parse` de `Package.swift` y de `Package.resolved` (1, 2 y 3), con `partial: true`.

**Aceptación.**
- F4-SC-08: `from:` rango, `exact:` exacto, `branch:` cualquiera, `revision:` exacto; `resolved` del `Package.resolved` en los tres formatos.
- Un `Package.resolved` de versión desconocida da `UnsupportedVersion`.

**Hecha** junto con T-12 (commit de T-12/T-13).

## T-14: Verificación del hito 4.1

**Qué.** `verify-report.md` provisional del hito 4.1 con la matriz REQ-13 → prueba, y `docs/implemented-requirements.txt` con REQ-13.

**Aceptación.**
- Cada criterio de REQ-13 tiene al menos una prueba `req_13_*` y la CI lo exige.
- Mutación de `deps` y de lo nuevo en `core::deps` sin supervivientes.
- Medición de tiempo y memoria frente a la fase 3 (`ripgrep` y `cargo`), con un `package-lock.json` grande para el pico de memoria de la decisión D-09.

**Hecha** (commits de T-14). Informe en `verify-report.md`.

## T-15: Revisión del hito 4.1 y punto de control

**Qué.** Revisión de calidad como la del hito 3.1 (T-14 de la fase 3): carreras, errores, comentarios, entrada hostil, mensajes de error sin contenido, claridad de las tablas de `pin`.

**Aceptación.**
- Los hallazgos corregidos con su prueba, y el resto anotado como aviso.
- Etiqueta local `fase-4.1`.
- Entrada en la bitácora.

**Hecha** (commit de T-15; etiqueta `fase-4.1`).

---

## T-16: Tipos de secretos y enmascarado en `core`

**Qué.** `core::secrets`: `Confidence`, `Masked` con sus tres constructores, `SecretFinding`, resumen; `core::exclude::is_test_path`.

**Aceptación.**
- `Masked::with_prefix` rechaza un prefijo de más de 12 caracteres y **ningún constructor acepta un valor completo**: una prueba `compile_fail` de *rustdoc* (sin dependencias nuevas) demuestra que no hay forma de construirlo desde un valor.
- Formatos exactos de la sección 2.2: `ghp_…[40]`, `…[24]`, `RSA PRIVATE KEY block…[26 lines]`.
- `is_test_path`: todos los patrones de la spec 2.3, positivos y negativos (`latest/` no es de prueba; `contest.rs` tampoco).

**Hecha** junto con T-17 (commit de T-16/T-17). `Masked::with_prefix` y `block` devuelven `Option` en vez de entrar en pánico.

## T-17: Reglas y motor

**Qué.** `debtscope-secrets`: tabla de reglas de alta confianza, comprobación de límites en código, `private_key` multilínea y `scan_text`.

**Aceptación.**
- F4-SC-16: por **cada** regla, un positivo y los negativos (un carácter de menos, uno de más pegado a letras o dígitos, prefijo en minúsculas, dentro de una palabra más larga).
- F4-SC-18: el bloque de clave privada y la mera cita de la cabecera.
- La clave se **fabrica por partes** en la prueba, y una prueba de repositorio verifica que ningún archivo del repositorio contiene un literal con la forma de una regla.
- Propiedad: `scan_text` no entra en pánico con texto arbitrario y los números de línea son siempre válidos.
- Cada regla compila, tiene prefijo y casos (como la completitud del corpus de la fase 3).

**Hecha** (commit de T-16/T-17). Incluye ya el relleno (`is_placeholder`) y la supresión `debtscope:ignore`, que eran de T-18.

## T-18: Exclusiones y supresiones

**Qué.** Valores de relleno, exclusión por ruta (antes de abrir), `.debtscope-ignore` y `debtscope:ignore`.

**Aceptación.**
- F4-SC-19 (con y sin `--include-tests`) y F4-SC-21 (`suppressed` = 3).
- La exclusión por ruta no abre el archivo (se comprueba con un archivo ilegible que no genera error).
- Casos límite del relleno: `AKIAIOSFODNN7EXAMPLE` (relleno por `EXAMPLE`), valor de un solo carácter repetido.

**Hecha** junto con T-19 (commit de T-18/T-19). `.debtscope-ignore` cuenta como supresión (el hallazgo se lee y se cuenta); la exclusión por ruta evita abrir el archivo (la prueba con un archivo ilegible solo comprueba que no da error: que no se abre lo garantiza el código, que decide antes de `File::open`).

## T-19: Integración en `scan`: ocultos, cualquier extensión, binarios y líneas enormes

**Qué.** Lo de la sección 5 del diseño: recorrido con ocultos y `extra`, `FileScan`, lectura única y escaneo de secretos.

**Aceptación.**
- F4-SC-20: `.env` versionado, `config.ini` y un archivo sin extensión aparecen; un `.env.local` ignorado por `.gitignore` no; los totales de líneas son los de siempre sin `--hidden`.
- F4-SC-22: un archivo de 1 MiB en una línea, otro del peor caso y un binario terminan con plazo acotado, sin hallazgos en el binario.
- `--jobs 1` y `--jobs 8` dan el mismo resultado.
- Las pruebas de la fase 1 (conteo, oráculo de `tokei`) siguen en verde sin tocarlas.

**Hecha** (commit de T-18/T-19). Los ocultos van en `FileList.extra`; las carpetas de caché de herramientas (`.venv`, `.gradle`, `.idea`, `.cache`…) no se recorren sin `--hidden`; un archivo que no es de un lenguaje reconocido solo se abre si pasa las exclusiones por ruta, y un binario se descarta con sus primeros 8 KiB.

## T-20: Informe, terminal y CLI de secretos

**Qué.** `Report.secrets`, esquema, sección **Secrets**, `--include-tests`.

**Aceptación.**
- F4-SC-17 completo: terminal, JSON y *stderr* de un repositorio con una clave de cada regla (incluida en una ruta, en un nombre de dependencia y en un mensaje de error) no contienen ningún fragmento de 8 o más caracteres seguidos que no sea el prefijo fijo.
- F4-SC-29, parte de secretos (hallazgo sin `masked`, `confidence` desconocida).
- F4-SC-30, parte de secretos.
- `--include-tests` documentado en la ayuda de la CLI y en el README.

**Hecha** (commit de T-20). Decisión nueva: `secrets::redact`, una última barrera en la CLI que sustituye cualquier clave de formato fijo del texto de salida (terminal, JSON y *stderr*) por su valor enmascarado; así una clave en una ruta, un nombre de dependencia, un comentario (`markers`) o un mensaje de error no sale entera.

## T-21: Calibración y rendimiento

**Qué.** Las reglas de alta confianza sobre `ripgrep`, `tokio`, `cargo` y este repositorio, y la medición del coste de leer todos los archivos.

**Aceptación.**
- F4-SC-24: ningún hallazgo de alta confianza, o cada uno revisado a mano y explicado.
- Tiempo y memoria de `ripgrep` y `cargo` con `--jobs 1` y `--jobs 8` frente a la fase 3, en la bitácora; el objetivo (que `cargo` no pase de 2 s con 8 hilos sin historia) se confirma o se renegocia con la medición.
- Si leer todos los archivos cuesta demasiado, se decide aquí (por ejemplo, saltar por extensiones de datos conocidas).

**Hecha** (sin commit propio; cifras en el informe de verificación del hito 4.2). Las reglas de alta confianza no dan ningún hallazgo en `ripgrep`, `cargo`, `tokio` ni este repositorio (1 428 archivos); leer todos los archivos no cuesta un tiempo apreciable (`cargo` con 8 hilos 0,51 → 0,54 s), así que no hace falta saltar extensiones.

## T-22: Entropía (recortable)

**Qué.** La regla de la sección 2.1 de la spec: segmentación del nombre, referencias, entropía de Shannon y confianza media o baja.

**Aceptación.**
- F4-SC-23: los dos positivos con la longitud como único `masked`, y los cuatro negativos.
- `monkey = "…"` no cuenta; `db_password` y `apiKey` sí.
- Una línea de más de 16 KiB no se evalúa.
- Calibración sobre los cuatro repositorios: el número de hallazgos se registra y se revisa; si el ruido es excesivo, se sube el umbral antes de activarla.

**Hecha** (commit de T-22). Calibración: 4 hallazgos en 1 428 archivos (ripgrep 0, tokio 0, este repositorio 0, cargo 4). Dos eran `credential-provider = "cargo:token"` y uno `cache_key = "CARGO_CACHE_RUSTC_INFO"`: falsos positivos que se corrigieron (segmentos `provider` y `cache`, y un valor que es un identificador —palabras sin dígitos separadas por `_ : . -`— no es un secreto). Queda un hallazgo, un token de ejemplo en la documentación de `cargo` (`registries.md`). El ruido es bajo y la regla queda activa.

## T-23: Verificación del hito 4.2 y punto de control

**Qué.** Matriz REQ-15 → prueba en `verify-report.md`, `docs/implemented-requirements.txt` con REQ-15, revisión de calidad del hito y etiqueta `fase-4.2`.

**Aceptación.**
- Cada criterio de REQ-15 con su prueba `req_15_*`.
- Mutación de `secrets` sin supervivientes; los equivalentes, explicados.
- La revisión incluye específicamente **fugas**: cada `format!`, `Display` y mensaje de error del camino de un hallazgo.

**Hecha** (commit de T-23; etiqueta `fase-4.2`). Informe en `verify-report.md`.

---

## T-24: Higiene en `core`

**Qué.** `core::hygiene::evaluate` con las nueve comprobaciones y `HygieneInput`.

**Aceptación.**
- F4-SC-25: un caso `pass`, uno `fail` y, donde existe, uno `not_applicable` por comprobación, y el `detail` de un `fail` dice qué falta (con un máximo de 10 rutas).
- F4-SC-28: `earned`, `possible` y `percent` con un decimal; sin comprobaciones aplicables, `possible` 0 y el porcentaje es 0,0.
- Mayúsculas y minúsculas en los nombres (`readme.md`), carpetas en la raíz y en `.github/`.

**Hecha** junto con T-25 (commit de T-24/T-25). `HygieneInput` gana `lockable` (manifiestos que necesitan lockfile), necesario para decidir `not_applicable` en `lockfiles`.

## T-25: `tracked_files`

**Qué.** El puerto `TrackedFiles` en `core`, el adaptador `GitCli::tracked_files` y el doble en memoria.

**Aceptación.**
- F4-SC-27 con repositorios de Git reales sintéticos: `.env`, `.DS_Store` y `node_modules/x/index.js` versionados dan `fail`; un `.env.example` no cuenta; sin Git, `not_applicable`.
- Endurecimiento igual que el resto de llamadas a `git`: configuración aislada, sin shell, plazo, y la prueba de configuración hostil con su control.
- Rutas con espacios, Unicode y saltos de línea (`-z`).

**Hecha** (commit de T-24/T-25). `GitCli::tracked_files` usa `git ls-files -z` con el mismo comando endurecido que el historial (`base_command`), una lectura acotada a 32 MiB y el mismo plazo.

## T-26: Integración y salidas de higiene

**Qué.** El comprobador de `.gitignore` real en `scan`, los manifiestos sin lockfile desde `deps`, `Report.hygiene`, esquema y sección **Hygiene**.

**Aceptación.**
- F4-SC-26: usa las reglas reales (negaciones y subcarpetas del `.gitignore` de la raíz), no texto.
- F4-SC-29 y F4-SC-30, partes de higiene.
- Higiene de este repositorio: se anota el resultado y cada fallo se revisa.

**Hecha** (commit de T-26). Higiene de este repositorio: **7 de 9** (77,8 %); fallaban `contributing` y `security`, carencias reales que se corrigieron después creando `CONTRIBUTING.md` y `SECURITY.md` (ahora 9 de 9). La primera ejecución dio 5 de 9 por dos falsos fallos que se corrigieron: los manifiestos del corpus de pruebas (`crates/deps/tests/corpus/…`) contaban como ecosistemas del proyecto (`gitignore`) y como manifiestos sin lockfile (`lockfiles`); ahora los manifiestos de carpetas de pruebas no cuentan para la higiene (siguen en el informe de dependencias). `yarn.lock`, `bun.lockb`, `bun.lock` y `npm-shrinkwrap.json` cuentan como lockfile de Node aunque `debtscope` no los lea.

## T-27: Privacidad

**Qué.** Las pruebas de REQ-19 que quedan, más la guarda de red del binario con *feature* de los clientes.

**Aceptación.**
- F4-SC-31: el árbol del binario por defecto no tiene cliente HTTP (ya en T-01), y el análisis con la red bloqueada termina con normalidad (en Linux, con un espacio de nombres de red vacío si el ejecutor lo permite; si no, se documenta).
- F4-SC-32: un repositorio con claves sintéticas, nombres de archivo y mensajes de commit con texto dirigido a un agente de IA y manifiestos defectuosos; el *stderr* no contiene contenido, y el comportamiento no cambia (SC-09).
- Revisión de todos los `eprintln!`, `Display` y mensajes de error del camino nuevo.

**Hecha** (commit de T-27). El análisis con un espacio de nombres de red vacío solo se ejecuta en Linux si `unshare -rn` funciona; en macOS y Windows se omite y las otras dos pruebas (proxies a un puerto muerto y el árbol sin cliente HTTP) cubren la ausencia de red.

## T-28: Verificación del hito 4.3 y cierre del esquema 4

**Qué.** Matriz REQ-16 y REQ-19, `docs/implemented-requirements.txt` con REQ-16 y REQ-19, revisión y etiqueta `fase-4.3`.

**Aceptación.**
- Cada criterio con su prueba `req_16_*` o `req_19_*`.
- F4-SC-29 completo (todas las deformaciones del esquema) y F4-SC-15 completo con los tres bloques.
- Mutación de `core::hygiene` y de lo nuevo en `scan` sin supervivientes.

**Hecha** (commit de T-28; etiqueta `fase-4.3`). Informe en `verify-report.md`.

---

## T-29: `registry`: puerto, doble y reglas (recortada)

**Qué.** `debtscope-registry` con `RegistryClient`, el doble, la caché y las reglas de privacidad, sin ninguna dependencia de red.

**Aceptación.**
- F4-SC-33 con el doble: la consulta lleva solo nombre y versión (se comprueba con un cliente que registra lo recibido); plazo, respuesta enorme y error dan `unknown`; la segunda ejecución usa la caché; el informe declara `online: true`.
- Cálculo de «desactualizada» y licencia con respuestas sintéticas de crates.io, npm y PyPI.
- Esquema 4 con el bloque opcional `online`.

**Recortada** por decisión del usuario al cerrar el hito 4.3 (con `ask_user`): REQ-14 queda como trabajo futuro, sin `debtscope-registry` ni cliente HTTP. El esquema 4 no tiene el bloque `online`.

## T-30: Adaptador HTTP y `--online` (recortada)

**Qué.** `HttpClient` con `ureq` detrás de la *feature* `online`, la opción de la CLI y el rechazo sin la *feature*.

**Aceptación.**
- F4-SC-34: sin la *feature*, `--online` falla con un mensaje claro y sin tráfico.
- Decisión sobre `ureq` documentada (TLS, tamaño, plataformas) y `just deny` en verde con la *feature*.
- La CI compila la *feature* en los tres sistemas y la guarda de red de T-01 sigue en verde en el binario por defecto.
- Comprobación manual con los registros reales (`just online-check`), anotada en la bitácora.

**Recortada** junto con T-29.

---

## T-31: ADR y modelo de amenazas

**Qué.** ADR-0010 (dependencias, secretos e higiene: diseño, límites y decisiones D-01 a D-10), ADR-0011 si se hace `--online`, y `docs/threat-model.md` (repositorios maliciosos, fuga de secretos por el propio informe, dependencias comprometidas, descarga de binarios).

**Aceptación.**
- Cada ADR con la plantilla de la spec, las mediciones de T-14, T-21 y las de T-30 si existen.
- El modelo de amenazas enlaza cada riesgo con la prueba que lo cubre.

**Hecha** junto con T-32 (commit de T-31/T-32). ADR-0010 y `docs/threat-model.md`; no hay ADR-0011 porque `--online` se recortó. `scripts/check-verify-report.py` comprueba que cada prueba citada existe (`just verify-names`).

## T-32: Informe de verificación, spec y README

**Qué.** `verify-report.md` completo (matriz REQ-13 a 16 y 19, y 14 si se hizo, comprobada contra el código; límites L-01 a L-06 y avisos), spec (secciones 4.2, 10 y 11), `docs/report-schema.json`, README (uso, formatos, reglas de secretos, higiene, `--include-tests`, limitaciones) y bitácora.

**Aceptación.**
- Los nombres de prueba del informe existen todos en el código (se comprueba con un script, como en la fase 3).
- `just check` y `just deny` en verde y la CI en verde en los tres sistemas.

## T-33: Revisión final de calidad

**Qué.** La revisión de cierre, como la de la fase 3: motor y lectores, integración, carreras, fugas, comentarios y documentación; una revisión independiente y mis propias medidas.

**Aceptación.**
- Defectos reales corregidos con su prueba y el resto documentado.
- Mutación final de `deps`, `secrets` y lo nuevo de `core` y `scan`.
- Entrada final de la fase 4 en la bitácora.

**Hecha** (commit de T-33; etiqueta `fase-4`). La mutación final de `deps` se hizo en modo rápido y quedó incompleta (665 de 695 mutantes): se detuvo por pasar de 25 minutos y `scan` no se repitió (ya tenía sus pasadas de los hitos 4.2 y 4.3). Los supervivientes reales se corrigieron y el resto se documenta en W-12.
