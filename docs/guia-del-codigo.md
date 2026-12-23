# Guía del código de debtscope

Para quien sabe programar en otros lenguajes (Java, Python, TypeScript…) pero **no conoce Rust**, y quiere entender el proyecto entero: qué hace cada carpeta, cada crate y cada módulo, y por qué está hecho así. Describe el estado de la versión 0.1.0 (fases 0 a 5). Los números de línea y de pruebas cambian; los nombres de archivos y de tipos son los reales.

Esta guía **no repite** lo que ya explican otros documentos: los enlaza. Léelos cuando se indique.

## Índice

1. [Cómo leer esta guía y qué documentos hay](#1-cómo-leer-esta-guía-y-qué-documentos-hay)
2. [El Rust que necesitas para leer este código](#2-el-rust-que-necesitas-para-leer-este-código)
3. [El recorrido completo de `debtscope analyze .`](#3-el-recorrido-completo-de-debtscope-analyze-)
4. [La raíz del repositorio](#4-la-raíz-del-repositorio)
5. [Los ocho crates y cómo dependen entre sí](#5-los-ocho-crates-y-cómo-dependen-entre-sí)
6. [`core`: el dominio puro](#6-core-el-dominio-puro)
7. [`scan`: recorrer y leer archivos](#7-scan-recorrer-y-leer-archivos)
8. [`structure`: complejidad cognitiva con `tree-sitter`](#8-structure-complejidad-cognitiva-con-tree-sitter)
9. [`deps`: manifiestos y lockfiles](#9-deps-manifiestos-y-lockfiles)
10. [`secrets`: detección y ocultación de secretos](#10-secrets-detección-y-ocultación-de-secretos)
11. [`history`: leer la historia de Git](#11-history-leer-la-historia-de-git)
12. [`report`: terminal, JSON y HTML](#12-report-terminal-json-y-html)
13. [`cli`: el binario `debtscope`](#13-cli-el-binario-debtscope)
14. [Cómo se prueba todo](#14-cómo-se-prueba-todo)
15. [Herramientas, CI y releases](#15-herramientas-ci-y-releases)
16. [El proceso: especificación, ADR y bitácora](#16-el-proceso-especificación-adr-y-bitácora)
17. [Recetas: cómo se cambia algo](#17-recetas-cómo-se-cambia-algo)
18. [Glosario](#18-glosario)
19. [Ruta de lectura y ejercicios](#19-ruta-de-lectura-y-ejercicios)

---

## 1. Cómo leer esta guía y qué documentos hay

### Qué es debtscope en una frase

Una herramienta de línea de comandos que analiza un repositorio y dice **dónde se concentra su deuda técnica**: qué archivos son a la vez complejos y de cambio frecuente (hotspots), quién los toca, qué cambia junto, qué dependencias están sin fijar, qué secretos hay y qué higiene tiene el repositorio. Los detalles de producto están en el [README](../README.es.md).

### Documentos que ya existen (no se repiten aquí)

| Documento | Qué explica | Cuándo leerlo |
|---|---|---|
| [`README.md`](../README.md) (en inglés) y [`README.es.md`](../README.es.md) | Qué hace, instalación, resumen de calidad y limitaciones, comparación con otras herramientas y enlaces al resto; el detalle está en [referencia](referencia.md), [desarrollo](desarrollo.md) y [calidad](calidad.md) | Primero |
| [`docs/spec.md`](spec.md) | La especificación: requisitos `REQ-NN` (con criterios), decisiones, fases (sección 11) | Cuando una pregunta sea «¿por qué hace esto?» o «¿qué se pidió?» |
| [`docs/adr/`](adr/) | 13 decisiones de arquitectura (ADR), una por tema difícil | Antes de tocar el área que cada una cubre (tabla abajo) |
| [`docs/report-schema.json`](report-schema.json) | El contrato del informe JSON (JSON Schema) | Antes de cambiar el informe |
| [`docs/threat-model.md`](threat-model.md) | Qué amenazas se consideran (el repositorio analizado es entrada no confiable) | Antes de leer cualquier código que toque archivos o salidas |
| [`docs/bitacora.md`](bitacora.md) | Diario del trabajo con agentes de IA: qué se pidió, qué se verificó, qué salió mal | Para entender el proceso y los errores ya cometidos |
| [`AGENTS.md`](../AGENTS.md) y [`CONTRIBUTING.md`](../CONTRIBUTING.md) | Reglas de trabajo, comandos y la receta «añadir un lenguaje de conteo» | Antes de contribuir |
| [`openspec/changes/fase-N/`](../openspec/changes) | Por cada fase: `proposal.md`, `spec.md`, `design.md`, `tasks.md` y `verify-report.md` | Para ver *cómo* se diseñó y verificó cada parte |
| [`docs/entrega/`](entrega) | Slides y guion del vídeo | Para una visión de 10 minutos |

### Qué ADR cubre qué

| ADR | Tema | Crates implicados |
|---|---|---|
| [0001](adr/0001-stack-y-entrega.md) | Por qué Rust, CLI y binario | todos |
| [0002](adr/0002-arquitectura-modular-y-puertos.md) | Monolito modular, `core` puro, puertos | `core` y los adaptadores |
| [0003](adr/0003-conteo-de-lineas-y-oraculo.md) | Cómo se cuenta una línea y cómo se valida | `core` (`analyze`, `language`), `scan` |
| [0004](adr/0004-informe-json-como-contrato.md) | El JSON versionado como contrato | `report` |
| [0005](adr/0005-recorrido-secuencial-y-analisis-paralelo.md) | Recorrido secuencial, análisis en paralelo | `scan` |
| [0006](adr/0006-definicion-de-hotspot.md) | Percentiles, decaimiento y cuadrantes | `core` (`churn`, `hotspot`) |
| [0007](adr/0007-acceso-a-git.md) | `git` CLI por defecto y `gix` opcional | `history` |
| [0008](adr/0008-lectura-acotada-y-plazo-de-la-historia.md) | Lectura acotada de la historia y plazo | `core::fetch`, `history` |
| [0009](adr/0009-complejidad-cognitiva-con-tree-sitter-y-tablas.md) | Complejidad cognitiva y un lenguaje por tabla | `structure` |
| [0010](adr/0010-dependencias-secretos-e-higiene.md) | Leer solo texto, enmascarado por construcción, higiene | `deps`, `secrets`, `core::hygiene` |
| [0011](adr/0011-informe-html-desde-el-json.md) | HTML sin JavaScript, escape único, *treemap* propio | `report::html` |
| [0012](adr/0012-estrategia-de-agentes.md) | Desarrollo con agentes: SDD, TDD, skills, oráculos, mutación y revisión | todos (proceso) |
| [0013](adr/0013-recortes-y-desviaciones-al-cierre.md) | Recortes al cierre: REQ-11.4, puertos, registros, `assert_cmd` y umbral de cobertura | `core`, `report`, `cli` y CI |
| [0014](adr/0014-readme-en-ingles.md) | README en inglés tras la entrega, con copia en español | `README.md`, `README.es.md` y la prueba de instalación |

### Dónde empezar

Si solo tienes una hora: README → sección 3 de esta guía → ADR-0002 → el crate `core` (sección 6). La [sección 19](#19-ruta-de-lectura-y-ejercicios) propone una ruta completa.

---

## 2. El Rust que necesitas para leer este código

No es un curso de Rust (para eso, [*The Rust Programming Language*](https://doc.rust-lang.org/book/) es gratuito); es lo mínimo para no atascarse. Cada concepto lleva un ejemplo **real** de este repositorio.

### 2.1 Cargo, crates y workspaces

- **Crate** = paquete de código (como un paquete de npm o un artefacto de Maven). Puede ser una **biblioteca** (`src/lib.rs`) o un **binario** (`src/main.rs`).
- **`Cargo.toml`** = su manifiesto (nombre, versión, dependencias). **`Cargo.lock`** = versiones exactas resueltas (como `package-lock.json`); se versiona.
- **Workspace** = varios crates en un repositorio que comparten `Cargo.lock` y carpeta de compilación `target/`. El [`Cargo.toml`](../Cargo.toml) de la raíz lista los ocho miembros y fija lo común (`[workspace.package]`: versión, edición, licencia; `[workspace.lints]`).
- **Edición 2024** = la «versión del lenguaje» que usa el código. **`rust-toolchain.toml`** fija la versión exacta del compilador (1.100.1) para que todos compilen igual.
- **Features** = interruptores de compilación opcionales. Ejemplo: `debtscope-history` tiene `gix` (un segundo adaptador, desactivado por defecto) y `testing` (ayudantes de prueba); `structure` tiene una feature por gramática (`rust`, `python`…), así que se puede compilar un binario sin Swift.

Comandos que usarás: `cargo build`, `cargo test`, `cargo run -p debtscope-cli -- analyze .`, `cargo clippy`, `cargo fmt`. `-p <crate>` limita a un crate.

### 2.2 Módulos y visibilidad

Cada archivo `.rs` es un **módulo**; `pub mod analyze;` en `lib.rs` lo declara (si no, el archivo ni se compila). Todo es **privado por defecto**; `pub` lo expone. `pub use` re-exporta: en `crates/core/src/lib.rs`, `pub use analyze::{TextAnalysis, analyze_text};` permite escribir `debtscope_core::analyze_text` en vez de `debtscope_core::analyze::analyze_text`. Por eso las importaciones del resto de crates son cortas.

Las líneas `//!` al principio de un archivo documentan **el módulo**; `///` documenta el elemento siguiente. En este proyecto casi todo archivo empieza con un `//!` que dice para qué sirve: es la mejor forma de orientarte (`head -5 archivo.rs`).

### 2.3 Propiedad y préstamos (lo más distinto de otros lenguajes)

Cada valor tiene **un dueño**; cuando el dueño sale de ámbito, el valor se libera (sin recolector de basura). Se puede **prestar** con referencias: `&T` (lectura, muchas a la vez) o `&mut T` (escritura, una sola). El compilador lo comprueba.

Lo que verás constantemente:

| Tipo | Significado | Equivalente aproximado |
|---|---|---|
| `String` | texto **con dueño** (crece, se modifica) | `StringBuilder` / `str` mutable |
| `&str` | texto **prestado** (una vista de solo lectura) | `String` inmutable que no copias |
| `Vec<T>` | lista con dueño | `ArrayList<T>` |
| `&[T]` | trozo prestado de una lista | una vista de solo lectura |
| `Option<T>` | `Some(x)` o `None` | un valor que puede ser `null`, pero el compilador te obliga a comprobarlo |
| `Result<T, E>` | `Ok(x)` o `Err(e)` | un valor o una excepción, **como valor de retorno** |
| `Cow<'_, str>` | «copia al escribir»: o prestado o con dueño | evita copiar si no hay que cambiar nada |

Ejemplo real de `Cow` (`crates/secrets/src/engine.rs`): `redact(text: &str) -> Cow<'_, str>` devuelve el mismo texto prestado si no hay nada que ocultar, y un `String` nuevo solo si hubo que sustituir algo.

### 2.4 Estructuras, enums y `match`

Una **`struct`** agrupa campos (como una clase de datos). Un **`enum`** en Rust puede llevar **datos en cada variante** (como las clases selladas de Java/Kotlin o las uniones etiquetadas de TypeScript). `match` los recorre y el compilador exige cubrir todas las variantes.

Ejemplo real (`crates/core/src/report.rs`): el resultado de procesar **cada archivo** es un enum.

```rust
pub enum FileOutcome {
    Analyzed {
        path: String,
        language: String,
        analysis: TextAnalysis,
        generated: bool,
        structure: Option<Structure>,
    },
    Skipped(SkippedFile),
    Unrecognized,
}
```

Un archivo se analiza, se omite (con motivo) o no se reconoce. Nunca hay un «estado raro»: es la idea de **estados como tipos** (regla de `AGENTS.md`). Otro: `Complexity::Structural(u64)` o `Complexity::Approximate(u64)`, para que una complejidad estimada nunca se confunda con una medida.

`impl Tipo { … }` añade métodos. `#[derive(Debug, Clone, PartialEq, Serialize)]` pide al compilador que **genere** implementaciones (imprimir para depurar, copiar, comparar, convertir a JSON con `serde`).

### 2.5 Errores: `Result`, `?` y `let … else`

No hay excepciones. Una función que puede fallar devuelve `Result`, y `?` significa «si es `Err`, sal devolviendo ese error; si no, dame el valor». Los crates de biblioteca definen sus errores con **`thiserror`** (un `enum` con mensajes); solo el binario usa **`anyhow`** (un error genérico con contexto), como dicta `AGENTS.md`.

`let … else` extrae un valor o sale. Real (`crates/scan/src/read.rs`):

```rust
let Ok(mut file) = File::open(root.join(relative)) else {
    return failure(SkipReason::Unreadable);
};
```

Esa es la política del proyecto (REQ-18): un archivo que no se puede leer **no detiene el análisis**; se registra con su motivo y se sigue.

### 2.6 Traits: interfaces con superpoderes

Un **`trait`** es un conjunto de métodos que un tipo promete implementar (como una interfaz de Java). Los **puertos** de la arquitectura hexagonal son traits. Real (`crates/core/src/report.rs`):

```rust
pub trait Reporter {
    fn render(&self, report: &Report) -> Result<String, ReportError>;
}
```

`core` define el puerto; `report` lo implementa tres veces (terminal, JSON y HTML se generan a partir del mismo informe o del JSON). Otro puerto: `HistorySource` (`crates/core/src/history.rs`), que implementan `GitCli` y `Gix` en el crate `history`, y `InMemoryHistory` para pruebas. La regla del proyecto: **un trait nuevo exige dos implementaciones reales o un doble de pruebas necesario**.

Se usa un trait como `&dyn HistorySource` (dinámico: decide en ejecución) o con genéricos (`impl Trait`, resuelto al compilar). Ejemplo: `build_report(outcomes: impl IntoIterator<Item = FileOutcome>, …)` acepta cualquier cosa que se pueda recorrer.

### 2.7 Tiempos de vida (`'a`)

Cuando una estructura **guarda un préstamo**, hay que decir cuánto vive. `HygieneInput<'a>` (en `core::hygiene`) contiene `paths: &'a [String]`: «esta estructura no puede vivir más que los datos que presta». Es solo una anotación; en la práctica, si compila, está bien. `'static` es «vive todo el programa»: las **tablas de lenguajes** son `static` (datos constantes en el binario).

### 2.8 Closures e iteradores

Una **closure** es una función anónima (`|x| x + 1`). Los **iteradores** (`.iter().map(…).filter(…).collect()`) sustituyen a los bucles con índices y son perezosos. Real:

```rust
let structure =
    (spec.kind == LanguageKind::Code).then(|| analyze(relative, text, &Limits::default()));
```

`bool::then` ejecuta la closure **solo** si es cierto y devuelve `Option`: solo los archivos de código tienen complejidad. Y en `scan`: `list.files.par_iter().map(|relative| …).collect()` es un iterador **paralelo** (`rayon`): la misma sintaxis, repartida entre hilos.

### 2.9 Datos como código: `const`, `static`, `const fn`

Muchas decisiones del proyecto son **tablas de datos** en vez de lógica: lenguajes (`LANGUAGES`), reglas de secretos (`RULES`) y las tablas de complejidad por gramática. Ejemplo real (`crates/structure/src/tables/python.rs`):

```rust
pub static TABLE: Table = Table {
    functions: &[
        FnRule { kind: "function_definition", name: &[NameSource::Field("name")] },
        // …
    ],
    structural: &[ structural("if_statement"), structural("for_statement") /* … */ ],
    // …
};
```

Añadir Java, Kotlin y Swift no tocó el motor (ADR-0009): se escribió una tabla por lenguaje.

### 2.10 Compilación condicional

`#[cfg(test)]` marca código que solo existe al probar; `#[cfg(unix)]`/`cfg!(windows)` distinguen sistemas operativos (ej.: `NULL_DEVICE` en `history`); `#[cfg(feature = "gix")]` depende de una feature.

### 2.11 Lints y seguridad: el compilador como guardia

- `#![forbid(unsafe_code)]`: ningún `unsafe` en ningún crate (lo exige el `[workspace.lints]`).
- En `core`: `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`. `unwrap()` es «dame el valor o aborta el programa»: está **prohibido** en `core` para que ninguna entrada pueda provocar un pánico (REQ-18.2). En pruebas sí se permite (`cfg_attr(test, allow(…))`).
- **`clippy`** es el linter de Rust; la CI lo ejecuta con `-D warnings` (cualquier aviso es un error).

### 2.12 Dependencias externas que verás

| Crate externo | Para qué se usa aquí |
|---|---|
| `serde`, `serde_json` | convertir tipos a JSON y leer JSON |
| `thiserror` / `anyhow` | errores de biblioteca / errores del binario |
| `clap` | analizar los argumentos de la línea de comandos (con `#[derive(Parser)]`) |
| `ignore` | recorrer carpetas respetando `.gitignore` (lo usa también `ripgrep`) |
| `rayon` | iteradores paralelos |
| `tree-sitter` y `tree-sitter-<lenguaje>` | construir el árbol sintáctico de un archivo |
| `regex` | patrones de las reglas de secretos |
| `toml`, `saphyr` | leer `Cargo.toml`/`pyproject.toml` y `pnpm-lock.yaml` |
| `gix` | leer Git sin el programa `git` (opcional) |
| `unicode-normalization` | normalizar rutas Unicode (NFC) para compararlas |
| `proptest`, `insta`, `jsonschema`, `criterion`, `tempfile` | pruebas, instantáneas, validación de esquema, benchmarks, carpetas temporales |

`cargo deny` (configurado en [`deny.toml`](../deny.toml)) comprueba licencias, avisos de seguridad y orígenes de todas las dependencias.

---

## 3. El recorrido completo de `debtscope analyze .`

Esta es la película entera; el resto de la guía son los planos. Cada paso indica **dónde** ocurre.

```
┌─ cli (main.rs) ──────────────────────────────────────────────────────────────────────┐
│ 1. clap lee los argumentos: Cli → Command::Analyze(AnalyzeArgs)                      │
│ 2. scan(root, &ScanOptions)                                          ┌─ scan ────────┐│
│      list_files()  recorre respetando .gitignore (secuencial)  ───►  │ walk.rs       ││
│      por cada archivo, EN PARALELO (rayon):                          │ read.rs       ││
│        · detect_language(ruta)             → core::language          │ lib.rs        ││
│        · lee el archivo con límites (tamaño, binario, UTF-8)         └───────────────┘│
│        · analyze_text(texto, spec)          → core::analyze   (líneas y marcadores)  │
│        · structure::analyze(...)            → structure       (complejidad)          │
│        · classify(ruta) + parse(...)        → deps            (manifiestos)          │
│        · scan_text(ruta, texto)             → secrets         (hallazgos enmascarados)│
│    resultado: ScanOutput { outcomes, dependencies, secrets, hygiene }  (en orden)    │
│ 3. build_report(outcomes, ToolInfo)        → core::report     (totales y orden)      │
│ 4. report.dependencies / .secrets / .hygiene = …                                     │
│      hygiene: GitCli::tracked_files() + evaluate_hygiene()    → core::hygiene        │
│ 5. attach_history(): fetch_commits(&dyn HistorySource) → build_history()             │
│      → core::{fetch, window, churn, authors, coupling, hotspot, history_report}      │
│      adaptador: history::GitCli (o Gix con --git-backend gix)                        │
│ 6. un Reporter convierte el Report en texto: TerminalReporter o JsonReporter  → report│
│ 7. secrets::redact(texto) — la última barrera — y se escribe en stdout            │
└──────────────────────────────────────────────────────────────────────────────────────┘

debtscope report report.json -o report.html
   → lee el JSON (≤ 64 MiB) → report::html::render → redact → archivo
```

Tres ideas que atraviesan todo:

1. **`core` es puro** (sin disco, sin `git`, sin red, sin hilos): recibe datos y devuelve datos. Todo lo «sucio» vive en los crates de los bordes (`scan`, `history`, `cli`). Eso permite probar la lógica con datos en memoria.
2. **El resultado no depende del número de hilos.** Se recorre en orden, se procesa en paralelo y se **ordena** antes de agregar (REQ-05, ADR-0005).
3. **La entrada no es de fiar.** Nombres de archivo, autores y manifiestos vienen de un tercero: se leen con límites, nunca se ejecutan y todo texto se escapa o enmascara en la salida ([`threat-model.md`](threat-model.md)).

---

## 4. La raíz del repositorio

```
debtscope/
├── Cargo.toml          Workspace: 8 miembros, versión, edición, lints, perfil release
├── Cargo.lock          Versiones exactas de todas las dependencias (versionado)
├── rust-toolchain.toml Versión fija del compilador (1.100.1, con rustfmt y clippy)
├── deny.toml           Política de cargo-deny (licencias, avisos, orígenes)
├── justfile            Atajos: `just check`, `just test`, `just grammars`…
├── crates/             El código (sección 5 en adelante)
├── docs/               Documentación (spec, ADR, esquema, amenazas, bitácora, entrega)
├── openspec/changes/   Las fases: propuesta, spec, diseño, tareas y verificación
├── scripts/            Scripts de Python: empaquetado de releases, comprobación de informes…
├── examples/           Workflow de GitHub Actions de ejemplo para usuarios
├── .github/            CI, mutación, release, dogfooding y Dependabot
├── AGENTS.md           Reglas para agentes de IA y personas
├── CONTRIBUTING.md     Cómo contribuir
├── SECURITY.md         Cómo avisar de una vulnerabilidad
├── LICENSE             MIT
└── README.md
```

- **`justfile`**: [`just`](https://github.com/casey/just) es un lanzador de comandos. Es **solo para desarrollo**; el README y `AGENTS.md` dan los comandos `cargo` equivalentes.
- **`scripts/`**: `package-release.py` (empaqueta el binario de una release con su SHA-256; tiene pruebas en `test_package_release.py`), `check-verify-report.py` (comprueba que cada prueba citada en un informe de verificación existe) y `grammar-sizes.py` (mide el tamaño y la compilación por gramática).
- **`openspec/changes/`**: ver [sección 16](#16-el-proceso-especificación-adr-y-bitácora).

---

## 5. Los ocho crates y cómo dependen entre sí

```
capa 3   cli                          el binario: ensambla todo
           │
capa 2   scan                         recorre y lee; reúne structure, deps y secrets
           │
capa 1   structure   deps   secrets   history   report
           └──────────┴───────┴─────────┴─────────┘
capa 0   core                         el dominio puro; no depende de ningún crate propio
```

Cada capa solo depende de las inferiores, y **todos** los crates de la capa 1 dependen solo de `core`. `cli` depende de `core`, `scan`, `history`, `report` y `secrets`; `scan` de `core`, `structure`, `deps` y `secrets`; los demás solo de `core`.

Hechos exactos (de `cargo metadata`):

| Crate (paquete) | Depende de (internas) | Externas notables |
|---|---|---|
| `debtscope-core` | — | `serde`, `thiserror`, `unicode-normalization` |
| `debtscope-scan` | `core`, `deps`, `secrets`, `structure` | `ignore`, `rayon`, `thiserror` |
| `debtscope-structure` | `core` | `tree-sitter` y 7 gramáticas |
| `debtscope-deps` | `core` | `toml`, `saphyr`, `serde_json` |
| `debtscope-secrets` | `core` | `regex` |
| `debtscope-history` | `core` | `gix` (opcional) |
| `debtscope-report` | `core` | `serde_json` |
| `debtscope-cli` | `core`, `scan`, `history`, `report`, `secrets` | `clap`, `anyhow` |

La regla clave: **`core` no depende de ninguno** y solo de tres crates externos. Una prueba (`rnf_05_core_depends_only_on_allowed_crates`, en `crates/cli/tests/repo_rules.rs`) lo comprueba con `cargo metadata`; si alguien añade `rayon` a `core`, falla (se probó a propósito, ver la bitácora, ciclo 0). Entre los crates de la capa 1 no hay dependencias; solo `scan` (que los ensambla) y `cli` los conocen.

Por qué **ocho** y no uno: cada crate compila y se prueba por separado, tiene sus dependencias a la vista y **no puede** usar lo que no declara (por ejemplo, `deps` y `secrets` ni siquiera pueden abrir archivos: reciben texto). Es la defensa estructural frente a entrada no confiable ([ADR-0010](adr/0010-dependencias-secretos-e-higiene.md)).

Nombres: el directorio es `crates/core`, el paquete es `debtscope-core`, y en el código se escribe `debtscope_core` (los guiones pasan a guiones bajos).

---

## 6. `core`: el dominio puro

`crates/core/src/` — 20 módulos y un `lib.rs` que los declara y re-exporta. Sin entrada/salida. Las pruebas están **dentro** de cada archivo (`#[cfg(test)] mod tests`), más un benchmark en `crates/core/benches/history.rs`.

Se lee mejor por grupos. Para cada módulo: el `//!` de su cabecera dice lo esencial.

### 6.1 Conteo de líneas (fase 1) — [ADR-0003](adr/0003-conteo-de-lineas-y-oraculo.md)

| Módulo | Qué hay |
|---|---|
| `language.rs` | `LANGUAGES`: la **tabla de datos** de los lenguajes (extensiones, comentarios de línea y de bloque, ¿anidan?, delimitadores de cadena) y `detect_language(ruta)`. `LanguageKind` distingue `Code` (tiene complejidad) de datos/marcado |
| `analyze.rs` | `analyze_text(texto, &LanguageSpec) -> TextAnalysis`: una máquina de estados que recorre las líneas y decide si cada una es código, comentario o blanco (comentarios de bloque anidados, comentarios dentro de cadenas, líneas mixtas, CRLF, BOM…). Es el archivo más cuidado del proyecto; está validado contra `tokei` |
| `counts.rs` | `LineCounts { code, comments, blank }` |
| `marker.rs` | Busca `TODO`, `FIXME`, `HACK` **solo dentro de comentarios** |

El motor (`analyze.rs`) **no conoce ningún lenguaje por nombre**: lee su `LanguageSpec`. Añadir un lenguaje es añadir una fila (receta en `AGENTS.md`).

### 6.2 El informe base (fase 1) — [ADR-0004](adr/0004-informe-json-como-contrato.md)

| Módulo | Qué hay |
|---|---|
| `report.rs` | `Report` (el informe), `FileOutcome` (resultado por archivo), `build_report` (agrega y ordena), `Reporter` (el puerto de presentación), `SCHEMA_VERSION` |
| `complexity.rs` | Tipos de la complejidad por archivo: `Structure`, `FunctionComplexity`, `ApproxReason`… y su agregación |

`build_report` es una función **pura y determinista**: dada una lista de `FileOutcome`, devuelve el mismo `Report` siempre, ordenado por ruta. Aquí se calculan los totales por lenguaje y por carpeta y la lista de las funciones más complejas.

### 6.3 Historia, hotspots, autores y acoplamiento (fase 2) — ADR [0006](adr/0006-definicion-de-hotspot.md), [0007](adr/0007-acceso-a-git.md), [0008](adr/0008-lectura-acotada-y-plazo-de-la-historia.md)

| Módulo | Qué hay |
|---|---|
| `history.rs` | **El puerto `HistorySource`** (con su contrato numerado en la cabecera), los tipos `Commit`, `FileChange`, `Author`, `HistoryError`, el puerto `TrackedFiles` y `InMemoryHistory` (doble para pruebas). `path_key` normaliza rutas Unicode (NFC) para que la historia de `ü.rs` encuentre el archivo `ü.rs` aunque el sistema de archivos lo devuelva descompuesto |
| `time.rs` | Fechas UTC con aritmética propia (sin `chrono`): analiza `AAAA-MM-DD` y convierte a segundos Unix |
| `window.rs` | `select_window`: la **ventana `auto`** termina en el **último commit** (no en hoy), cubre 12 meses, se amplía hasta 100 commits y se limita a 5000 |
| `fetch.rs` | `fetch_commits`: pide al adaptador **solo** lo necesario (lectura acotada, ADR-0008) |
| `churn.rs` | Cuánto cambia cada archivo en la ventana, con **decaimiento temporal** (vida media de 90 días): un cambio antiguo pesa menos |
| `authors.rs` | Autores por archivo, proporción del principal, *bus factor*; excluye bots |
| `coupling.rs` | Archivos que cambian juntos: pares con commits compartidos y «grado»; destaca los que cruzan carpetas |
| `hotspot.rs` | Convierte churn y complejidad a **percentiles**; el *score* es su producto; el **cuadrante** (`Hotspot`, `ActiveSimple`, `ComplexStable`, `Stable`) explica el motivo. Umbral por defecto 0,90 |
| `exclude.rs` | Qué archivos no cuentan para hotspots/autores/acoplamiento (generados, vendorizados, lockfiles, pruebas, plantillas) |
| `history_report.rs` | `build_history`: **ensambla** todo lo anterior en el bloque `History` del informe (o `History::Unavailable` con su motivo, si no hay historia) |

Cómo encaja: `cli` llama a `fetch_commits(&dyn HistorySource, …)` → los `Commit` pasan por `churn`, `authors`, `coupling` → `hotspot` los cruza con la complejidad de `scan` → `history_report::build_history` lo empaqueta. Ninguno de estos módulos toca Git: reciben `Commit`s.

### 6.4 Dependencias, secretos e higiene (fase 4) — [ADR-0010](adr/0010-dependencias-secretos-e-higiene.md)

| Módulo | Qué hay |
|---|---|
| `deps.rs` | El **modelo**: `Ecosystem`, `Manifest`, `Dependency`, `Pin` (`Exact`/`Range`/`Any`), `Lockfile`, `DependencyReport`, `find_duplicates`, `compare_versions`. Los lectores de cada ecosistema están en el crate `deps` |
| `secrets.rs` | El modelo: `SecretFinding`, `Confidence`, y **`Masked`**: un valor enmascarado **que no se puede construir a partir de un secreto completo**: sus únicos constructores (`with_prefix`, `length_only`) reciben solo el prefijo fijo de la regla y la longitud. Así ningún informe puede contener un secreto entero por un descuido |
| `hygiene.rs` | Nueve comprobaciones de un punto cada una (README, licencia, guía de contribución, política de seguridad, pruebas, CI, `.gitignore`, lockfiles, archivos versionados que no deberían). Es una función pura: `evaluate(&HygieneInput) -> Vec<HygieneCheck>`; la entrada trae ya las rutas y la lista de archivos versionados, sin tocar el disco |

### 6.5 Cómo leer `core`

1. `lib.rs` (para ver qué se exporta), 2. `report.rs`, 3. `language.rs` + `analyze.rs`, 4. `history.rs` (el puerto), 5. `hotspot.rs`. Los tipos son datos con `derive`; la lógica son funciones pequeñas.

---

## 7. `scan`: recorrer y leer archivos

`crates/scan/src/` — tres archivos. Es el **borde de entrada/salida**: toca el disco y los hilos; el análisis de cada archivo lo hacen funciones puras de otros crates.

| Archivo | Qué hace |
|---|---|
| `walk.rs` | `list_files(root, include_hidden) -> FileList`: recorre con el crate `ignore` (respeta `.gitignore`, `.ignore` y el ignore global de Git), **sin seguir enlaces simbólicos** (`follow_links(false)`, así no hay ciclos ni se sale de la raíz) y devuelve las rutas **ordenadas**. `FileList` separa `files` (los que se cuentan), `extra` (ocultos sin `--hidden`: solo para buscar secretos) y `unreadable` |
| `read.rs` | Lee **un** archivo, **una sola vez**, con límites: tamaño máximo (1 MiB por defecto), binarios (un byte 0 en los primeros 8192), UTF-8. Con esos bytes alimenta a la vez: el conteo (`analyze_text`), la complejidad (`structure::analyze`), el lector de manifiestos (`deps`) y el buscador de secretos (`secrets`). Devuelve `FileScan { outcome, manifest, secrets }` |
| `lib.rs` | `scan(root, &ScanOptions) -> Result<ScanOutput, ScanError>`: crea un *pool* de hilos (`rayon`), procesa los archivos en paralelo, reúne los resultados **en el orden de las rutas** y ensambla dependencias, secretos y los datos de higiene |

Puntos que merece la pena entender:

- **Determinismo**: `par_iter().map().collect()` conserva el orden de la entrada, así que el resultado es idéntico con 1 u 8 hilos (REQ-05). Una prueba lo comprueba.
- **Lectura acotada**: se leen como máximo `límite + 1` bytes (`take(...)`): ese byte extra distingue «justo en el límite» de «demasiado grande» sin cargar nunca más de lo permitido. Un manifiesto puede leerse hasta 16 MiB aunque supere el límite de conteo.
- **Un archivo ilegible no es un error fatal**: sale en el informe como `Skipped` con motivo (`TooLarge`, `Binary`, `NotUtf8`, `Unreadable`). Solo es fatal que la raíz no exista o no sea un directorio (`ScanError`).
- `.debtscope-ignore` (en la raíz del repositorio analizado) permite excluir rutas **solo de la búsqueda de secretos**.

Pruebas: `tests/oracle.rs` + `tests/oracle/` (corpus y la salida de referencia de `tokei`, con `KNOWN_DIFFERENCES.md`), `tests/dependencies.rs`, `tests/secrets.rs`, `tests/hygiene.rs`, `tests/structure.rs`; benchmark en `benches/scan.rs`. Teoría: [ADR-0003](adr/0003-conteo-de-lineas-y-oraculo.md) y [ADR-0005](adr/0005-recorrido-secuencial-y-analisis-paralelo.md).

---

## 8. `structure`: complejidad cognitiva con `tree-sitter`

`crates/structure/src/` — calcula la **complejidad cognitiva** (la métrica de SonarSource: suma por cada estructura de control, **más** por anidamiento) de cada función. Detalle y decisiones: [ADR-0009](adr/0009-complejidad-cognitiva-con-tree-sitter-y-tablas.md).

**`tree-sitter`** es un analizador sintáctico que, dado el texto de un archivo y una gramática, construye el **árbol sintáctico** (nodos como `if_statement`, `function_definition`…). Aguanta código con errores (devuelve un árbol parcial).

La idea del crate: **el motor no conoce ningún lenguaje**; cada lenguaje es una **tabla de datos** que dice qué nodos son funciones, cuáles suman y suben el nivel de anidamiento, cuáles son `else if`, etc.

| Archivo | Qué hace |
|---|---|
| `grammar.rs` | `enum Grammar` (Rust, Python, TypeScript, TSX, JavaScript, Java, Kotlin, Swift) y su detección por extensión. Cada gramática está tras una *feature* |
| `table.rs` | El **formato** de las tablas: `Table`, `FnRule`, `StructRule`, `JumpRule`… (solo nombres de nodos y campos, «nunca código») |
| `tables/<lenguaje>.rs` | Una tabla `static TABLE` por lenguaje (40 a 90 líneas) |
| `compile.rs` | **Valida la tabla contra la gramática real** y la convierte en un vector indexado por identificador de nodo. Si una actualización de la gramática renombra un nodo, la compilación de la tabla **falla** en vez de puntuar mal en silencio |
| `engine.rs` | `analyze(ruta, texto, &Limits) -> Structure`: el recorrido **iterativo** del árbol (sin recursión, para que un archivo con miles de niveles de anidamiento no desborde la pila) con un plazo de 5 s por archivo |
| `lib.rs` | Re-exporta `analyze`, `Limits`, `Grammar`; constantes (`DEFAULT_FILE_TIMEOUT`, `MAX_NAME_CHARS`) |

Resultado por archivo (`core::complexity::Structure`): `Parsed(FileStructure)` (el árbol se construyó: valor total, peor función…) o `Unavailable(ApproxReason)` (no hay gramática, o se agotó el plazo: se **estima con las líneas de código** y se dice por qué). Al publicarlo, la complejidad es **estructural** (medida) o **aproximada** (estimada) y nunca se mezclan: `FileComplexity::Structural`/`Approximate` y `hotspot::Complexity::Structural`/`Approximate` (REQ-11). Un archivo con errores de sintaxis sale como *parcial* y su valor es un mínimo.

Pruebas (`tests/`): `corpus.rs` + `corpus/rust/*.rs` (ejemplos con valores esperados, incluidos los publicados por SonarSource), `oracle.rs` (recorrido recursivo independiente contra programas aleatorios), `properties.rs` (`proptest`), `completeness.rs` (toda fila de tabla tiene su ejemplo: se prueba **quitando una fila cada vez**), `hostile.rs`/`robustness.rs`/`encodings.rs` (entradas patológicas), `metrics.rs`, `extensions.rs`, `design_rules.rs`.

---

## 9. `deps`: manifiestos y lockfiles

`crates/deps/src/` — lee **solo texto** (nunca ejecuta `cargo`, `npm` ni `build.rs`; ADR-0010). Recibe `&str` y devuelve datos: ni siquiera puede abrir archivos.

| Archivo | Qué hace |
|---|---|
| `lib.rs` | `classify(ruta) -> Option<FileKind>` (qué es este archivo) y `parse(kind, texto) -> Result<Parsed, ParseError>` (despacha al lector). `MAX_MANIFEST_BYTES` = 16 MiB |
| `cargo.rs` | `Cargo.toml` y `Cargo.lock` (con el crate `toml`) |
| `node.rs` | `package.json` y `package-lock.json` v1 a v3 (con `serde_json`) |
| `pnpm.rs` | `pnpm-lock.yaml` 6.x y 9.0 (con `saphyr`, elegido por su defensa contra la expansión de alias YAML) |
| `python.rs` | `requirements.txt` y `pyproject.toml` (PEP 621, PEP 735, Poetry) |
| `gradle.rs`, `swift.rs` | Por **patrón** (sin analizador real), marcados `partial`; Swift lee también `Package.resolved` |
| `pin.rs` | Qué admite un requisito (`Pin::Exact`, `Range`, `Any`), ecosistema a ecosistema |
| `assemble.rs` | Une manifiestos y lockfiles: asigna a cada dependencia su versión **resuelta**, detecta paquetes **duplicados** y cuenta las «sin fijar y sin lockfile» (lo grave) |
| `locks.rs` | Qué manifiestos *deberían* tener lockfile y cuáles no (para la higiene) |
| `location.rs` | Convierte un desplazamiento en bytes a línea y columna |

Los errores de lectura **nunca citan texto del archivo**: llevan ruta, categoría (`malformed`, `unsupported_version`, `too_large`, `unreadable`) y, a lo sumo, línea y columna. Pruebas: `tests/corpus.rs` + `tests/corpus/<caso>/`, `tests/oracle.rs` + `tests/oracle/` (compara con `cargo metadata` y `npm ls`) y `tests/hostile.rs`.

---

## 10. `secrets`: detección y ocultación de secretos

`crates/secrets/src/` — pequeño (cuatro archivos) y muy probado. Principio: **el valor completo de un secreto no sale nunca**.

| Archivo | Qué hace |
|---|---|
| `rules.rs` | `RULES`: **las reglas de alta confianza como datos** (AWS, GitHub, Slack, Stripe, Google, npm, PyPI: prefijo conocido + clase de caracteres + longitud) y la regla de clave privada |
| `engine.rs` | `scan_text(ruta, texto) -> ScanResult` (hallazgos ya **enmascarados**, con confianza alta/media/baja) y `redact(texto) -> Cow<str>` (sustituye cualquier clave de formato fijo que aparezca en **cualquier** texto de salida) |
| `entropy.rs` | La regla de entropía: `nombre_que_suena_a_secreto = "literal de alta entropía"`, con filtros contra identificadores y palabras corrientes |
| `placeholder.rs` | Valores de relleno (`changeme`, `example`, `xxxx`, `<…>`) que no cuentan como secreto |

Cómo se garantiza (defensa en profundidad, todo en pruebas):
1. **Por construcción:** `core::secrets::Masked` no se puede crear desde un valor completo (tres pruebas `compile_fail` lo demuestran: el código que lo intenta **no compila**).
2. **Última barrera:** `cli` pasa toda salida (stdout, stderr) por `redact`.
3. **Prueba del repositorio:** `crates/secrets/tests/repository.rs` busca en **todos los archivos de este repositorio** literales con forma de secreto; si alguien pega una clave en una prueba, falla (así se detectó una vez una clave mía de ejemplo).

La supresión (`debtscope:ignore` en la línea o la anterior, o `.debtscope-ignore`) se prueba en `tests/suppression.rs`.

---

## 11. `history`: leer la historia de Git

`crates/history/src/` — los **adaptadores** del puerto `HistorySource` de `core`. Decisión y comparación: [ADR-0007](adr/0007-acceso-a-git.md) y [ADR-0008](adr/0008-lectura-acotada-y-plazo-de-la-historia.md).

| Archivo | Qué hace |
|---|---|
| `lib.rs` | **`GitCli`**: ejecuta el programa `git` como subproceso (`git log --numstat -z …`) con **plazo** (por defecto 120 s), límites de lectura y entorno endurecido; también implementa `TrackedFiles` (`git ls-files -z`) para la higiene |
| `parse.rs` | `parse_log`: analiza la salida de `git log --numstat -z` (campos separados por NUL, renombrados, binarios) y la convierte en `Commit`s; lo usa `GitCli` |
| `gix_backend.rs` | **`Gix`** (feature `gix`): lo mismo leído con la biblioteca `gix` en lugar del programa `git` |
| `testing.rs` | (feature `testing`) crea repositorios Git **sintéticos** con fechas, autores y configuración fijos, para pruebas de este y otros crates |

El contrato del puerto (en `core/src/history.rs`) dice, entre otras cosas, que **nunca se lee el mensaje del commit** (puede contener texto dirigido a un agente de IA, que es dato, nunca instrucción) y que `changes` va vacío en los commits masivos (>50 archivos), para que la memoria no dependa de ellos.

`tests/differential.rs` exige que `GitCli` y `Gix` den **exactamente la misma historia** (renombrados, merges, binarios, enlaces, submódulos…); es un test «diferencial».

---

## 12. `report`: terminal, JSON y HTML

`crates/report/src/` — las tres salidas. Solo depende de `core` y de `serde_json`.

| Archivo | Qué hace |
|---|---|
| `terminal.rs` | `TerminalReporter`: tablas de texto plano. Todo texto del repositorio pasa por `printable()`: los caracteres de control y de inversión de texto se muestran como `\xNN` (un nombre de archivo malicioso no puede mover el cursor ni pintar la terminal) |
| `json.rs` | `JsonReporter`: casi nada de código (`serde_json::to_string_pretty(report)`), porque la **forma del JSON la definen los tipos de `core`** con `#[derive(Serialize)]` y atributos `#[serde(…)]` (nombres en `snake_case`, enums etiquetados, orden de campos = orden de declaración). Es el **contrato** versionado (`schema_version` 4; [ADR-0004](adr/0004-informe-json-como-contrato.md)); el esquema está en [`docs/report-schema.json`](report-schema.json) y una prueba comprueba que la salida lo cumple |
| `lib.rs` | Re-exporta los dos reporters y declara `pub mod html`. En `cfg(test)` contiene los **fixtures** (`sample()`, `full()`, `empty()`…): informes de ejemplo que reutilizan las pruebas |
| `snapshots/` | Instantáneas `insta` (la salida de referencia, revisada a mano) de la terminal y el JSON |

### El módulo `html/` (fase 5, [ADR-0011](adr/0011-informe-html-desde-el-json.md))

El HTML se genera **a partir del JSON**, no de los tipos internos: así el JSON es la única fuente de verdad y el HTML se prueba con las mismas instantáneas.

| Archivo | Qué hace |
|---|---|
| `mod.rs` | `render(json) -> Result<String, HtmlError>` y el documento (`<head>`, política de contenido `default-src 'none'`, navegación, secciones) |
| `view.rs` | `View::parse(json)`: lee el JSON a estructuras tipadas. Acepta solo `schema_version` 4. Un campo ausente o de otro tipo es un `HtmlError` con la **ruta del campo** (`hygiene.checks[2].status`), nunca el valor |
| `escape.rs` | **La única vía** por la que un texto del repositorio llega al HTML: `& < > " '` como entidades, control y bidi como `\xNN` / `\u{…}` |
| `sections.rs` | Las nueve secciones (`summary`, `composition`, `hotspots`, `authors`, `coupling`, `complexity`, `dependencies`, `secrets`, `hygiene`); tablas con `<caption>`, 20 filas y hasta 200 en un `<details>` |
| `treemap.rs` | El algoritmo *squarified* (Bruls, Huizing y van Wijk) como **función pura**: `squarify(valores, rectángulo) -> Vec<Rect>`. Sin HTML ni estado |
| `svg.rs` | Dibuja el *treemap* como SVG: área = líneas de código, agrupado por carpeta, ≤ 300 celdas más «other», un patrón y una letra por cuadrante (el color nunca es el único canal) |
| `style.rs` | El CSS y la paleta, con una función que **calcula el contraste WCAG** para que una prueba exija ≥ 4,5:1 |
| `tests.rs` | Pruebas del documento: estructura, seguridad (una cadena hostil en **cada** campo del esquema + un tokenizador que rechaza cualquier etiqueta o atributo no previsto), accesibilidad, rendimiento (20 000 archivos < 5 s) y las instantáneas de `html/snapshots/` |

Seguridad (SC-04): sin JavaScript, sin recursos externos, un único `escape`. Además `cli` pasa el HTML por `redact`.

---

## 13. `cli`: el binario `debtscope`

`crates/cli/src/main.rs` (un solo archivo, ~740 líneas, con sus pruebas unitarias al final). Es el **ensamblador**: no tiene lógica de análisis propia.

Estructura del archivo, de arriba abajo:

1. **Definiciones de `clap`**: `Cli` → `Command::{Analyze(AnalyzeArgs), Report(ReportArgs)}`. Los comentarios `///` de los campos **son el texto de `--help`** (por eso están en inglés: es texto de producto, decisión 15 de la spec). `Format::{Terminal, Json}`, `GitBackend::{Git, Gix}`.
2. **`main()`**: valida argumentos (error de uso → código 2), llama a `run`, y convierte un error en `error: …` por stderr con código 1; el mensaje pasa por `redact`.
3. **`run()`**: elige el adaptador de historia y llama a `analyze()`; o a `report()`.
4. **`analyze()`**: el recorrido de la [sección 3](#3-el-recorrido-completo-de-debtscope-analyze-): `scan` → `build_report` → higiene → `attach_history` → `Reporter` → `redact` → escribir. Un `BrokenPipe` (`debtscope … | head`) no es un error.
5. **`attach_history()`**: si la historia no se puede leer (no es un repositorio, falta `git`, se agotó el plazo…), el análisis **sigue** y el informe dice `History::Unavailable` con el motivo.
6. **`evaluate_repository_hygiene()`**: pide a `GitCli` los archivos versionados y llama a `core::evaluate_hygiene`. Si `git` falla estando en un repositorio, es un `fail`, no un «no aplicable» (se detectó en una revisión).
7. **`report()`**: lee el JSON con **tope de 64 MiB** (`take`), exige UTF-8, llama a `report::html::render`, pasa el HTML por `redact` y lo escribe en `-o` o en stdout. Los errores dicen **dónde** falló, nunca qué contenía el archivo.

Códigos de salida: `0` correcto (aunque haya archivos omitidos o no haya historia), `1` error fatal, `2` error de uso.

Las pruebas de extremo a extremo (`crates/cli/tests/`) **ejecutan el binario real** (`common/mod.rs` lo lanza como subproceso):

| Archivo | Qué cubre |
|---|---|
| `analyze.rs` | `analyze` de punta a punta, códigos de salida, JSON |
| `history.rs`, `history_oracle.rs` | historia con repositorios sintéticos; comparación con `git log --name-only` |
| `hygiene.rs`, `secrets.rs`, `privacy.rs` | higiene, secretos y que **ninguna salida** contenga contenido o secretos |
| `report.rs` | el subcomando `report` (errores sin contenido, `-o`, límite de 64 MiB…) |
| `schema.rs` | valida la salida real contra `docs/report-schema.json` |
| `repo_rules.rs` | **reglas del repositorio como pruebas**: dependencias permitidas de `core` (RNF-05), toolchain y lockfile fijados (RNF-07), **trazabilidad requisito → prueba**, y que los workflows y el README cumplan lo prometido |

---

## 14. Cómo se prueba todo

El proyecto se desarrolló con **TDD** (primero la prueba que falla) y con varias capas que no se solapan. Cuántas y cuáles: [Calidad y trazabilidad](calidad.md) y los `verify-report.md` de cada fase.

| Capa | Qué es | Dónde |
|---|---|---|
| **Unitarias** | `#[cfg(test)] mod tests` dentro del propio archivo (acceden a lo privado) | casi todo `src/` |
| **De integración** | Archivos en `crates/<c>/tests/`; usan solo la API pública | `scan`, `structure`, `deps`, `secrets`, `history`, `cli` |
| **Doc tests** | Ejemplos en `///`; `compile_fail` comprueba que algo **no compila** | `Masked` |
| **Propiedades** (`proptest`) | Generan miles de entradas aleatorias y comprueban una regla (p. ej. «el escape nunca deja un `<`») | `html/escape.rs`, `treemap.rs`, `structure` |
| **Instantáneas** (`insta`) | La salida entera se compara con un archivo `.snap` revisado a mano | `report/src/snapshots/`, `html/snapshots/` |
| **Oráculos externos** | Se compara con una fuente **independiente**: `tokei` (líneas), `git log` (historia), SonarSource (complejidad), `cargo metadata`/`npm ls` (dependencias), `rust-code-analysis` (informativo) | `scan/tests/oracle*`, `cli/tests/history_oracle.rs`, `structure/tests/oracle.rs`, `deps/tests/oracle*` |
| **Diferencial** | Dos implementaciones deben coincidir | `history/tests/differential.rs` (`git` vs `gix`) |
| **Esquema** | La salida real valida contra `report-schema.json` | `cli/tests/schema.rs` |
| **Mutación** (`cargo-mutants`) | Cambia el código a propósito (`+` por `-`, `<` por `<=`…); si **ninguna prueba falla**, esa prueba no vale. Los supervivientes obligan a escribir una prueba o justificar que son equivalentes | se ejecuta por fase; informes en `openspec/changes/*/verify-report.md` |
| **Reglas del repositorio** | La arquitectura y la trazabilidad como pruebas | `cli/tests/repo_rules.rs` |
| **Benchmarks** (`criterion`) | Medir, no verificar | `core/benches`, `scan/benches` |

**Convención de nombres:** una prueba de un requisito se llama `req_NN_descripcion_en_ingles` (o `rnf_NN_…`). `docs/implemented-requirements.txt` lista los requisitos ya implementados y **una prueba exige que cada uno tenga al menos una**. Cada `verify-report.md` cita pruebas por su nombre y `just verify-names <informe>` comprueba que existen.

**Cómo ejecutarlas:**

```sh
cargo test --workspace                       # todo (sin features opcionales)
cargo test --workspace --all-features        # con gix y testing (como la CI)
cargo test -p debtscope-core                 # un crate
cargo test -p debtscope-report --lib html    # un módulo (filtro por nombre)
just check                                   # formato + clippy + pruebas (todas las features)
just grammars                                # la matriz de gramáticas: cada una sola y ninguna
```

Las pruebas «en vivo» (contra repositorios grandes como `ripgrep` o `cargo`) están marcadas `#[ignore]` y se ejecutan a mano con `just oracle …`.

---

## 15. Herramientas, CI y releases

### Flujos de trabajo (`.github/workflows/`)

| Archivo | Cuándo se ejecuta | Qué hace |
|---|---|---|
| `ci.yml` | push a `main` y pull requests | `lint` (rustfmt + clippy `-D warnings` + pruebas del script de empaquetado), `test` (Ubuntu, macOS y Windows; en macOS y Windows, también clippy), matriz de gramáticas, `cargo deny` y cobertura |
| `mutation.yml` | pull requests que tocan `core` | Mutación informativa (no bloquea) |
| `grammar-sizes.yml` | manual | Tamaño y tiempo de compilación por gramática (`scripts/grammar-sizes.py`) |
| `release.yml` | al subir una etiqueta `vX.Y.Z` | Compila los binarios (macOS arm64, Linux x86_64, Windows x86_64), los empaqueta con `scripts/package-release.py` (que comprueba que la etiqueta coincide con la versión de `Cargo.toml`), reúne `SHA256SUMS` y crea la release |
| `dogfood.yml` | al terminar `Release` o a mano | Analiza **este mismo repositorio**, sube el informe y lo publica en GitHub Pages |
| `dependabot.yml` | semanal | Propone actualizaciones de dependencias |

Los permisos son los mínimos por trabajo (`contents: read`; `contents: write` solo al publicar la release).

### Comandos habituales

Tabla completa en [`AGENTS.md`](../AGENTS.md#comandos) y en la [guía de desarrollo](desarrollo.md#instalación-y-ejecución). Los imprescindibles: `just check`, `just test`, `just deny`, `just grammars`, `just run -- analyze .`.

### Empaquetado de una release

`scripts/package-release.py <tag> <target> <binario>` produce `debtscope-<tag>-<target>.tar.gz` (o `.zip` en Windows) con el binario, `README.md` y `LICENSE`, y un `.sha256` compatible con `shasum -c`. Es reproducible (mismos bytes con las mismas entradas) y se prueba en local (`just package-test`), porque el workflow de release no se puede probar sin publicar.

---

## 16. El proceso: especificación, ADR y bitácora

El proyecto sigue **Spec-Driven Development**: se escribe qué se quiere *antes* de escribir código, y cada fase deja pruebas de que se cumplió.

```
docs/spec.md  (requisitos REQ-NN con criterios; plan por fases, sección 11)
      │
      ▼
openspec/changes/fase-N/
   proposal.md      por qué y qué alcance
   spec.md          qué debe hacer (escenarios F<N>-SC-NN)
   design.md        cómo (decisiones D-NN, alternativas)
   tasks.md         tareas T-NN con criterio de aceptación y dependencias
   verify-report.md matriz requisito → pruebas, revisiones, hallazgos, avisos (W-NN)
```

Fases: 1 (conteo, JSON y terminal), 2 (historia: hotspots, autores, acoplamiento; más `fase-2-mejoras`), 3 (complejidad cognitiva), 4 (dependencias, secretos, higiene), 5 (HTML, distribución, entrega). La fase 0 (esqueleto, CI) no tiene carpeta propia: está en la [bitácora](bitacora.md), ciclo 0.

- **ADR** (`docs/adr/`): una decisión por documento, de plantilla fija (contexto, opciones, decisión, justificación, consecuencias). Son **inmutables**: se reemplazan, no se editan. Se numeran por orden de escritura.
- **Bitácora** (`docs/bitacora.md`): por ciclo, qué se pidió a los agentes, qué se verificó, qué salió mal y qué se aprendió. Es la mejor lectura para entender **por qué** el código tiene las reglas que tiene (pruebas «que se vieron fallar a propósito», mutación, revisiones independientes).
- **Revisiones independientes:** al cerrar cada hito, un revisor de solo lectura (distinto del autor) busca defectos reales; los hallazgos y su corrección están en cada `verify-report.md`.

---

## 17. Recetas: cómo se cambia algo

Antes de cualquier cambio: lee el ADR del área, escribe **primero** la prueba (`req_NN_…`) y comprueba que falla.

| Quiero… | Qué tocar | Dónde está la receta |
|---|---|---|
| Añadir un **lenguaje de conteo** | Una fila en `LANGUAGES` (`core/src/language.rs`), su muestra en `SAMPLES` (`core/src/analyze.rs`), un archivo en `scan/tests/oracle/corpus/` y regenerar la referencia (`just oracle-refresh`). **No se toca el motor** | [`AGENTS.md`](../AGENTS.md#añadir-un-lenguaje-de-conteo) |
| Añadir **complejidad** para un lenguaje | Una tabla en `structure/src/tables/`, una variante en `Grammar`, la *feature* en los `Cargo.toml` y un ejemplo en `structure/tests/corpus/`. El motor no cambia | [ADR-0009](adr/0009-complejidad-cognitiva-con-tree-sitter-y-tablas.md) |
| Añadir una **regla de secreto** | Una fila en `secrets/src/rules.rs` y casos positivos y negativos en `secrets/tests/rules.rs`. Usa datos **sintéticos**: la prueba del repositorio rechaza literales con forma de secreto, así que se construyen partidos o con `format!` | [ADR-0010](adr/0010-dependencias-secretos-e-higiene.md) |
| Añadir una **comprobación de higiene** | Una función en `core/src/hygiene.rs`, su `id` en la lista y su caso de prueba; si necesita datos nuevos, un campo en `HygieneInput` y rellenarlo desde `scan`/`cli` | [`openspec/changes/fase-4/design.md`](../openspec/changes/fase-4/design.md) |
| Añadir un **ecosistema de dependencias** | Un lector en `deps/src/`, una variante en `FileKind`/`Ecosystem`, su `Pin` en `pin.rs` y un corpus en `deps/tests/corpus/` | [ADR-0010](adr/0010-dependencias-secretos-e-higiene.md) |
| Añadir un **campo al informe** | 1) el tipo en `core` (con `#[derive(Serialize)]`: eso **ya lo añade al JSON**); 2) **`docs/report-schema.json`** (y `SCHEMA_VERSION` si rompe compatibilidad); 3) `report/src/terminal.rs`; 4) `html/view.rs` y `html/sections.rs`; 5) actualizar las instantáneas (`cargo insta review`); las pruebas de esquema (`cli/tests/schema.rs`, y las de `report/src/json.rs`) fallan si JSON y esquema no coinciden | [ADR-0004](adr/0004-informe-json-como-contrato.md) |
| Cambiar la **ventana, el umbral o la vida media** | Constantes en `core` (`window.rs`, `hotspot.rs`, `churn.rs`) y la opción de `cli`; registra el cambio en un ADR | [ADR-0006](adr/0006-definicion-de-hotspot.md) |
| Añadir una **sección al HTML** | Una función en `html/sections.rs`, su `id` en `SECTIONS`, su campo en `html/view.rs`; todo texto con `escape`; actualizar instantáneas | [ADR-0011](adr/0011-informe-html-desde-el-json.md) |

Después de cambiar: `just check`, y si tocaste una pieza con lógica, `cargo mutants -p <crate> -f <archivo>` (una ejecución a la vez, con `--timeout`).

---

## 18. Glosario

| Término | Significado |
|---|---|
| **Churn** | Cuánto cambia un archivo (líneas añadidas y borradas) en la ventana, ponderado por edad |
| **Hotspot** | Archivo con churn **y** complejidad altos; ahí cuesta más cada error |
| **Cuadrante** | `hotspot`, `active_simple`, `complex_stable` o `stable`, según estén altos o bajos churn y complejidad |
| **Percentil** | Posición relativa (0 a 1) de un valor entre todos los archivos; hace comparables churn y complejidad |
| **Complejidad cognitiva** | Métrica de SonarSource: cuánto cuesta *entender* una función (estructuras de control y anidamiento) |
| **Estructural / aproximada** | Complejidad medida con gramática / estimada con las líneas de código |
| **Bus factor** | Cuántas personas tendrían que irse para que nadie conozca un archivo |
| **Acoplamiento temporal** | Archivos que cambian juntos con frecuencia, aunque no se importen |
| **Ventana** | El tramo de historia que se analiza (`auto`: 12 meses terminando en el último commit, entre 100 y 5000 commits) |
| **Puerto / adaptador** | Un `trait` definido por el dominio (puerto) y su implementación contra algo externo (adaptador): `HistorySource` ↔ `GitCli`/`Gix` |
| **Oráculo** | Una fuente independiente con la que se compara un resultado (`tokei`, `git log`, SonarSource…) |
| **Mutante / mutación** | Una variante del código con un cambio deliberado; «sobrevive» si ninguna prueba falla |
| **Instantánea (*snapshot*)** | La salida de referencia guardada en un archivo y revisada a mano (`insta`) |
| **Propiedad (*property test*)** | Una regla que debe cumplirse para miles de entradas aleatorias (`proptest`) |
| **Lockfile** | Archivo que fija las versiones exactas resueltas (`Cargo.lock`, `package-lock.json`…) |
| **Pin** | Qué admite el requisito de una dependencia: `exact`, `range` o `any` |
| **Enmascarado** | Mostrar solo el prefijo fijo y la longitud de un secreto (`ghp_…[40]`) |
| **Dogfooding** | Usar la herramienta sobre su propio repositorio |
| **SDD** | *Spec-Driven Development*: especificar antes de implementar |
| **ADR** | *Architecture Decision Record*: una decisión de arquitectura y su justificación |
| **NFC / NFD** | Formas de normalización Unicode: el mismo nombre (`ü`) puede estar compuesto o descompuesto |
| **SC-04** | Escenario de la spec: un nombre de archivo malicioso no debe poder inyectar nada en ninguna salida |

---

## 19. Ruta de lectura y ejercicios

### Ruta de lectura (un día)

| Orden | Qué | Tiempo | Para qué |
|---|---|---|---|
| 1 | [README](../README.es.md) y ejecutar `cargo run -p debtscope-cli -- analyze .` | 30 min | Ver qué hace |
| 2 | Secciones 2 y 3 de esta guía | 45 min | Rust mínimo y el recorrido completo |
| 3 | [ADR-0002](adr/0002-arquitectura-modular-y-puertos.md) y `crates/core/src/lib.rs` | 30 min | La arquitectura |
| 4 | `core/src/report.rs`, `language.rs`, `analyze.rs` | 1 h | El tipo central y el contador |
| 5 | `scan/src/lib.rs` y `read.rs` | 45 min | Dónde se juntan las piezas |
| 6 | `core/src/history.rs` y `hotspot.rs`; ADR-0006 | 1 h | Historia y hotspots |
| 7 | `structure/src/table.rs`, `tables/python.rs`, `engine.rs`; ADR-0009 | 1 h | Complejidad |
| 8 | `secrets/src/rules.rs`, `engine.rs`; ADR-0010; `threat-model.md` | 1 h | Seguridad |
| 9 | `report/src/json.rs`, `html/mod.rs`, `html/escape.rs`, `html/svg.rs` | 1 h | Salidas |
| 10 | `cli/src/main.rs` y `cli/tests/repo_rules.rs` | 45 min | Ensamblado y reglas |
| 11 | [`docs/bitacora.md`](bitacora.md) y un `verify-report.md` | 45 min | El proceso y sus lecciones |

### Ejercicios

Cada uno se comprueba con un comando. Haz los cambios en una rama y descártalos al terminar.

1. **Mirar sin tocar.** Ejecuta `cargo run -p debtscope-cli -- analyze . --format json | python3 -m json.tool | head -80` y localiza en [`report-schema.json`](report-schema.json) cada campo que ves.
2. **Ver fallar una regla.** En `crates/core/Cargo.toml` añade `rayon = "1"` como dependencia y ejecuta `cargo test -p debtscope-cli --test repo_rules`. Debe fallar `rnf_05_…`. Revierte.
3. **Romper el determinismo (a propósito).** En `scan/src/lib.rs`, desordena los resultados (por ejemplo, ordénalos al revés) y ejecuta `cargo test -p debtscope-scan`: ¿qué prueba falla y por qué?
4. **Una fila de datos.** Sigue la receta de `AGENTS.md` con un lenguaje sencillo que no esté (por ejemplo, `.ini`): comprueba que el motor no cambia y que las pruebas de completitud te obligan a añadir la muestra y el corpus.
5. **Mutación a mano.** En `core/src/hotspot.rs` cambia `0.9` por `0.8` en el umbral por defecto y ejecuta `cargo test -p debtscope-core`. ¿Qué prueba se queja? Esa es la prueba que protege la decisión del ADR-0006.
6. **Seguir un dato de punta a punta.** Elige una ruta de archivo con un carácter raro y busca todas las funciones por las que pasa hasta salir en el HTML (`scan::walk` → `FileOutcome` → `build_report` → `JsonReporter` → `html::view` → `html::escape`).
7. **Leer una prueba hostil.** Abre `crates/report/src/html/tests.rs` y entiende `first_disallowed` (el tokenizador) y `hostile_everywhere`. Haz que `escape` deje pasar un `<` y comprueba qué pruebas fallan.

Si algo de esta guía no coincide con el código, **gana el código**: avisa o corrige la guía, y apunta la discrepancia en la bitácora.
