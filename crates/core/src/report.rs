//! Informe de análisis: tipos, agregación pura y puerto de presentación.
//!
//! `build_report` es una función pura que ordena y agrega con `BTreeMap`: el
//! resultado no depende del orden de entrada ni del número de hilos.

use std::collections::BTreeMap;

use serde::Serialize;
use thiserror::Error;

use crate::analyze::TextAnalysis;
use crate::complexity::Structure;
use crate::counts::LineCounts;
use crate::history_report::{History, UnavailableReason};
use crate::marker::MarkerKind;

/// Versión del formato del informe. Solo cambia si se rompe el esquema.
pub const SCHEMA_VERSION: u32 = 2;

/// Herramienta que generó el informe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolInfo {
    pub name: String,
    pub version: String,
}

/// Motivo por el que un archivo reconocido no se analizó.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    Binary,
    TooLarge,
    NotUtf8,
    Unreadable,
}

/// Archivo omitido y su motivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkippedFile {
    pub path: String,
    pub reason: SkipReason,
}

/// Resultado de procesar un archivo, antes de agregar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOutcome {
    Analyzed {
        path: String,
        language: String,
        analysis: TextAnalysis,
        /// Si la cabecera del archivo lo declara generado.
        generated: bool,
        /// Complejidad cognitiva; `None` en los archivos de datos.
        structure: Option<Structure>,
    },
    Skipped(SkippedFile),
    Unrecognized,
}

/// Totales de todo el análisis.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// Archivos analizados.
    pub files: u64,
    pub skipped_files: u64,
    pub unrecognized_files: u64,
    #[serde(flatten)]
    pub counts: LineCounts,
}

/// Totales de un lenguaje.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LanguageStats {
    pub name: String,
    pub files: u64,
    #[serde(flatten)]
    pub counts: LineCounts,
}

/// Totales de una carpeta, incluido todo su subárbol. La raíz es `.`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DirectoryStats {
    pub path: String,
    pub files: u64,
    #[serde(flatten)]
    pub counts: LineCounts,
}

/// Métricas de un archivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileMetrics {
    pub path: String,
    pub language: String,
    #[serde(flatten)]
    pub counts: LineCounts,
    /// Archivo generado según su cabecera. Se omite del JSON si es `false`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
}

/// Marcador con el archivo donde se encontró.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MarkerHit {
    pub path: String,
    pub line: u32,
    pub kind: MarkerKind,
    pub text: String,
}

/// Informe completo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub tool: ToolInfo,
    pub summary: Summary,
    pub languages: Vec<LanguageStats>,
    pub directories: Vec<DirectoryStats>,
    pub files: Vec<FileMetrics>,
    pub markers: Vec<MarkerHit>,
    pub skipped: Vec<SkippedFile>,
    /// Historia de Git. `build_report` la deja como no solicitada; quien la
    /// calcula la sustituye con `build_history`.
    pub history: History,
}

/// Error al presentar un informe.
#[derive(Debug, Error)]
pub enum ReportError {
    #[error("could not serialize the report: {0}")]
    Serialization(String),
}

/// Puerto de presentación: convierte un informe en texto.
pub trait Reporter {
    fn render(&self, report: &Report) -> Result<String, ReportError>;
}

/// Agrega los resultados de los archivos en un informe ordenado.
pub fn build_report(outcomes: impl IntoIterator<Item = FileOutcome>, tool: ToolInfo) -> Report {
    let mut files = Vec::new();
    let mut markers = Vec::new();
    let mut skipped = Vec::new();
    let mut unrecognized_files = 0u64;

    for outcome in outcomes {
        match outcome {
            FileOutcome::Analyzed {
                path,
                language,
                analysis,
                generated,
                structure: _,
            } => {
                markers.extend(analysis.markers.into_iter().map(|marker| MarkerHit {
                    path: path.clone(),
                    line: marker.line,
                    kind: marker.kind,
                    text: marker.text,
                }));
                files.push(FileMetrics {
                    path,
                    language,
                    counts: analysis.counts,
                    generated,
                });
            }
            FileOutcome::Skipped(file) => skipped.push(file),
            FileOutcome::Unrecognized => unrecognized_files += 1,
        }
    }

    let file_key = |f: &FileMetrics| (f.path.clone(), f.language.clone());
    files.sort_by_cached_key(file_key);
    markers.sort_by(|a, b| {
        (&a.path, a.line, a.kind, &a.text).cmp(&(&b.path, b.line, b.kind, &b.text))
    });
    skipped.sort_by(|a, b| (&a.path, a.reason).cmp(&(&b.path, b.reason)));

    let mut total = LineCounts::default();
    let mut by_language: BTreeMap<&str, (u64, LineCounts)> = BTreeMap::new();
    let mut by_directory: BTreeMap<&str, (u64, LineCounts)> = BTreeMap::new();
    for file in &files {
        total += file.counts;
        add_to(
            by_language.entry(file.language.as_str()).or_default(),
            file.counts,
        );
        for (index, _) in file.path.match_indices('/') {
            if let Some(directory) = file.path.get(..index).filter(|d| !d.is_empty()) {
                add_to(by_directory.entry(directory).or_default(), file.counts);
            }
        }
    }

    let count = |len: usize| u64::try_from(len).unwrap_or(u64::MAX);
    let mut languages: Vec<LanguageStats> = by_language
        .into_iter()
        .map(|(name, (files, counts))| LanguageStats {
            name: name.to_string(),
            files,
            counts,
        })
        .collect();
    languages.sort_by(|a, b| {
        b.counts
            .code
            .cmp(&a.counts.code)
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut directories = Vec::new();
    if !files.is_empty() {
        directories.push(DirectoryStats {
            path: ".".to_string(),
            files: count(files.len()),
            counts: total,
        });
    }
    directories.extend(
        by_directory
            .into_iter()
            .map(|(path, (files, counts))| DirectoryStats {
                path: path.to_string(),
                files,
                counts,
            }),
    );

    Report {
        schema_version: SCHEMA_VERSION,
        tool,
        summary: Summary {
            files: count(files.len()),
            skipped_files: count(skipped.len()),
            unrecognized_files,
            counts: total,
        },
        languages,
        directories,
        files,
        markers,
        skipped,
        history: History::Unavailable {
            reason: UnavailableReason::Disabled,
        },
    }
}

fn add_to(entry: &mut (u64, LineCounts), counts: LineCounts) {
    entry.0 += 1;
    entry.1 += counts;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marker::Marker;
    use proptest::prelude::*;

    fn tool() -> ToolInfo {
        ToolInfo {
            name: "debtscope".to_string(),
            version: "0.0.0-test".to_string(),
        }
    }

    fn analysis(code: u64, comments: u64, blank: u64) -> TextAnalysis {
        TextAnalysis {
            counts: LineCounts {
                code,
                comments,
                blank,
            },
            markers: Vec::new(),
        }
    }

    fn analyzed(path: &str, language: &str, code: u64, comments: u64, blank: u64) -> FileOutcome {
        FileOutcome::Analyzed {
            path: path.to_string(),
            language: language.to_string(),
            analysis: analysis(code, comments, blank),
            generated: false,
            structure: None,
        }
    }

    fn sample() -> Vec<FileOutcome> {
        vec![
            analyzed("src/main.rs", "Rust", 10, 2, 1),
            analyzed("web/app.js", "JavaScript", 7, 0, 2),
            analyzed("src/util/io.rs", "Rust", 5, 1, 0),
            analyzed("README.md", "Markdown", 0, 3, 1),
        ]
    }

    fn counts(code: u64, comments: u64, blank: u64) -> LineCounts {
        LineCounts {
            code,
            comments,
            blank,
        }
    }

    #[test]
    fn req_02_aggregates_totals_by_language_and_by_directory() {
        let report = build_report(sample(), tool());

        assert_eq!(report.summary.files, 4);
        assert_eq!(report.summary.counts, counts(22, 6, 4));

        let languages: Vec<_> = report
            .languages
            .iter()
            .map(|l| (l.name.as_str(), l.files, l.counts))
            .collect();
        assert_eq!(
            languages,
            vec![
                ("Rust", 2, counts(15, 3, 1)),
                ("JavaScript", 1, counts(7, 0, 2)),
                ("Markdown", 1, counts(0, 3, 1)),
            ]
        );

        let directories: Vec<_> = report
            .directories
            .iter()
            .map(|d| (d.path.as_str(), d.files, d.counts))
            .collect();
        assert_eq!(
            directories,
            vec![
                (".", 4, counts(22, 6, 4)),
                ("src", 2, counts(15, 3, 1)),
                ("src/util", 1, counts(5, 1, 0)),
                ("web", 1, counts(7, 0, 2)),
            ]
        );
        assert_eq!(report.directories[0].counts, report.summary.counts);
    }

    #[test]
    fn req_04_languages_with_equal_code_are_ordered_by_name() {
        let report = build_report(
            vec![
                analyzed("b.py", "Python", 3, 0, 0),
                analyzed("a.rs", "Rust", 3, 0, 0),
                analyzed("c.js", "JavaScript", 3, 0, 0),
            ],
            tool(),
        );
        let names: Vec<_> = report.languages.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["JavaScript", "Python", "Rust"]);
    }

    #[test]
    fn req_04_files_are_sorted_by_path_and_carry_their_counts() {
        let report = build_report(sample(), tool());
        let files: Vec<_> = report
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.language.as_str(), f.counts.code))
            .collect();
        assert_eq!(
            files,
            vec![
                ("README.md", "Markdown", 0),
                ("src/main.rs", "Rust", 10),
                ("src/util/io.rs", "Rust", 5),
                ("web/app.js", "JavaScript", 7),
            ]
        );
    }

    #[test]
    fn req_04_report_carries_schema_version_and_tool_info() {
        let report = build_report(Vec::new(), tool());
        assert_eq!(report.schema_version, SCHEMA_VERSION);
        assert_eq!(report.tool, tool());
        assert_eq!(report.summary, Summary::default());
        assert_eq!(
            report.directories,
            Vec::new(),
            "sin archivos no hay carpetas"
        );
    }

    #[test]
    fn req_01_counts_skipped_and_unrecognized_files_apart_from_analyzed_ones() {
        let report = build_report(
            vec![
                FileOutcome::Skipped(SkippedFile {
                    path: "z.rs".to_string(),
                    reason: SkipReason::Binary,
                }),
                FileOutcome::Unrecognized,
                analyzed("a.rs", "Rust", 1, 0, 0),
                FileOutcome::Skipped(SkippedFile {
                    path: "b.rs".to_string(),
                    reason: SkipReason::TooLarge,
                }),
                FileOutcome::Unrecognized,
            ],
            tool(),
        );
        assert_eq!(report.summary.files, 1);
        assert_eq!(report.summary.skipped_files, 2);
        assert_eq!(report.summary.unrecognized_files, 2);
        let skipped: Vec<_> = report
            .skipped
            .iter()
            .map(|s| (s.path.as_str(), s.reason))
            .collect();
        assert_eq!(
            skipped,
            vec![("b.rs", SkipReason::TooLarge), ("z.rs", SkipReason::Binary)]
        );
        assert_eq!(report.files.len(), 1);
    }

    #[test]
    fn req_03_markers_are_listed_with_their_path_sorted_by_path_line_and_kind() {
        let marker = |line, kind, text: &str| Marker {
            line,
            kind,
            text: text.to_string(),
        };
        let with_markers = |path: &str, markers: Vec<Marker>| FileOutcome::Analyzed {
            path: path.to_string(),
            language: "Rust".to_string(),
            analysis: TextAnalysis {
                counts: LineCounts::default(),
                markers,
            },
            generated: false,
            structure: None,
        };
        let report = build_report(
            vec![
                with_markers("b.rs", vec![marker(2, MarkerKind::Hack, "HACK")]),
                with_markers(
                    "a.rs",
                    vec![
                        marker(9, MarkerKind::Todo, "TODO x"),
                        marker(3, MarkerKind::Fixme, "FIXME y"),
                    ],
                ),
            ],
            tool(),
        );
        let hits: Vec<_> = report
            .markers
            .iter()
            .map(|m| (m.path.as_str(), m.line, m.kind))
            .collect();
        assert_eq!(
            hits,
            vec![
                ("a.rs", 3, MarkerKind::Fixme),
                ("a.rs", 9, MarkerKind::Todo),
                ("b.rs", 2, MarkerKind::Hack),
            ]
        );
    }

    fn outcomes_strategy() -> impl Strategy<Value = Vec<FileOutcome>> {
        prop::collection::vec((0u64..50, 0u64..50, 0u64..50, 0usize..4, 0usize..3), 0..40).prop_map(
            |rows| {
                let languages = ["Rust", "Python", "Markdown", "JavaScript"];
                rows.into_iter()
                    .enumerate()
                    .map(|(index, (code, comments, blank, language, dir))| {
                        analyzed(
                            &format!("dir{dir}/sub/f{index}.x"),
                            languages[language],
                            code,
                            comments,
                            blank,
                        )
                    })
                    .collect()
            },
        )
    }

    proptest! {
        #[test]
        fn req_04_report_does_not_depend_on_the_order_of_the_input(outcomes in outcomes_strategy()) {
            let mut reversed = outcomes.clone();
            reversed.reverse();
            prop_assert_eq!(build_report(outcomes, tool()), build_report(reversed, tool()));
        }

        #[test]
        fn req_02_root_directory_and_language_totals_match_the_summary(outcomes in outcomes_strategy()) {
            let report = build_report(outcomes, tool());
            let by_language = report.languages.iter().fold(LineCounts::default(), |acc, l| acc + l.counts);
            prop_assert_eq!(by_language, report.summary.counts);
            if let Some(root) = report.directories.first() {
                prop_assert_eq!(&root.path, ".");
                prop_assert_eq!(root.counts, report.summary.counts);
                prop_assert_eq!(root.files, report.summary.files);
            }
        }
    }
}
