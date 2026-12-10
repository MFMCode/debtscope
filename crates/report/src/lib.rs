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

    /// Informe sin ningún archivo.
    pub(crate) fn empty() -> Report {
        build_report(Vec::new(), tool())
    }
}
