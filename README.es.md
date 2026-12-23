# debtscope

[![CI](https://github.com/MFMCode/debtscope/actions/workflows/ci.yml/badge.svg)](https://github.com/MFMCode/debtscope/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/MFMCode/debtscope)](https://github.com/MFMCode/debtscope/releases)
[![Licencia MIT](https://img.shields.io/github/license/MFMCode/debtscope)](LICENSE)

[English](README.md) · **Español**

**Descubre qué archivos de tu repositorio conviene arreglar primero.** debtscope es una herramienta de línea de comandos, escrita en Rust, que cruza la complejidad del código con su historia de Git para señalar dónde se concentra la deuda técnica. Funciona en local: tu código no sale de tu equipo.

**[Ver un informe de ejemplo](https://mfmcode.github.io/debtscope/)** · [Descargar](https://github.com/MFMCode/debtscope/releases) · [Documentación](#documentación)

[![Mapa de archivos del informe HTML, coloreado según cuánto cambia y lo complejo que es cada uno](docs/img/informe-hotspots.png)](https://mfmcode.github.io/debtscope/)

*El informe de este mismo repositorio. Cada rectángulo es un archivo y su tamaño, las líneas de código. En rojo, los que cambian mucho y además son complejos: por ahí conviene empezar.*

## Empezar

Con debtscope [instalado](#instalación), desde la carpeta de tu proyecto:

```sh
debtscope analyze .                                  # resumen en la terminal
debtscope analyze . --format json > report.json      # informe completo en JSON
debtscope report report.json -o report.html          # informe HTML para compartir
```

## Qué analiza

- **Hotspots:** archivos que cambian mucho y son complejos, ordenados por prioridad y con el motivo.
- **Complejidad cognitiva** de cada función en Rust, Python, TypeScript, JavaScript, Java, Kotlin y Swift.
- **Propiedad y acoplamiento:** quién conoce cada archivo (*bus factor*) y qué archivos cambian siempre juntos.
- **Dependencias** de Rust, Node y Python, y de forma parcial de Gradle y Swift: versiones sin fijar y paquetes duplicados.
- **Secretos expuestos**, siempre enmascarados en la salida.
- **Higiene del repositorio:** licencia, pruebas, CI, lockfiles y otras comprobaciones, hasta nueve.

No necesita red ni ejecuta código del repositorio que analiza. Como referencia, los 2303 archivos de `cargo` se analizan en 0,44 s con 8 hilos, sin contar la lectura de la historia. Todas las opciones y los límites conocidos están en la [referencia](docs/referencia.md).

## Cómo está construido

debtscope es mi Trabajo Fin de Máster y se desarrolló casi por completo con agentes de IA. El reto no era generar código, sino poder fiarse de él:

- **Primero la especificación.** Cada fase parte de una [especificación](docs/spec.md) escrita, y una prueba falla si un requisito implementado se queda sin pruebas.
- **Verificación independiente.** Los resultados se comparan con `tokei`, `git log`, `cargo metadata`, `npm ls` y los valores publicados por SonarSource.
- **Pruebas que se ponen a prueba.** Las pruebas de mutación introducen errores a propósito para ver si alguna prueba los detecta. En el núcleo, con un 97 % de cobertura, 30 pasaron desapercibidos; se añadieron pruebas hasta que no quedó ninguno.
- **Errores documentados.** La [bitácora](docs/bitacora.md) recoge qué se pidió a los agentes, qué salió mal y qué se aprendió. La estrategia completa está en el [ADR-0012](docs/adr/0012-estrategia-de-agentes.md).

## Calidad

- Más de 1000 pruebas y una cobertura del 98 % de las líneas.
- Pruebas de mutación sin supervivientes al cierre de cada fase.
- CI en Linux, macOS y Windows, con `clippy` sin avisos y control de licencias y vulnerabilidades en las dependencias.
- Arquitectura en 8 crates, con un núcleo sin entrada ni salida y con `unsafe` prohibido.
- 14 [decisiones de arquitectura](docs/adr) y un [modelo de amenazas](docs/threat-model.md).

El detalle está en [Calidad y trazabilidad](docs/calidad.md), con la [tabla que enlaza cada requisito con sus pruebas](docs/calidad.md#trazabilidad-requisito--prueba).

## Instalación

Con un binario de la [página de releases](https://github.com/MFMCode/debtscope/releases) (macOS arm64, Linux x86_64, Windows x86_64):

1. Descarga `debtscope-<versión>-<destino>.tar.gz` (`.zip` en Windows) y el archivo `SHA256SUMS` de la misma release.
2. Comprueba la suma: `shasum -a 256 -c SHA256SUMS --ignore-missing` (en Linux, `sha256sum -c SHA256SUMS --ignore-missing`; en Windows, `Get-FileHash` y compara con la línea del archivo).
3. Descomprime (`tar -xzf debtscope-<versión>-<destino>.tar.gz`, que crea una carpeta con el mismo nombre), entra en ella y ejecuta `./debtscope analyze .`; mueve el binario a una carpeta de tu `PATH` si quieres usarlo desde cualquier sitio.

Los binarios no están firmados ni notarizados. En macOS, si Gatekeeper bloquea la primera ejecución: `xattr -d com.apple.quarantine ./debtscope` (dentro de esa carpeta).

Desde el código, con [Rust](https://rustup.rs) 1.100 o superior (y, en macOS, las Xcode Command Line Tools): `cargo install --git https://github.com/MFMCode/debtscope --locked debtscope-cli`.

Para usarlo en GitHub Actions, copia el [workflow de ejemplo](examples/github-workflow.yml).

## Stack y estructura

Rust (edición 2024, toolchain fijado en [`rust-toolchain.toml`](rust-toolchain.toml)) con `clap`, `ignore`, `rayon`, `serde` y `tree-sitter` (una gramática por lenguaje), y `gix`, opcional, para leer la historia sin el programa `git` ([ADR-0001](docs/adr/0001-stack-y-entrega.md)). Es un monolito modular de 8 crates en el que cada capa solo depende de las inferiores ([ADR-0002](docs/adr/0002-arquitectura-modular-y-puertos.md)):

```text
crates/
  core/       Dominio puro: lenguajes, conteo, informe, hotspots, autores y acoplamiento
  scan/       Recorrido del repositorio y análisis en paralelo
  structure/  Complejidad cognitiva con tree-sitter
  deps/       Lectores de manifiestos y lockfiles
  secrets/    Reglas de secretos y ocultación de la salida
  history/    Historia de Git, con el programa git o con gix
  report/     Salidas en terminal, JSON y HTML
  cli/        Binario debtscope
```

La estructura completa del repositorio está en [Desarrollo](docs/desarrollo.md#estructura).

## Desarrollo

Con [`just`](https://github.com/casey/just) o con su equivalente en `cargo`:

| Tarea | Con `just` | Con `cargo` |
|---|---|---|
| Ejecutar | `just run -- analyze .` | `cargo run -p debtscope-cli -- analyze .` |
| Pruebas | `just test` | `cargo nextest run --workspace` (o `cargo test --workspace`) |
| Comprobar todo, como la CI | `just check` | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo nextest run --workspace --all-features` |

Los oráculos, la cobertura, el benchmark y la compilación con menos gramáticas están en [Desarrollo](docs/desarrollo.md).

## Comparación con otras herramientas

| Herramienta | Qué hace bien | Qué no hace (y debtscope sí) |
|---|---|---|
| [`tokei`](https://github.com/XAMPPRocky/tokei), [`scc`](https://github.com/boyter/scc), [`cloc`](https://github.com/AlDanial/cloc) | Contar líneas por lenguaje, muy deprisa y con muchos más lenguajes | Complejidad cognitiva por función, historia, secretos, dependencias ni higiene. `tokei` es el oráculo del conteo de líneas de debtscope |
| [`rust-code-analysis`](https://github.com/mozilla/rust-code-analysis) | Métricas por función (cognitiva, ciclomática, Halstead…) con `tree-sitter` | Cruzarlas con la historia para decir *dónde* duele, ni el resto de bloques. Se usa como comparación informativa (coinciden el 84–92 % de los archivos Rust) |
| [`gitleaks`](https://github.com/gitleaks/gitleaks) | Buscar secretos, también en **toda la historia** de Git, con cientos de reglas | debtscope solo mira el árbol de trabajo y con pocas reglas; a cambio enmascara siempre el valor (y lo vuelve a ocultar en la salida) y lo une al resto del informe |
| CodeScene, `code-maat` | Hotspots y acoplamiento temporal a partir de la historia | debtscope es local, de código abierto y calcula además complejidad por función, dependencias, secretos e higiene en un único binario |

La contribución de debtscope no es ningún bloque aislado, sino **juntar en una sola pasada, sin red y con salida determinista**, la composición, los hotspots, la complejidad, las dependencias, los secretos y la higiene.

## Limitaciones

- El conteo de líneas es heurístico: el código incrustado (un bloque de Markdown, un `<script>`) cuenta como parte del archivo que lo contiene.
- La complejidad cognitiva no cuenta la recursión ni las excepciones del apéndice A de SonarSource ni mira dentro de las macros de Rust; en un archivo con errores de sintaxis, el valor es un mínimo.
- Los secretos solo se buscan en el árbol de trabajo, no en la historia, y con pocas reglas.
- Gradle y Swift se leen de forma parcial, y algunos lockfiles (`yarn.lock`, `poetry.lock`, `uv.lock`…) no se leen.
- No consulta registros de paquetes (`--online` se recortó: [ADR-0010](docs/adr/0010-dependencias-secretos-e-higiene.md) y [ADR-0013](docs/adr/0013-recortes-y-desviaciones-al-cierre.md)), y los binarios no están firmados ni notarizados.
- El informe HTML no lleva JavaScript, así que no tiene filtros ni ordenación.

La lista completa, con las cifras medidas, está en la [referencia](docs/referencia.md#limitaciones).

## Entrega

| Entregable | Dónde |
|---|---|
| Slides | [PDF](docs/entrega/slides.pdf) ([fuente](docs/entrega/slides.md)) |
| Guion del vídeo | [`docs/entrega/guion-video.md`](docs/entrega/guion-video.md) |
| Vídeo | Adjuntado en el formulario de entrega del TFM (no se publica) |
| Demo | <https://mfmcode.github.io/debtscope/>, el informe HTML de este repositorio |
| Release con binarios | [`v0.1.2`](https://github.com/MFMCode/debtscope/releases/tag/v0.1.2) |

El estado de la entrega y la verificación de cada fase están en [Entrega del TFM](docs/entrega/README.md).

## Documentación

| Si quieres… | Lee |
|---|---|
| Ver todas las opciones y limitaciones | [Referencia](docs/referencia.md) |
| Compilar, probar o contribuir | [Desarrollo](docs/desarrollo.md) y [CONTRIBUTING](CONTRIBUTING.md) |
| Entender el código sin saber Rust | [Guía del código](docs/guia-del-codigo.md) |
| Saber por qué se hizo así | [Decisiones de arquitectura](docs/adr) y [especificación](docs/spec.md) |
| Procesar el informe JSON | [Esquema](docs/report-schema.json) |
| Ver la entrega del TFM | [Slides, guion y verificación por fases](docs/entrega/README.md) |
| Ver cómo se trabajó con agentes de IA | [Bitácora](docs/bitacora.md), [reglas para agentes](AGENTS.md) y [skills del proyecto](.agents/skills) |
| Consultar los cambios de cada versión | [CHANGELOG](CHANGELOG.md) |

## Licencia

[MIT](LICENSE)
