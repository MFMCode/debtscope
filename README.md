# debtscope

[![CI](https://github.com/MFMCode/debtscope/actions/workflows/ci.yml/badge.svg)](https://github.com/MFMCode/debtscope/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/MFMCode/debtscope)](https://github.com/MFMCode/debtscope/releases)
[![MIT license](https://img.shields.io/github/license/MFMCode/debtscope)](LICENSE)

**English** · [Español](README.es.md)

**Find out which files in your repository to fix first.** debtscope is a command-line tool, written in Rust, that combines code complexity with Git history to show where technical debt piles up. It runs locally: your code never leaves your machine.

**[See a sample report](https://mfmcode.github.io/debtscope/)** · [Download](https://github.com/MFMCode/debtscope/releases) · [Documentation](#documentation)

[![File map from the HTML report, colored by how often each file changes and how complex it is](docs/img/informe-hotspots.png)](https://mfmcode.github.io/debtscope/)

*The report for this very repository. Each rectangle is a file, sized by its lines of code. Red ones change often and are also complex: that is where to start.*

## Getting started

With debtscope [installed](#installation), from your project's folder:

```sh
debtscope analyze .                                  # summary in the terminal
debtscope analyze . --format json > report.json      # full report as JSON
debtscope report report.json -o report.html          # HTML report to share
```

## What it analyzes

- **Hotspots:** files that change often and are complex, ranked by priority, each with the reason.
- **Cognitive complexity** of every function in Rust, Python, TypeScript, JavaScript, Java, Kotlin and Swift.
- **Ownership and coupling:** who knows each file (*bus factor*) and which files always change together.
- **Dependencies** for Rust, Node and Python, and partially for Gradle and Swift: unpinned versions and duplicate packages.
- **Exposed secrets**, always masked in the output.
- **Repository hygiene:** license, tests, CI, lockfiles and other checks, nine in all.

It needs no network and never runs code from the repository it analyzes. For reference, the 2303 files of `cargo` are analyzed in 0.44 s with 8 threads, not counting reading the history. Every option and known limitation is in the [reference](docs/referencia.md) (in Spanish).

## How it was built

debtscope was my master's thesis (TFM) and was developed almost entirely with AI agents. The challenge was not generating code but being able to trust it:

- **Specification first.** Every phase starts from a written [specification](docs/spec.md), and a test fails if an implemented requirement is left without tests.
- **Independent verification.** Results are compared against `tokei`, `git log`, `cargo metadata`, `npm ls` and the values published by SonarSource.
- **Testing the tests.** Mutation testing deliberately introduces bugs to see whether any test catches them. In the core, at 97 % coverage, 30 went unnoticed; tests were added until none were left.
- **Mistakes on record.** The [project log](docs/bitacora.md) records what the agents were asked, what went wrong and what was learned. The full strategy is in [ADR-0012](docs/adr/0012-estrategia-de-agentes.md).

The project documentation (specification, ADRs, log) is in Spanish ([ADR-0014](docs/adr/0014-readme-en-ingles.md)).

## Quality

- More than 1000 tests and 98 % line coverage.
- Mutation testing with no survivors at the close of each phase.
- CI on Linux, macOS and Windows, with warning-free `clippy` and license and vulnerability checks on dependencies.
- An 8-crate architecture, with a core that does no input or output and forbids `unsafe`.
- 14 [architecture decisions](docs/adr) and a [threat model](docs/threat-model.md).

The details are in [Quality and traceability](docs/calidad.md), with the [table linking each requirement to its tests](docs/calidad.md#trazabilidad-requisito--prueba).

## Installation

With a binary from the [releases page](https://github.com/MFMCode/debtscope/releases) (macOS arm64, Linux x86_64, Windows x86_64):

1. Download `debtscope-<version>-<target>.tar.gz` (`.zip` on Windows) and the `SHA256SUMS` file from the same release.
2. Verify the checksum: `shasum -a 256 -c SHA256SUMS --ignore-missing` (on Linux, `sha256sum -c SHA256SUMS --ignore-missing`; on Windows, use `Get-FileHash` and compare with the line in the file).
3. Extract it (`tar -xzf debtscope-<version>-<target>.tar.gz`, which creates a folder with the same name), go into that folder and run `./debtscope analyze .`; move the binary to a folder on your `PATH` to use it from anywhere.

The binaries are neither signed nor notarized. On macOS, if Gatekeeper blocks the first run: `xattr -d com.apple.quarantine ./debtscope` (inside that folder).

From source, with [Rust](https://rustup.rs) 1.100 or later (and, on macOS, the Xcode Command Line Tools): `cargo install --git https://github.com/MFMCode/debtscope --locked debtscope-cli`.

To use it in GitHub Actions, copy the [example workflow](examples/github-workflow.yml).

## Stack and structure

Rust (2024 edition, toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml)) with `clap`, `ignore`, `rayon`, `serde` and `tree-sitter` (one grammar per language), plus optional `gix` to read the history without the `git` program ([ADR-0001](docs/adr/0001-stack-y-entrega.md)). It is a modular monolith of 8 crates in which each layer depends only on the layers below it ([ADR-0002](docs/adr/0002-arquitectura-modular-y-puertos.md)):

```text
crates/
  core/       Pure domain: languages, counting, report, hotspots, authors and coupling
  scan/       Repository walk and parallel analysis
  structure/  Cognitive complexity with tree-sitter
  deps/       Manifest and lockfile readers
  secrets/    Secret rules and output redaction
  history/    Git history, through the git program or gix
  report/     Terminal, JSON and HTML output
  cli/        The debtscope binary
```

The full repository layout is in [Development](docs/desarrollo.md#estructura).

## Development

With [`just`](https://github.com/casey/just) or its `cargo` equivalent:

| Task | With `just` | With `cargo` |
|---|---|---|
| Run | `just run -- analyze .` | `cargo run -p debtscope-cli -- analyze .` |
| Tests | `just test` | `cargo nextest run --workspace` (or `cargo test --workspace`) |
| Check everything, like CI | `just check` | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo nextest run --workspace --all-features` |

Oracles, coverage, benchmarks and building with fewer grammars are covered in [Development](docs/desarrollo.md).

## Comparison with other tools

| Tool | What it does well | What it does not do (and debtscope does) |
|---|---|---|
| [`tokei`](https://github.com/XAMPPRocky/tokei), [`scc`](https://github.com/boyter/scc), [`cloc`](https://github.com/AlDanial/cloc) | Count lines per language, very fast and for many more languages | Per-function cognitive complexity, history, secrets, dependencies or hygiene. `tokei` is the oracle for debtscope's line counts |
| [`rust-code-analysis`](https://github.com/mozilla/rust-code-analysis) | Per-function metrics (cognitive, cyclomatic, Halstead…) with `tree-sitter` | Combine them with history to say *where* it hurts, or any of the other blocks. Used as an informative comparison (84–92 % of Rust files match) |
| [`gitleaks`](https://github.com/gitleaks/gitleaks) | Find secrets, including across the **whole** Git history, with hundreds of rules | debtscope only looks at the working tree and has few rules; in exchange it always masks the value (and redacts it again in the output) and ties it to the rest of the report |
| CodeScene, `code-maat` | Hotspots and temporal coupling from the history | debtscope is local and open source, and also computes per-function complexity, dependencies, secrets and hygiene in a single binary |

debtscope's contribution is not any single block, but **bringing together in one pass, without network access and with deterministic output**, composition, hotspots, complexity, dependencies, secrets and hygiene.

## Limitations

- Line counting is heuristic: embedded code (a Markdown code block, a `<script>`) counts as part of the file that contains it.
- Cognitive complexity does not count recursion or the exceptions in SonarSource's appendix A, and does not look inside Rust macros; for a file with syntax errors the value is a lower bound.
- Secrets are only searched in the working tree, not in the history, and with few rules.
- Gradle and Swift are read partially, and some lockfiles (`yarn.lock`, `poetry.lock`, `uv.lock`…) are not read.
- It does not query package registries (`--online` was cut: [ADR-0010](docs/adr/0010-dependencias-secretos-e-higiene.md) and [ADR-0013](docs/adr/0013-recortes-y-desviaciones-al-cierre.md)), and the binaries are neither signed nor notarized.
- The HTML report has no JavaScript, so it has no filtering or sorting.

The full list, with measured figures, is in the [reference](docs/referencia.md#limitaciones).

## Thesis submission

| Deliverable | Where |
|---|---|
| Slides (Spanish) | [PDF](docs/entrega/slides.pdf) ([source](docs/entrega/slides.md)) |
| Video script (Spanish) | [`docs/entrega/guion-video.md`](docs/entrega/guion-video.md) |
| Video | Attached to the thesis submission form (not published) |
| Demo | <https://mfmcode.github.io/debtscope/>, the HTML report for this repository |
| Release with binaries | [`v0.1.2`](https://github.com/MFMCode/debtscope/releases/tag/v0.1.2) |

The submission status and the verification of each phase are in [Thesis submission](docs/entrega/README.md).

## Documentation

Most of the documents below are in Spanish.

| If you want to… | Read |
|---|---|
| See every option and limitation | [Reference](docs/referencia.md) |
| Build, test or contribute | [Development](docs/desarrollo.md) and [CONTRIBUTING](CONTRIBUTING.md) |
| Understand the code without knowing Rust | [Code guide](docs/guia-del-codigo.md) |
| Know why it was built this way | [Architecture decisions](docs/adr) and [specification](docs/spec.md) |
| Process the JSON report | [Schema](docs/report-schema.json) |
| See the thesis submission | [Slides, script and per-phase verification](docs/entrega/README.md) |
| See how the work with AI agents went | [Project log](docs/bitacora.md), [agent rules](AGENTS.md) and [project skills](.agents/skills) |
| Read the changes in each version | [CHANGELOG](CHANGELOG.md) |

## License

[MIT](LICENSE)
