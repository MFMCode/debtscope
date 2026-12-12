//! Presentación de informes: terminal, JSON y HTML (este último se genera desde el JSON).
//!
//! Cada presentación implementa el puerto [`debtscope_core::Reporter`]. Todas
//! producen un texto determinista que termina en un único salto de línea.

#![forbid(unsafe_code)]

pub mod html;
pub mod json;
pub mod terminal;

pub use json::JsonReporter;
pub use terminal::TerminalReporter;

#[cfg(test)]
pub(crate) mod fixtures {
    use debtscope_core::{
        ApproxReason, FileOutcome, FileStructure, FunctionComplexity, Marker, MarkerKind, Report,
        SkipReason, SkippedFile, Structure, TextAnalysis, ToolInfo, Unit, UnitKind, build_report,
    };

    pub(crate) fn tool() -> ToolInfo {
        ToolInfo {
            name: "debtscope".to_string(),
            version: "0.0.0-test".to_string(),
        }
    }

    pub(crate) fn analyzed(
        path: &str,
        language: &str,
        counts: (u64, u64, u64),
        markers: Vec<Marker>,
    ) -> FileOutcome {
        FileOutcome::Analyzed {
            path: path.to_string(),
            language: language.to_string(),
            analysis: TextAnalysis {
                counts: debtscope_core::LineCounts {
                    code: counts.0,
                    comments: counts.1,
                    blank: counts.2,
                },
                markers,
            },
            generated: false,
            structure: None,
        }
    }

    /// Archivo de código con su complejidad.
    pub(crate) fn coded(
        path: &str,
        language: &str,
        counts: (u64, u64, u64),
        markers: Vec<Marker>,
        structure: Structure,
    ) -> FileOutcome {
        match analyzed(path, language, counts, markers) {
            FileOutcome::Analyzed {
                path,
                language,
                analysis,
                generated,
                ..
            } => FileOutcome::Analyzed {
                path,
                language,
                analysis,
                generated,
                structure: Some(structure),
            },
            other => other,
        }
    }

    pub(crate) fn parsed(functions: &[(&str, u32, u64)], partial: bool) -> Structure {
        Structure::Parsed(FileStructure::from_units(
            functions.iter().map(|(name, line, value)| Unit {
                kind: UnitKind::Function,
                function: FunctionComplexity {
                    name: name.to_string(),
                    line: *line,
                    value: *value,
                    // Valores derivados y distintos de los demás campos, para que una
                    // confusión entre ellos se note en las pruebas.
                    lines: Some(u32::try_from(*value).unwrap() * 2 + 8),
                    max_nesting: *value / 2 + 1,
                },
            }),
            partial,
        ))
    }

    pub(crate) fn marker(line: u32, kind: MarkerKind, text: &str) -> Marker {
        Marker {
            line,
            kind,
            text: text.to_string(),
        }
    }

    pub(crate) fn skipped(path: &str, reason: SkipReason) -> FileOutcome {
        FileOutcome::Skipped(SkippedFile {
            path: path.to_string(),
            reason,
        })
    }

    /// Informe con varios lenguajes, carpetas, marcadores, omitidos y no reconocidos.
    pub(crate) fn sample() -> Report {
        build_report(
            vec![
                coded(
                    "src/main.rs",
                    "Rust",
                    (10, 2, 1),
                    vec![marker(3, MarkerKind::Todo, "TODO: handle errors")],
                    parsed(&[("parse", 12, 5), ("run", 30, 2)], false),
                ),
                coded(
                    "src/util/io.rs",
                    "Rust",
                    (5, 1, 0),
                    vec![marker(9, MarkerKind::Fixme, "FIXME \"quoted\" text")],
                    parsed(&[("read", 4, 3)], true),
                ),
                coded(
                    "web/app.js",
                    "JavaScript",
                    (7, 0, 2),
                    Vec::new(),
                    Structure::Unavailable(ApproxReason::Timeout),
                ),
                analyzed(
                    "README.md",
                    "Markdown",
                    (0, 3, 1),
                    vec![marker(2, MarkerKind::Todo, "más TODO aquí")],
                ),
                skipped("bin.rs", SkipReason::Binary),
                skipped("big.rs", SkipReason::TooLarge),
                FileOutcome::Unrecognized,
                FileOutcome::Unrecognized,
                FileOutcome::Unrecognized,
            ],
            tool(),
        )
    }

    /// El informe de `sample()` con historia: 12 commits de dos autores sobre sus archivos.
    /// Las edades son múltiplos de la vida media para que el churn sea exacto en cualquier sistema.
    pub(crate) fn sample_with_history() -> Report {
        use debtscope_core::{Author, Commit, FileChange, HistoryOptions, build_history};

        const END: i64 = 1_800_000_000;
        let ana = Author {
            name: "Ana".to_string(),
            email: "ana@example.com".to_string(),
        };
        let luis = Author {
            name: "Luis".to_string(),
            email: "luis@example.com".to_string(),
        };
        let commit = |id: usize, half_lives_ago: i64, author: &Author, paths: &[&str]| Commit {
            id: format!("{id:04}"),
            time: END - half_lives_ago * 90 * 86_400,
            author: author.clone(),
            files_changed: paths.len(),
            changes: paths
                .iter()
                .map(|path| FileChange {
                    path: path.to_string(),
                    previous_path: None,
                    added: 6,
                    deleted: 2,
                })
                .collect(),
        };
        let mut commits: Vec<Commit> = (0..6)
            .map(|i| commit(i, i as i64 % 3, &ana, &["src/main.rs", "web/app.js"]))
            .collect();
        commits.extend((6..9).map(|i| commit(i, i as i64 % 3, &luis, &["src/util/io.rs"])));
        commits
            .extend((9..12).map(|i| commit(i, i as i64 % 3, &ana, &["README.md", "src/main.rs"])));

        let mut report = sample();
        let options = HistoryOptions {
            hotspot_threshold: 0.75,
            ..HistoryOptions::default()
        };
        report.history = build_history(&report.files, &commits, &options);
        report
    }

    /// Informe sin ningún archivo.
    /// Un informe con todos los bloques llenos: historia, dependencias, secretos e higiene.
    pub(crate) fn full() -> Report {
        let mut report = sample_with_history();
        report.dependencies = sample_with_dependencies().dependencies;
        report.secrets = sample_with_secrets().secrets;
        report.hygiene = sample_with_hygiene().hygiene;
        report
    }

    /// `sample()` con las nueve comprobaciones de higiene: cinco pasan, tres fallan y una no
    /// es aplicable.
    pub(crate) fn sample_with_hygiene() -> Report {
        use debtscope_core::{CheckStatus, HygieneCheck, HygieneReport};

        let check = |id, status, detail: &str| HygieneCheck {
            id,
            status,
            detail: detail.to_string(),
        };
        let mut report = sample();
        report.hygiene = HygieneReport::new(vec![
            check("readme", CheckStatus::Pass, "README.md"),
            check(
                "license",
                CheckStatus::Fail,
                "no LICENSE, LICENCE, COPYING or UNLICENSE in the root",
            ),
            check("contributing", CheckStatus::Pass, ".github/CONTRIBUTING.md"),
            check(
                "security",
                CheckStatus::Fail,
                "no SECURITY.md in the root, .github/ or docs/",
            ),
            check("tests", CheckStatus::Pass, "tests/a.rs"),
            check("ci", CheckStatus::Pass, ".github/workflows/ci.yml"),
            check(
                "gitignore",
                CheckStatus::Pass,
                ".gitignore ignores the build artifacts",
            ),
            check(
                "lockfiles",
                CheckStatus::Fail,
                "manifests without a lockfile: web/pack\u{1b}[31mage.json",
            ),
            check(
                "tracked_files",
                CheckStatus::NotApplicable,
                "not a Git repository, or git is not available",
            ),
        ]);
        report
    }

    /// `sample()` con secretos: dos de alta confianza, uno de media y una supresión.
    pub(crate) fn sample_with_secrets() -> Report {
        use debtscope_core::{Confidence, Masked, SecretFinding, SecretReport};

        let finding =
            |path: &str, line: u32, rule: &'static str, confidence, masked| SecretFinding {
                rule,
                confidence,
                path: path.to_string(),
                line,
                masked,
            };
        let mut report = sample();
        report.secrets = SecretReport::new(
            vec![
                finding(
                    "config/.env",
                    3,
                    "github_token",
                    Confidence::High,
                    Masked::with_prefix("ghp_", 40).unwrap(),
                ),
                finding(
                    "deploy/id_rsa",
                    1,
                    "private_key",
                    Confidence::High,
                    Masked::block("RSA", 26).unwrap(),
                ),
                finding(
                    "bad\u{1b}[31m.txt",
                    9,
                    "generic_secret",
                    Confidence::Medium,
                    Masked::length_only(24),
                ),
            ],
            1,
            12,
        );
        report
    }

    /// `sample()` con dependencias de tres ecosistemas, un duplicado, un error y texto hostil.
    pub(crate) fn sample_with_dependencies() -> Report {
        use debtscope_core::{
            DepError, DepErrorReason, DepKind, DepSource, Dependency, DependencyReport, Duplicate,
            Ecosystem, Lockfile, Manifest, Pin,
        };

        let dependency = |name: &str, pin: Pin, resolved: Option<&str>| Dependency {
            name: name.to_string(),
            requirement: Some("1".to_string()),
            kind: DepKind::Runtime,
            source: DepSource::Registry,
            pin: Some(pin),
            resolved: resolved.map(String::from),
        };
        let mut report = sample();
        report.dependencies = DependencyReport::new(
            vec![
                Manifest {
                    path: "Cargo.toml".to_string(),
                    ecosystem: Ecosystem::Rust,
                    partial: false,
                    lockfile: Some("Cargo.lock".to_string()),
                    declared: vec![
                        dependency("serde", Pin::Range, Some("1.0.2")),
                        dependency("anyhow", Pin::Exact, Some("1.0.0")),
                    ],
                },
                Manifest {
                    path: "web/package.json".to_string(),
                    ecosystem: Ecosystem::Node,
                    partial: false,
                    lockfile: None,
                    declared: vec![dependency("left-pad", Pin::Any, None)],
                },
                Manifest {
                    path: "app/build.gradle".to_string(),
                    ecosystem: Ecosystem::Gradle,
                    partial: true,
                    lockfile: None,
                    declared: Vec::new(),
                },
            ],
            vec![Lockfile {
                path: "Cargo.lock".to_string(),
                ecosystem: Ecosystem::Rust,
                packages: 12,
                duplicates: vec![Duplicate {
                    name: "syn".to_string(),
                    versions: vec!["1.0.0".to_string(), "2.0.0".to_string()],
                }],
            }],
            vec![DepError {
                path: "bad\u{1b}[31m/package.json".to_string(),
                reason: DepErrorReason::Malformed,
                detail: Some("line 3, column 7".to_string()),
            }],
        );
        report
    }

    pub(crate) fn empty() -> Report {
        build_report(Vec::new(), tool())
    }
}
