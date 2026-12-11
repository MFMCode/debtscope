# Propuesta: fase 4, dependencias, secretos e higiene

## Intención

Que `debtscope analyze` responda tres preguntas más sobre un repositorio, además de dónde está su complejidad y quién la conoce:

1. **¿De qué depende y con qué rigor?** Qué dependencias declara cada manifiesto, a qué versión se resuelven, cuáles no están fijadas y cuáles aparecen con más de una versión.
2. **¿Hay secretos expuestos?** Claves y credenciales en el árbol de trabajo, siempre **enmascaradas**: ninguna salida contiene jamás un secreto completo.
3. **¿Está cuidado el repositorio?** Una lista de comprobaciones de higiene con su desglose (README, licencia, CI, `.gitignore`, lockfiles, archivos que no deberían estar versionados...), sin un número único sin explicar.

Requisitos que cubre: REQ-13, REQ-15, REQ-16 y REQ-19 de [`docs/spec.md`](../../../docs/spec.md); REQ-14 (`--online`) como hito deseable al final; REQ-04 (el esquema crece a la versión 4) y RNF-04 y RNF-06 (entrada no confiable y explicabilidad). Los escenarios SC-03 (secreto enmascarado), SC-08 (sin red por defecto) y SC-09 (instrucciones dentro del repositorio) son criterios de salida de esta fase.

## Evidencia previa (comprobada antes de escribir esta propuesta)

- **Herramientas de oráculo disponibles en este equipo:** `cargo metadata` (Rust 1.100.1) y `npm` (12.0.2) para contrastar las dependencias que lea `debtscope` con las que declaran el propio gestor; Python 3.9 y Node para fabricar casos.
- **Dependencias candidatas** (consultadas en crates.io el 2026-12-11; todas con licencia `MIT OR Apache-2.0`, dentro de la política de `deny.toml`, y rust-version ≤ 1.85, por debajo del 1.100 del proyecto):

| Crate | Versión | Para qué | Nota |
|---|---|---|---|
| `toml` | 1.2.3 | `Cargo.toml`, `Cargo.lock`, `pyproject.toml`, `libs.versions.toml` | Es el estándar de facto; 1 300 millones de descargas |
| `serde_json` | ya en el árbol | `package.json`, `package-lock.json`, `Package.resolved` | Sin coste nuevo |
| `yaml-rust2` o `saphyr` | 0.13.2 / 0.4.1 | `pnpm-lock.yaml` | `serde_yaml` está marcado como obsoleto (`+deprecated`); se decide en el diseño, con un caso de prueba de alias anidados |
| `regex` | 1.13.2 | Reglas de secretos | Ya está en el árbol como dependencia de desarrollo (`criterion`); su motor es de tiempo lineal, sin retroceso: un archivo hostil no puede colgarlo |
| `ureq` | 3.6.0 | Cliente HTTP de `--online` | Solo en el hito 4.4 y detrás de una *feature*; se decide entonces |

- **Qué cambia en la lectura de archivos.** Hoy `scan::process_file` **no abre** los archivos de un lenguaje no reconocido, y un secreto puede estar en un `.env`, un `.pem` o un `config.ini`. La fase 4 necesita leer (con los mismos límites) todo archivo de texto. Es el cambio más delicado de la fase y se mide (RNF-01).

## Alcance

### Dentro
- **Hito 4.1, dependencias** (REQ-13): lectores puros por ecosistema en un crate nuevo, `debtscope-deps`:
  - Rust: `Cargo.toml` y `Cargo.lock`.
  - Node: `package.json`, `package-lock.json` (formatos 1, 2 y 3) y `pnpm-lock.yaml`.
  - Python: `requirements.txt` y `pyproject.toml` (PEP 621 y Poetry).
  - Versiones sin fijar y duplicados de versión.
  - Manifiestos malformados registrados, sin detener el análisis; nada se ejecuta nunca.
  - **Al final del hito, recortable:** Gradle (`libs.versions.toml` y coordenadas por patrón) y Swift (`Package.resolved` y patrones), marcados como **parciales** (REQ-13.2).
- **Hito 4.2, secretos** (REQ-15): crate nuevo `debtscope-secrets` con reglas como datos, enmascarado, exclusiones por defecto y supresiones (`.debtscope-ignore` y `debtscope:ignore`).
  - **Al final del hito, recortable:** entropía asociada a nombres como `key`, `token`, `secret` o `password`, con confianza media o baja.
- **Hito 4.3, higiene** (REQ-16) y privacidad (REQ-19): comprobaciones con puntuación desglosada, archivos versionados que no deberían estarlo (consultando a Git) y las pruebas de que, sin `--online`, no hay ninguna petición de red ni ningún cliente HTTP compilado, ni el registro ni las salidas contienen contenido del repositorio.
- **Informe:** esquema **versión 4** con los bloques `dependencies`, `secrets` e `hygiene`, y sus secciones en la terminal.
- **Hito 4.4, `--online`** (REQ-14, **deseable y recortable**): crate `debtscope-registry`, aislado y detrás de una *feature*, con un doble de pruebas sin red.
- Cierre: ADR, `verify-report.md`, README, spec y revisión final, como en las fases anteriores.

### Fuera
- Búsqueda de secretos en la historia de Git (trabajo futuro de la spec): solo el árbol de trabajo.
- Bases de avisos de seguridad de dependencias (RUSTSEC, GHSA) y análisis de licencias sin `--online`.
- Resolver dependencias transitivas que no estén en un lockfile, o ejecutar un gestor de paquetes (REQ-13.4).
- Otros ecosistemas (Go, Ruby, PHP, .NET...).
- Informe HTML (fase 5) y su escape de datos externos (SC-04): esta fase deja los datos listos en el JSON.
- Corrección o rotación de secretos, y cualquier verificación contra el proveedor (nunca se prueba una credencial).

## Decisiones de alcance

| # | Decisión | Alternativa descartada | Motivo |
|---|---|---|---|
| 1 | **Las dependencias directas salen del manifiesto y la versión resuelta, del lockfile**; las transitivas solo se cuentan (total bloqueado) | Listar el árbol completo | Un árbol de Node tiene miles de nodos y no aporta a la deuda; el total y los duplicados sí |
| 2 | **«Sin fijar»** = el requisito admite más de una versión (`*`, `^`, `~`, rangos, `latest`, vacío) o no tiene versión; una dependencia con lockfile **resuelto** sigue marcada, pero se informa también si está bloqueada | Marcar solo las que no tienen lockfile | Es el dato que pide REQ-13.3 y la combinación («declarada con rango pero bloqueada») es la información útil |
| 3 | **«Duplicado»** = el mismo paquete con **dos o más versiones distintas en el mismo lockfile** | Cualquier repetición de nombre entre manifiestos | Un monorepo con el mismo requisito en cinco manifiestos no es una deuda; dos versiones de `syn` en el mismo árbol, sí |
| 4 | **Los secretos se enmascaran en el origen**: el valor completo no sale del módulo que lo encuentra | Enmascarar al imprimir | Una sola frontera hace verificable REQ-15.4: el informe ni siquiera tiene el valor |
| 5 | **Las reglas de secretos son datos** (una tabla, como en la fase 3), cada una con casos positivos y negativos | Código por proveedor | Añadir una regla no toca el motor (skill `add-secret-rule` de la spec) |
| 6 | **Las claves de prueba se construyen en tiempo de ejecución** (por partes) y nunca figuran enteras en el código fuente | Cadenas literales | La protección de empuje de GitHub bloquea el *push* de lo que parece una credencial; además AGENTS.md exige datos sintéticos |
| 7 | **La higiene es una lista de comprobaciones con sus puntos**, y el total es su suma con el desglose a la vista | Un porcentaje único | REQ-16.2 y la decisión de evitar «un único número sin desglose» |
| 8 | **Esquema JSON versión 4** | Campos opcionales en la 3 | ADR-0004: todo cambio de forma sube la versión |
| 9 | **Los lectores de manifiestos son funciones puras sobre texto**; `scan` lee los archivos con los límites ya existentes | Lectores que abren archivos | Se prueban sin disco y el control de límites queda en un solo sitio |

## Enfoque

1. **Tipos y funciones puras en `core`** donde no hace falta ninguna dependencia (modelo de dependencias, clasificación de «sin fijar», duplicados, comprobaciones de higiene sobre una lista de rutas, enmascarado). `core` sigue sin depender de `toml`, de `regex` ni de nada de red (lo vigila `rnf_05`).
2. **`debtscope-deps`**: un lector por formato, de texto a modelo. **`debtscope-secrets`**: motor de reglas sobre texto.
3. **Integración en `scan`**: una sola lectura por archivo; el resultado de cada archivo (complejidad, dependencias, secretos) vuelve en `FileOutcome` y se agrega de forma determinista.
4. **Informe y salidas**: bloques nuevos en JSON y terminal.
5. **Todo con TDD**, tarea a tarea, con oráculos externos donde existen (`cargo metadata`, `npm ls`), casos sintéticos positivos y negativos para cada regla de secretos, propiedades y mutación por módulo.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Fuga de un secreto en cualquier salida, mensaje de error o registro | El valor completo no sale del motor (decisión 4); una prueba recorre **todas** las salidas (terminal, JSON y *stderr*) y exige que ninguna contenga el valor ni un fragmento de 8 o más caracteres |
| Falsos positivos de secretos (el riesgo de credibilidad de la herramienta) | Reglas de alta confianza con prefijo y longitud exactos, exclusiones por defecto, niveles de confianza y calibración sobre `ripgrep`, `tokio`, `cargo` y este repositorio (cero hallazgos de alta confianza esperados) |
| Manifiestos hostiles: JSON o TOML con anidamiento extremo, YAML con alias anidados, archivos de varios MiB | Límite de tamaño específico para manifiestos, profundidad acotada, recorrido sin recursión no acotada y pruebas de entrada hostil por formato, como en la fase 3 |
| Que alguien pueda hacer ejecutar código (`build.rs`, `setup.py`, scripts de `package.json`, `build.gradle`) | Solo se lee texto; una prueba con un repositorio que intenta escribir un archivo al «ejecutarse» exige que no aparezca |
| Cada formato de lockfile cambia de versión (`package-lock` 1, 2 y 3; `pnpm-lock` 6 y 9; `Package.resolved` 1, 2 y 3) | Se admiten las versiones vigentes, y una desconocida se informa como error de ese manifiesto (REQ-13.5) |
| Leer todos los archivos de texto sube el tiempo y la memoria | Medición con `ripgrep` y `cargo` frente a la fase 3, con objetivo documentado |
| Dependencias nuevas (`toml`, YAML, `regex`, cliente HTTP) | Licencia, mantenimiento, tamaño y plataformas comprobados en el diseño; `cargo deny`; el cliente HTTP, solo en la *feature* de 4.4 |
| Higiene subjetiva (qué es un `.gitignore` adecuado) | Reglas explícitas por ecosistema, cada una con su caso de prueba y su motivo en texto |
| Gradle y Swift son difíciles de leer bien | Por mejor esfuerzo y marcados como parciales (REQ-13.2); son lo primero que se recorta del hito 4.1 |

## Hitos y criterio de salida

- **4.1 Dependencias:** coinciden con `cargo metadata` y `npm ls` en repositorios reales; manifiestos malformados y hostiles sin pánicos; nada se ejecuta; Gradle y Swift (si se hacen) marcados como parciales.
- **4.2 Secretos:** cada regla con casos positivos y negativos sintéticos; una prueba demuestra que ninguna salida contiene un secreto completo; cero falsos positivos de alta confianza en los repositorios de calibración.
- **4.3 Higiene y privacidad:** cada comprobación con su caso de prueba y la puntuación desglosada; sin `--online`, ningún cliente HTTP en el binario ni petición de red.
- **4.4 `--online` (deseable):** crates.io, npm y PyPI con un doble de pruebas sin red; solo nombre y versión de paquetes públicos; plazo, límite de tamaño y caché; el informe lo declara.
- **Cierre:** esquema 4, ADR, `verify-report.md` con la matriz requisito → prueba, README y spec al día, revisión final y la CI en verde en los tres sistemas.

Orden de recorte dentro de la fase, de primero a último: `--online` (4.4), Gradle y Swift (final de 4.1), entropía (final de 4.2).

## Plan de reversión

La fase añade tres crates (`deps`, `secrets` y, si se hace, `registry`), tipos en `core`, la lectura ampliada en `scan` y tres bloques del informe. Revertir es quitar los crates y esos tipos y volver a `schema_version` 3; los hotspots y la complejidad no dependen de ellos.

## Criterios de éxito

Los de la sección 11 de la spec para la fase 4:
- Las dependencias coinciden con `cargo metadata` y `npm ls`.
- Gradle y Swift, si entran, están marcados como parciales.
- Casos positivos y negativos de secretos y la prueba de que ninguna salida contiene un secreto completo.
- Cada comprobación de higiene con su caso y la puntuación desglosada.
