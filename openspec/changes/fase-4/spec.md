# Especificación del cambio: fase 4

> Palabras clave RFC 2119: DEBE, NO DEBE, DEBERÍA, PUEDE.
> Cada escenario enlaza con los requisitos de [`docs/spec.md`](../../../docs/spec.md).
> Todas las credenciales de los escenarios son **sintéticas** y se **construyen en tiempo de ejecución** por partes: ninguna aparece entera en el código fuente ni en la documentación.

---

## 1. Dependencias (REQ-13)

### 1.1 Qué se lee

| Ecosistema | Manifiestos | Lockfiles | Fiabilidad |
|---|---|---|---|
| Rust | `Cargo.toml` | `Cargo.lock` | completa |
| Node | `package.json` | `package-lock.json` (formatos 1, 2 y 3) y `pnpm-lock.yaml` (6.x y 9.0) | completa |
| Python | `requirements.txt` y `pyproject.toml` (PEP 621 y Poetry) | ninguno se lee: la versión fijada es la de `==` | completa |
| Gradle | `gradle/libs.versions.toml` y coordenadas `"grupo:artefacto:versión"` en `build.gradle` y `build.gradle.kts` | ninguno | **parcial** (REQ-13.2) |
| Swift | `Package.swift` (`.package(url:…)` por patrón) | `Package.resolved` (1, 2 y 3) | **parcial** (REQ-13.2) |

Solo se lee **texto**. Nunca se ejecuta un gestor de paquetes, un script de compilación, `setup.py`, `build.rs` ni código del repositorio (REQ-13.4). Los hallazgos se agrupan por **manifiesto**; un repositorio puede tener varios (monorepos y *workspaces*).

**Emparejar manifiesto y lockfile.** El lockfile de un manifiesto es el del mismo ecosistema que está en su carpeta o, si no hay, en la carpeta más cercana por encima (los *workspaces* de Cargo, npm y pnpm tienen un solo lockfile en la raíz), sin salir del repositorio.

### 1.2 Qué se informa

**De cada manifiesto:**

- `path`, `ecosystem`, `partial` (verdadero siempre en Gradle y Swift, falso en el resto), `lockfile` (ruta o ausente).
- `declared`: las dependencias **directas**, cada una con `name`, `requirement` (el texto declarado; en las dependencias `git` solo `rev:…`, `tag:…` o `branch:…`, nunca la URL, que puede llevar credenciales), `kind` (`runtime`, `dev`, `build`, `optional` o `peer`), `source` (`registry`, `path` o `git`), `pin` y `resolved`.

**De cada lockfile que use algún manifiesto** (en `lockfiles`, una sola vez aunque lo compartan cuarenta miembros de un *workspace*: así el informe no crece con el número de manifiestos):

- `path`, `ecosystem`.
- `packages`: el total de paquetes, directos y transitivos (las transitivas solo se cuentan). En npm y pnpm son pares únicos `(nombre, versión)`.
- `duplicates`: los paquetes con **dos o más versiones distintas**, con sus versiones de menor a mayor (orden natural, no el de semver).

Una «versión» que no es la de un paquete del registro (una URL, una ruta o una referencia de Git: lleva `:`) no se lista, no se resuelve y no llega al informe, porque podría llevar credenciales.

**`pin`** dice qué admite el requisito, no lo que haya en el lockfile:

| Valor | Significa | Ejemplos |
|---|---|---|
| `exact` | Una sola versión posible | Rust `=1.2.3`; Node `1.2.3`; Python `==1.2.3`; Gradle `1.2.3`; `git` con `rev` o `tag` |
| `range` | Varias versiones posibles | Rust `1.2.3` (que Cargo lee como `^1.2.3`), `^`, `~`, `>=`; Node `^1.2.3`, `1.x`, `>=1 <2`; Python `~=1.2`, `>=1`, `==1.*`; Gradle `1.+`; Swift `from:` |
| `any` | Cualquiera | `*`, `latest`, vacío, un nombre de Python sin especificador, una rama de `git` |

**`resolved`** es la versión del lockfile para esa dependencia directa (en Python, la de `==`); ausente si no hay lockfile o la dependencia no figura. Una dependencia con `source` `path` no tiene `pin` ni `resolved`.

**«Sin fijar»** (REQ-13.3) es toda dependencia con `pin` distinto de `exact`. El resumen de cada manifiesto da cuántas hay de cada `pin`, cuántas tienen `resolved` y **cuántas no son `exact` ni tienen `resolved`** (el caso grave: sin fijar y sin lockfile).

### 1.3 Errores y límites

Un manifiesto que no se puede leer **no detiene el análisis** (REQ-13.5): se añade a `errors` con su `path` y un `reason` de un conjunto cerrado (`malformed`, `unsupported_version`, `too_large`, `unreadable`). Un `detail` opcional lleva como mucho la línea y la columna del fallo y **nunca un fragmento del contenido** (un mensaje de error citando el archivo podría filtrar un secreto).

Los manifiestos y lockfiles se leen con un tope de tamaño propio, mayor que el de `--max-file-size`, porque un `package-lock.json` supera con facilidad 1 MiB. El análisis sintáctico tiene los límites de profundidad y de expansión que hagan falta para que un archivo hostil (anidamiento extremo, alias YAML anidados, arrays enormes) termine sin pánico y sin consumir memoria sin cota.

## 2. Secretos (REQ-15)

### 2.1 Qué se detecta

Cada regla es una fila de datos con un nombre, un formato exacto (prefijo y longitud, para no dar falsos positivos), una confianza y un enmascarado.

**Alta confianza** (patrones con prefijo conocido; imprescindibles):

| Regla | Formato |
|---|---|
| `aws_access_key_id` | `AKIA`, `ASIA`, `ABIA` o `ACCA` seguido de 16 caracteres `[A-Z2-7]`, sin más letras o dígitos alrededor |
| `github_token` | `ghp_`, `gho_`, `ghu_`, `ghs_` o `ghr_` seguido de 36 caracteres alfanuméricos |
| `github_fine_grained_token` | `github_pat_` seguido de 82 caracteres `[A-Za-z0-9_]` |
| `slack_token` | `xoxb-`, `xoxa-`, `xoxp-`, `xoxr-` o `xoxs-` seguido de grupos numéricos y alfanuméricos separados por guiones, de al menos 24 caracteres en total |
| `stripe_live_key` | `sk_live_` o `rk_live_` seguido de al menos 24 caracteres alfanuméricos |
| `google_api_key` | `AIza` seguido de 35 caracteres `[A-Za-z0-9_-]` |
| `npm_token` | `npm_` seguido de 36 caracteres alfanuméricos |
| `pypi_token` | `pypi-` seguido de al menos 70 caracteres `[A-Za-z0-9_-]` |
| `private_key` | La cabecera `-----BEGIN … PRIVATE KEY-----` (RSA, EC, DSA, OpenSSH, PGP, cifrada o sin tipo) **y** al menos 40 caracteres base64 en las líneas siguientes: citar la cabecera en un manual no es un hallazgo |

**Entropía** (deseable, al final del hito 4.2): una asignación a un nombre `key`, `token`, `secret`, `password`, `passwd`, `credential` o `api_key` (también como sufijo: `db_password`) de un literal de cadena que **no** sea un valor de relleno, ni una referencia (`${VAR}`, una llamada, una variable de entorno), con entropía de Shannon de al menos 3,5 bits por carácter y 16 caracteres de longitud (confianza **media**), o de al menos 3,0 bits y 8 caracteres (confianza **baja**).

### 2.2 Enmascarado

El valor completo **no sale del módulo que lo encuentra**: el informe, la terminal, los mensajes de error y el *stderr* solo reciben el valor ya enmascarado. Un hallazgo lleva `rule`, `confidence`, `path`, `line` y `masked`.

| Caso | `masked` |
|---|---|
| Regla de alta confianza con prefijo fijo | El prefijo fijo (por ejemplo `ghp_`) y la longitud: `ghp_…[40]` |
| Entropía | Solo la longitud: `…[24]` |
| `private_key` | El tipo y el número de líneas del bloque: `RSA PRIVATE KEY block…[26 lines]` |

Ninguna salida contiene un fragmento del valor de **8 o más caracteres seguidos** que no sea el prefijo fijo.

### 2.3 Qué no se mira (REQ-15.2)

Por defecto se ignoran: `.env.example`, `.env.sample`, `.env.template` y archivos `*.example` y `*.sample`; archivos de prueba (`test/`, `tests/`, `__tests__/`, `spec/`, `src/test/`, `fixtures/`, `testdata/`, `*_test.*`, `*.test.*`, `*.spec.*`, `*Test.java`, `*Tests.swift`); lockfiles; binarios; archivos generados o vendorizados (spec 4.2, punto 4); y los valores evidentes de relleno (que contienen `changeme`, `change_me`, `example`, `dummy`, `placeholder`, `your_`, `xxxx`, `****`, `<…>` o `...`, o son un solo carácter repetido). La opción `--include-tests` **incluye** los archivos de prueba.

Los archivos ocultos (`.env`, `.npmrc`, `.github/`…) **se leen para los secretos** aunque no se pase `--hidden`, salvo `.git/` y las carpetas de caché de herramientas (`.venv`, `.tox`, `.mypy_cache`, `.pytest_cache`, `.ruff_cache`, `.gradle`, `.cache`, `.next`, `.nuxt`, `.idea`, `.terraform`), que solo se recorren con `--hidden`; no cambian los totales de líneas. Los archivos ignorados por `.gitignore` **no se leen**: no están en el repositorio.

Se leen los archivos de **cualquier extensión**, aunque `debtscope` no reconozca su lenguaje, con los mismos límites de tamaño, de binarios y de UTF-8.

### 2.4 Supresiones (REQ-15.3)

- **`.debtscope-ignore`** en la raíz: patrones de ruta con la sintaxis de `.gitignore`, solo para los secretos.
- **`debtscope:ignore`** en un comentario de la misma línea o de la línea anterior.

Un hallazgo suprimido no aparece, pero se cuenta en `suppressed`.

### 2.5 Robustez (REQ-15.5)

Las reglas usan un motor de tiempo lineal. Una línea enorme (de más de 16 KiB) solo se examina con las reglas de prefijo, nunca con la de entropía. Un binario se descarta. El coste de un archivo es lineal en su tamaño (y no pasa de `--max-file-size`): no hay un plazo por archivo, porque el motor no es recursivo ni retrocede.

## 3. Higiene (REQ-16)

Una **lista de comprobaciones**. Cada una tiene un `id`, un `status` (`pass`, `fail` o `not_applicable`), un `detail` en texto y vale **1 punto**. La puntuación es `earned / possible` con `possible` igual al número de comprobaciones aplicables; se informa de las tres cifras y de cada comprobación. No hay un porcentaje sin desglose.

| `id` | Comprobación | Pasa si | No aplicable si |
|---|---|---|---|
| `readme` | README | existe en la raíz `README`, `README.md`, `.rst`, `.txt` o `.adoc` | nunca |
| `license` | Licencia | existe en la raíz un archivo que empieza por `LICENSE`, `LICENCE` o `COPYING`, o `UNLICENSE` | nunca |
| `contributing` | Guía de contribución | existe `CONTRIBUTING.*` en la raíz, en `.github/` o en `docs/` | nunca |
| `security` | Política de seguridad | existe `SECURITY.md` en la raíz, en `.github/` o en `docs/` | nunca |
| `tests` | Pruebas | hay una carpeta o archivos de prueba (mismos patrones que 2.3) | nunca |
| `ci` | Integración continua | existe `.github/workflows/*.yml` o `*.yaml`, `.gitlab-ci.yml`, `Jenkinsfile`, `.circleci/config.yml`, `azure-pipelines.yml`, `.travis.yml`, `bitbucket-pipelines.yml` o `.buildkite/` | nunca |
| `gitignore` | `.gitignore` adecuado | existe en la raíz **y** ignora el artefacto de cada ecosistema detectado: Rust `target/`, Node `node_modules/`, Python `__pycache__/` o `.venv/`, Gradle `build/` o `.gradle/`, Swift `.build/` | nunca |
| `lockfiles` | Lockfile por manifiesto | cada manifiesto de Rust, Node y Python tiene el suyo (en Python: `requirements.txt` con todo `==`, o `poetry.lock`, `uv.lock`, `pdm.lock` o `Pipfile.lock` al lado) y cada manifiesto de Swift tiene `Package.resolved` | no hay ningún manifiesto de esos |
| `tracked_files` | Nada versionado que no deba | Git no versiona `.env` (salvo los de ejemplo), `node_modules/`, `target/`, `__pycache__/`, `*.pyc`, `.DS_Store`, `*.log`, claves privadas (`*.pem`, `*.p12`, `*.keystore`, `id_rsa`, `id_ed25519`) | no es un repositorio de Git o falta `git` |

El `detail` de una comprobación fallida dice qué falta o qué archivos sobran (con un máximo de 10 rutas).

## 4. Informe, versión 4

El JSON pasa a `schema_version` 4 con tres bloques nuevos en la raíz (todos obligatorios):

- **`dependencies`:** `manifests` (ordenados por ruta), `lockfiles` (por ruta), `errors` (por ruta) y un `summary` con los totales por ecosistema.
- **`secrets`:** `summary` (`total`, `high`, `medium`, `low`, `suppressed`, `files_scanned`) y `findings` ordenados por ruta, línea y regla.
- **`hygiene`:** `earned`, `possible`, `percent` (un decimal) y `checks` en el orden de la tabla de la sección 3.

La terminal añade tres secciones (**Dependencies**, **Secrets** y **Hygiene**), con los 20 primeros hallazgos o paquetes duplicados y el desglose de higiene completo. El JSON y la terminal son idénticos con cualquier `--jobs` (SC-07).

## 5. Privacidad (REQ-19)

- **Sin red por defecto.** Sin `--online`, no se hace ninguna petición. El binario por defecto **no contiene ningún cliente HTTP**: el cliente solo existe con la *feature* `online` (4.4).
- **Registros y *stderr*.** No incluyen contenido del repositorio: ni líneas de archivos, ni valores de dependencias, ni mensajes de commit, ni nombres de autor. Un fallo cita ruta y categoría, nunca contenido.

## 6. `--online` (REQ-14, hito 4.4, deseable)

Solo con `--online`: `debtscope` consulta crates.io, npm y PyPI para saber la última versión y la licencia de las dependencias directas con `source` `registry`. Envía **únicamente el nombre y la versión** de paquetes públicos (REQ-14.2). El cliente tiene plazo, límite de tamaño de respuesta y caché local, el informe declara que se usó la red (`online: true`) y, si la red falla, los campos quedan como `unknown` sin fallar (REQ-14.3 y 14.4). Todo detrás de un puerto con un doble de pruebas, sin red en las pruebas.

## Diferencias y límites conocidos (se publican en el informe de verificación)

- **L-01.** Un repositorio con un lockfile que `debtscope` no lee (`yarn.lock`, `poetry.lock`, `Pipfile.lock`, `gradle.lockfile`) no tiene versiones resueltas en esas dependencias; solo cuenta para `lockfiles` si es Python.
- **L-02.** Gradle y Swift son por patrón: construcciones dinámicas (variables, bucles, `ext`) no se resuelven. Resultado parcial.
- **L-03.** Las dependencias transitivas solo se cuentan; sus requisitos no se analizan.
- **L-04.** Solo el árbol de trabajo: un secreto ya borrado pero presente en la historia de Git no se detecta.
- **L-05.** Las reglas de alta confianza no cubren todos los proveedores; la entropía produce falsos positivos por diseño y por eso es de confianza media o baja.
- **L-06.** La comprobación `gitignore` usa solo el `.gitignore` de la raíz: los de subcarpetas y `.git/info/exclude` no se consideran.

## Enfoque

1. **`core`** (sin dependencias nuevas): modelo de dependencias, clasificación de `pin`, duplicados, comprobaciones de higiene sobre una lista de rutas, enmascarado y reglas de exclusión. Todo puro.
2. **`debtscope-deps`:** un lector por formato, de texto a modelo, sin disco.
3. **`debtscope-secrets`:** el motor de reglas, de texto a hallazgos ya enmascarados.
4. **`scan`:** una lectura por archivo; ahora también lee ocultos (solo para secretos e higiene) y archivos de lenguaje no reconocido.
5. **Informe y CLI:** bloques nuevos, `--include-tests`, y en 4.4 `--online`.
6. **TDD** con oráculos externos (`cargo metadata`, `npm ls`), propiedades, mutación por módulo y una prueba que recorre todas las salidas buscando secretos.

---

## Escenarios de aceptación

### Dependencias

## F4-SC-01: Rust con `Cargo.lock` (REQ-13.1)

**Dado** un `Cargo.toml` con `serde = "1"`, `rand = { version = "=0.8.5" }`, una dependencia `path` y `tempfile = "3"` en `[dev-dependencies]`, y su `Cargo.lock`
**Cuando** se analiza
**Entonces** `declared` DEBE listar las cuatro con su `kind` (`runtime`, `runtime`, `runtime`, `dev`), su `source` y su `requirement`
**Y** `serde` DEBE tener `pin: range` y la versión de `Cargo.lock` en `resolved`, `rand` `pin: exact`, y la de `path` NO DEBE tener `pin` ni `resolved`
**Y** el lockfile DEBE aparecer en `lockfiles` con `packages` igual al número de `[[package]]`.

## F4-SC-02: *Workspace* de Cargo y dependencias heredadas (REQ-13.1)

**Dado** un *workspace* con `[workspace.dependencies]` y dos miembros que usan `serde = { workspace = true }`, y un solo `Cargo.lock` en la raíz
**Cuando** se analiza
**Entonces** DEBE haber un manifiesto por miembro, con el requisito heredado del *workspace* y `resolved` tomado del lockfile de la raíz
**Y** el manifiesto raíz virtual (sin `[package]`) NO DEBE producir dependencias directas propias más que las de `[workspace.dependencies]`.

## F4-SC-03: Node con `package-lock.json` (REQ-13.1)

**Dado** un `package.json` con `dependencies`, `devDependencies`, `optionalDependencies` y `peerDependencies`, y un `package-lock.json` en cada uno de los formatos 1, 2 y 3
**Cuando** se analiza
**Entonces** las directas DEBEN salir con su `kind` y su `resolved` correctos en los tres formatos
**Y** `packages` del lockfile DEBE coincidir con los de `npm ls` (oráculo F4-SC-14)
**Y** un formato de lockfile desconocido DEBE dar `unsupported_version` sin detener el análisis.

## F4-SC-04: Node con `pnpm-lock.yaml` (REQ-13.1)

**Dado** un `pnpm-lock.yaml` en el formato 6.x y otro en el 9.0
**Cuando** se analiza
**Entonces** las directas DEBEN salir con `resolved`, sin el sufijo de dependencias *peer* (`react@18.2.0(react-dom@18.2.0)` es `18.2.0`)
**Y** las variantes de un mismo paquete con distintos sufijos *peer* NO DEBEN contar como duplicados.

## F4-SC-05: Python con `requirements.txt` (REQ-13.1)

**Dado** un `requirements.txt` con `flask==2.3.1`, `requests>=2`, `numpy`, `black~=23.1`, `# comentario`, `-r otro.txt`, `pkg[extra]==1.0 ; python_version < "3.9"`, `foo @ git+https://…/foo.git@<sha>` y `--hash=sha256:…`
**Cuando** se analiza
**Entonces** `flask` DEBE ser `exact` con `resolved` `2.3.1`, `requests` y `black` `range`, `numpy` `any`, y `foo` `exact` con `source: git`
**Y** el extra y el marcador de entorno DEBEN ignorarse al leer el nombre y el requisito
**Y** `-r otro.txt` NO DEBE seguirse (se lee en su propio manifiesto) ni producir una dependencia.

## F4-SC-06: Python con `pyproject.toml` (REQ-13.1)

**Dado** un `pyproject.toml` PEP 621 con `dependencies`, `optional-dependencies` y `dependency-groups`, y otro con `[tool.poetry.dependencies]` y `[tool.poetry.group.dev.dependencies]`
**Cuando** se analiza
**Entonces** DEBEN leerse ambos, con `kind` `runtime`, `optional` y `dev` según corresponda
**Y** la entrada `python = "^3.11"` de Poetry NO DEBE contar como dependencia.

## F4-SC-07: Gradle por mejor esfuerzo (REQ-13.2)

**Dado** un `gradle/libs.versions.toml` con `[versions]` y `[libraries]` (con `version.ref`) y un `build.gradle.kts` con `implementation("org.example:lib:1.2.3")` y `implementation(libs.some.lib)`
**Cuando** se analiza
**Entonces** el manifiesto DEBE salir con `partial: true`
**Y** `version.ref` DEBE resolverse con `[versions]`, y la coordenada literal DEBE leerse
**Y** `libs.some.lib` DEBE resolverse con el catálogo; lo que no se pueda resolver NO DEBE inventarse.

## F4-SC-08: Swift por mejor esfuerzo (REQ-13.2)

**Dado** un `Package.swift` con `.package(url: "…", from: "1.0.0")`, `.package(url: "…", exact: "2.0.0")` y `.package(url: "…", branch: "main")`, y un `Package.resolved` en los formatos 1, 2 y 3
**Cuando** se analiza
**Entonces** el manifiesto DEBE salir con `partial: true`, con `pin` `range`, `exact` y `any` y `resolved` del `Package.resolved`.

## F4-SC-09: Sin fijar (REQ-13.3)

**Dado** dependencias con cada tipo de requisito de la tabla de 1.2, en cada ecosistema
**Cuando** se clasifican
**Entonces** cada una DEBE tener el `pin` de la tabla
**Y** el resumen DEBE contar por `pin`, las que tienen `resolved` y las que no son `exact` ni tienen `resolved`.

## F4-SC-10: Duplicados (REQ-13.3)

**Dado** un `Cargo.lock` con `syn` en las versiones 1.0.109 y 2.0.50, un `package-lock.json` con `semver` anidado en dos versiones y un `pnpm-lock.yaml` con `react` en una sola versión y dos variantes *peer*
**Cuando** se analiza
**Entonces** `duplicates` de cada lockfile DEBE contener `syn` y `semver` con sus versiones ordenadas
**Y** NO DEBE contener `react`
**Y** un mismo requisito repetido en varios manifiestos NO DEBE contar como duplicado.

## F4-SC-11: Manifiesto malformado (REQ-13.5)

**Dado** un repositorio con un `Cargo.toml` truncado, un `package.json` que no es JSON, un `pnpm-lock.yaml` vacío y otros manifiestos válidos
**Cuando** se ejecuta `analyze`
**Entonces** el análisis DEBE terminar con código 0
**Y** los tres defectuosos DEBEN estar en `errors` con su `reason`
**Y** los válidos DEBEN salir con normalidad
**Y** ningún `detail` NI mensaje DEBE contener un fragmento del archivo.

## F4-SC-12: Manifiestos hostiles (RNF-04)

**Dado** un `package.json` con 100 000 niveles de anidamiento, un `Cargo.toml` con una tabla de 1 000 000 de claves, un `pnpm-lock.yaml` con alias anidados que se expanden exponencialmente y un lockfile mayor que el tope
**Cuando** se analiza
**Entonces** el análisis DEBE terminar sin pánico, en un plazo acotado y con memoria acotada
**Y** cada uno DEBE salir en `errors` (`malformed` o `too_large`).

## F4-SC-13: Nunca se ejecuta nada (REQ-13.4)

**Dado** un repositorio cuyo `package.json` tiene un `postinstall` que crea un archivo, con un `setup.py`, un `build.rs` y un `build.gradle` que hacen lo mismo
**Cuando** se ejecuta `analyze`
**Entonces** el archivo centinela NO DEBE aparecer en ningún sitio
**Y** NO DEBE lanzarse ningún proceso que no sea `git` con argumentos fijos.

## F4-SC-14: Oráculos `cargo metadata` y `npm ls` (hito 4.1)

**Dado** este repositorio (Rust), `ripgrep`, `tokio` y `cargo`, y un proyecto de Node con `package-lock.json`
**Cuando** se comparan los paquetes y versiones de `Cargo.lock` y de `package-lock.json` con la salida de `cargo metadata` y de `npm ls --all --package-lock-only`
**Entonces** el conjunto `(nombre, versión)` leído DEBE coincidir con el del gestor, salvo las diferencias documentadas.

## F4-SC-15: Determinismo (SC-07)

**Dado** un repositorio con manifiestos, secretos y archivos de higiene
**Cuando** se ejecuta `analyze` con `--jobs 1` y con `--jobs 8`
**Entonces** el JSON DEBE ser idéntico byte a byte.

### Secretos

## F4-SC-16: Una regla, un caso positivo y varios negativos (REQ-15.1)

**Dado** cada regla de alta confianza
**Cuando** se escanea un texto con una clave sintética del formato exacto, otra con un carácter de menos, otra con un carácter de más pegado a letras o dígitos, otra con el prefijo en minúsculas y otra dentro de una palabra más larga
**Entonces** DEBE haber un hallazgo solo con la clave del formato exacto.

## F4-SC-17: Enmascarado en todas las salidas (REQ-15.4, SC-03)

**Dado** un repositorio con una clave sintética de cada regla
**Cuando** se genera la terminal, el JSON y se captura el *stderr*
**Entonces** cada hallazgo DEBE aparecer con regla, confianza, ruta, línea y `masked`
**Y** NINGUNA salida DEBE contener la clave completa ni un fragmento suyo de 8 o más caracteres seguidos que no sea el prefijo fijo
**Y** lo mismo DEBE cumplirse cuando la clave aparezca en una ruta, en un nombre de dependencia o en un mensaje de error.

## F4-SC-18: Bloque de clave privada (REQ-15.1)

**Dado** un archivo con un bloque `-----BEGIN RSA PRIVATE KEY-----` de 25 líneas base64 sintéticas, y otro que solo cita la cabecera en una frase
**Cuando** se escanea
**Entonces** DEBE haber un solo hallazgo, en la línea de la cabecera, con `masked` `RSA PRIVATE KEY block…[26 lines]`
**Y** el que solo cita la cabecera NO DEBE producir ninguno.

## F4-SC-19: Qué se ignora por defecto (REQ-15.2)

**Dado** claves sintéticas en `.env.example`, en `tests/data.json`, en `Cargo.lock`, en un binario, en `vendor/lib.js`, en un archivo con `@generated`, y con valores `changeme` y `xxxxxxxx`
**Cuando** se analiza sin y con `--include-tests`
**Entonces** NINGUNO DEBE dar hallazgo sin `--include-tests`
**Y** con `--include-tests`, solo el de `tests/data.json` DEBE aparecer.

## F4-SC-20: Ocultos, extensiones desconocidas y `.gitignore` (REQ-15.1)

**Dado** una clave sintética en un `.env` versionado, en `config.ini`, en un archivo sin extensión y en un `.env.local` ignorado por `.gitignore`
**Cuando** se analiza sin `--hidden`
**Entonces** DEBEN aparecer las tres primeras y NO la ignorada
**Y** los totales de líneas por lenguaje DEBEN ser los de siempre (los ocultos no cuentan sin `--hidden`).

## F4-SC-21: Supresiones (REQ-15.3)

**Dado** una clave sintética con `debtscope:ignore` en su línea, otra con el comentario en la línea anterior, otra en un archivo cubierto por `.debtscope-ignore` y otra sin supresión
**Cuando** se analiza
**Entonces** solo la última DEBE aparecer
**Y** `suppressed` DEBE ser 3.

## F4-SC-22: Líneas enormes y binarios (REQ-15.5)

**Dado** un archivo de 1 MiB en una sola línea, otro de 1 MiB de caracteres repetidos que enfrenta a las reglas con el peor caso, y un binario con bytes que parecen una clave
**Cuando** se analiza
**Entonces** el análisis DEBE terminar en un plazo acotado
**Y** el binario NO DEBE producir hallazgos.

## F4-SC-23: Entropía (REQ-15.1, deseable)

**Dado** `api_key = "<cadena aleatoria de 32 caracteres>"` y `db_password: "<cadena aleatoria de 12>"`, y valores que NO deben dar hallazgo (`password = "${DB_PASSWORD}"`, `token = os.environ["TOKEN"]`, `secret = "changeme"`, `key = "aaaaaaaaaaaaaaaa"`)
**Cuando** se analiza
**Entonces** los dos primeros DEBEN dar hallazgos de confianza media y baja, con `masked` solo con la longitud
**Y** los demás NO DEBEN dar ninguno.

## F4-SC-24: Calibración sin falsos positivos de alta confianza (hito 4.2)

**Dado** `ripgrep`, `tokio`, `cargo` y este repositorio
**Cuando** se ejecutan las reglas de alta confianza
**Entonces** NO DEBE haber ningún hallazgo (o cada uno DEBE revisarse a mano y explicarse)
**Y** con la entropía activada, el número de hallazgos DEBE registrarse y revisarse.

### Higiene

## F4-SC-25: Cada comprobación (REQ-16.1)

**Dado** repositorios sintéticos que cumplen y que incumplen cada comprobación de la sección 3, uno por comprobación
**Cuando** se analiza
**Entonces** cada comprobación DEBE dar `pass`, `fail` o `not_applicable` según su regla
**Y** el `detail` de un `fail` DEBE decir qué falta.

## F4-SC-26: `.gitignore` adecuado (REQ-16.1)

**Dado** un repositorio con `Cargo.toml` y `package.json` y un `.gitignore` que solo ignora `target/`
**Cuando** se comprueba `gitignore`
**Entonces** DEBE dar `fail` con el detalle «falta `node_modules/`»
**Y** con ambos ignorados DEBE dar `pass`
**Y** la comprobación DEBE usar las reglas reales del `.gitignore` (negaciones y subcarpetas incluidas) y no una búsqueda de texto.

## F4-SC-27: Archivos versionados que no deben estarlo (REQ-16.1)

**Dado** un repositorio de Git que versiona un `.env`, un `.DS_Store` y `node_modules/x/index.js`, y otro sin Git
**Cuando** se analiza
**Entonces** `tracked_files` DEBE dar `fail` con las tres rutas en el primero
**Y** `not_applicable` en el segundo
**Y** un `.env.example` versionado NO DEBE contar.

## F4-SC-28: Puntuación desglosada (REQ-16.2)

**Dado** cualquier repositorio
**Cuando** se genera el informe
**Entonces** `earned` DEBE ser el número de comprobaciones `pass`, `possible` el de las no `not_applicable` y `percent` su cociente con un decimal
**Y** el informe NO DEBE dar ninguna cifra de higiene sin las comprobaciones que la componen.

### Informe y privacidad

## F4-SC-29: Esquema 4 (REQ-04)

**Dado** el informe de un repositorio con dependencias, secretos y higiene
**Cuando** se valida con `docs/report-schema.json`
**Entonces** DEBE ser válido con `schema_version` 4
**Y** el esquema DEBE rechazar: un hallazgo sin `masked`, un `pin` desconocido, una `confidence` desconocida, una comprobación sin `detail`, un `reason` de error desconocido, un manifiesto sin `partial` y campos adicionales.

## F4-SC-30: Terminal (REQ-04)

**Dado** el mismo repositorio
**Cuando** se muestra en terminal
**Entonces** DEBEN verse las secciones **Dependencies**, **Secrets** y **Hygiene**, con los 20 primeros duplicados y hallazgos y todas las comprobaciones de higiene con su estado.

## F4-SC-31: Sin red por defecto (REQ-19.1, SC-08)

**Dado** el binario por defecto
**Cuando** se comprueba su árbol de dependencias y se ejecuta `analyze` con la red bloqueada
**Entonces** el árbol NO DEBE contener ningún cliente HTTP
**Y** el análisis DEBE completarse con normalidad.

## F4-SC-32: Registros sin contenido (REQ-19.2)

**Dado** un repositorio con claves sintéticas, nombres de archivo y mensajes de commit con texto dirigido a un agente de IA y manifiestos defectuosos
**Cuando** se ejecuta `analyze`
**Entonces** el *stderr* NO DEBE contener contenido de archivos, de manifiestos ni de commits
**Y** ese texto DEBE tratarse solo como datos, sin alterar el comportamiento (SC-09).

### `--online` (hito 4.4, deseable)

## F4-SC-33: Consulta a registros (REQ-14)

**Dado** una dependencia pública y un doble de pruebas del cliente
**Cuando** se ejecuta `analyze --online`
**Entonces** la petición DEBE llevar solo el nombre y la versión
**Y** el informe DEBE declarar `online: true` y la última versión y la licencia
**Y** un plazo agotado, una respuesta enorme o un error de red DEBEN dar `unknown` sin fallar
**Y** una segunda ejecución DEBE usar la caché local.

## F4-SC-34: Sin `--online` no hay cliente (REQ-14.1, REQ-19.1)

**Dado** el binario sin la *feature* `online`
**Cuando** se pasa `--online`
**Entonces** la CLI DEBE rechazar la opción con un mensaje claro, sin hacer ninguna petición.
