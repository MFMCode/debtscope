//! Presentación de informes: terminal y JSON.
//!
//! Cada presentación implementa el puerto [`debtscope_core::Reporter`]. Todas
//! producen un texto determinista que termina en un único salto de línea.

#![forbid(unsafe_code)]

pub mod json;
pub mod terminal;

pub use json::JsonReporter;
pub use terminal::TerminalReporter;

#[cfg(test)]
pub(crate) mod fixtures {
    use debtscope_core::{
        FileOutcome, Marker, MarkerKind, Report, SkipReason, SkippedFile, TextAnalysis, ToolInfo,
        build_report,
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
                analyzed(
                    "src/main.rs",
                    "Rust",
                    (10, 2, 1),
                    vec![marker(3, MarkerKind::Todo, "TODO: handle errors")],
                ),
                analyzed(
                    "src/util/io.rs",
                    "Rust",
                    (5, 1, 0),
                    vec![marker(9, MarkerKind::Fixme, "FIXME \"quoted\" text")],
                ),
                analyzed("web/app.js", "JavaScript", (7, 0, 2), Vec::new()),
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
    pub(crate) fn empty() -> Report {
        build_report(Vec::new(), tool())
    }
}
