//! Informe de análisis: tipos, agregación pura y puerto de presentación.
//!
//! `build_report` es una función pura que ordena y agrega con `BTreeMap`: el
//! resultado no depende del orden de entrada ni del número de hilos.

use std::collections::BTreeMap;

use serde::Serialize;
use thiserror::Error;

use crate::analyze::TextAnalysis;
use crate::complexity::{FileComplexity, Structure};
use crate::counts::LineCounts;
use crate::deps::DependencyReport;
use crate::exclude::is_excluded_path;
use crate::history_report::{History, UnavailableReason};
use crate::hygiene::HygieneReport;
use crate::marker::MarkerKind;
use crate::secrets::SecretReport;

/// Versión del formato del informe. Solo cambia si se rompe el esquema.
pub const SCHEMA_VERSION: u32 = 4;

/// Funciones más complejas que lista el informe.
pub const TOP_FUNCTIONS: usize = 20;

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

/// Cuántos archivos de código tienen complejidad estructural y cuántos solo
/// aproximada. Los archivos de datos no cuentan.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ComplexitySummary {
    pub structural_files: u64,
    pub approximate_files: u64,
    /// Porcentaje de archivos de código con análisis estructural, con un
    /// decimal; 0 si no hay archivos de código.
    pub structural_percent: f64,
    /// Archivos estructurales con errores de sintaxis.
    pub partial_files: u64,
}

/// Totales de todo el análisis.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Summary {
    /// Archivos analizados.
    pub files: u64,
    pub skipped_files: u64,
    pub unrecognized_files: u64,
    #[serde(flatten)]
    pub counts: LineCounts,
    pub complexity: ComplexitySummary,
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
    /// Complejidad cognitiva. Los archivos de datos no la llevan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub complexity: Option<FileComplexity>,
}

/// Una función entre las más complejas del repositorio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TopFunction {
    pub path: String,
    pub name: String,
    pub line: u32,
    pub value: u64,
    /// Métricas extra de la función (REQ-12); no intervienen en ningún score.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<u32>,
    pub max_nesting: u64,
}

/// Mayor valor primero y, a igualdad, ruta, línea y nombre: un orden total, para
/// que el resultado no dependa del orden de los archivos.
fn top_order(a: &TopFunction, b: &TopFunction) -> std::cmp::Ordering {
    b.value
        .cmp(&a.value)
        .then_with(|| a.path.cmp(&b.path))
        .then(a.line.cmp(&b.line))
        .then_with(|| a.name.cmp(&b.name))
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
    /// Las [`TOP_FUNCTIONS`] funciones más complejas de todo el repositorio.
    pub top_functions: Vec<TopFunction>,
    pub markers: Vec<MarkerHit>,
    pub skipped: Vec<SkippedFile>,
    /// Dependencias. `build_report` la deja vacía; quien las lee del repositorio la
    /// sustituye (como la historia).
    pub dependencies: DependencyReport,
    /// Secretos. `build_report` la deja vacía; quien los busca la sustituye.
    pub secrets: SecretReport,
    /// Higiene. `build_report` la deja sin comprobaciones; quien la evalúa la sustituye.
    pub hygiene: HygieneReport,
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
    let mut top_functions: Vec<TopFunction> = Vec::new();

    for outcome in outcomes {
        match outcome {
            FileOutcome::Analyzed {
                path,
                language,
                analysis,
                generated,
                structure,
            } => {
                let complexity = structure.map(|structure| {
                    // Como en los hotspots, lo generado o vendorizado no es accionable.
                    let actionable = !generated && !is_excluded_path(&path);
                    if let (true, Structure::Parsed(parsed)) = (actionable, &structure) {
                        top_functions.extend(parsed.top.iter().map(|function| TopFunction {
                            path: path.clone(),
                            name: function.name.clone(),
                            line: function.line,
                            value: function.value,
                            lines: function.lines,
                            max_nesting: function.max_nesting,
                        }));
                        // Acota la memoria en repositorios enormes.
                        top_functions.sort_by(top_order);
                        top_functions.truncate(TOP_FUNCTIONS);
                    }
                    structure.into_complexity(analysis.counts.code)
                });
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
                    complexity,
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
    let complexity = complexity_summary(&files);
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
            complexity,
        },
        languages,
        directories,
        files,
        top_functions,
        markers,
        skipped,
        dependencies: DependencyReport::new(Vec::new(), Vec::new(), Vec::new()),
        secrets: SecretReport::new(Vec::new(), 0, 0),
        hygiene: HygieneReport::new(Vec::new()),
        history: History::Unavailable {
            reason: UnavailableReason::Disabled,
        },
    }
}

fn complexity_summary(files: &[FileMetrics]) -> ComplexitySummary {
    let mut summary = ComplexitySummary::default();
    for complexity in files.iter().filter_map(|file| file.complexity.as_ref()) {
        match complexity {
            FileComplexity::Structural { partial, .. } => {
                summary.structural_files += 1;
                summary.partial_files += u64::from(*partial);
            }
            FileComplexity::Approximate { .. } => summary.approximate_files += 1,
        }
    }
    let total = summary.structural_files + summary.approximate_files;
    if total > 0 {
        // Décimas con redondeo al más cercano, en enteros para no acumular error.
        let tenths = (u128::from(summary.structural_files) * 1000 + u128::from(total) / 2)
            / u128::from(total);
        summary.structural_percent = f64::from(u32::try_from(tenths).unwrap_or(1000)) / 10.0;
    }
    summary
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

    // --- Complejidad cognitiva (fase 3) ---

    use crate::complexity::{
        ApproxReason, FileComplexity, FileStructure, FunctionComplexity, Structure, Unit, UnitKind,
    };

    fn function(name: &str, line: u32, value: u64) -> Unit {
        Unit {
            kind: UnitKind::Function,
            function: FunctionComplexity {
                name: name.to_string(),
                line,
                value,
                lines: Some(1),
                max_nesting: 0,
            },
        }
    }

    fn parsed(units: Vec<Unit>, partial: bool) -> Structure {
        Structure::Parsed(FileStructure::from_units(units, partial))
    }

    fn coded(path: &str, code_lines: u64, structure: Option<Structure>) -> FileOutcome {
        FileOutcome::Analyzed {
            path: path.to_string(),
            language: "Rust".to_string(),
            analysis: analysis(code_lines, 0, 0),
            generated: false,
            structure,
        }
    }

    fn complexity_of<'a>(report: &'a Report, path: &str) -> &'a Option<FileComplexity> {
        &report
            .files
            .iter()
            .find(|f| f.path == path)
            .unwrap()
            .complexity
    }

    #[test]
    fn req_11_each_code_file_carries_its_complexity_and_data_files_do_not() {
        let report = build_report(
            vec![
                coded("a.rs", 10, Some(parsed(vec![function("f", 3, 4)], false))),
                coded(
                    "b.sh",
                    30,
                    Some(Structure::Unavailable(ApproxReason::NoGrammar)),
                ),
                coded("README.md", 5, None),
            ],
            tool(),
        );
        assert_eq!(
            complexity_of(&report, "a.rs"),
            &Some(FileComplexity::Structural {
                value: 4,
                functions: 1,
                worst: Some(FunctionComplexity {
                    name: "f".to_string(),
                    line: 3,
                    value: 4,
                    lines: Some(1),
                    max_nesting: 0
                }),
                partial: false,
            })
        );
        assert_eq!(
            complexity_of(&report, "b.sh"),
            &Some(FileComplexity::Approximate {
                value: 30,
                reason: ApproxReason::NoGrammar
            })
        );
        assert_eq!(complexity_of(&report, "README.md"), &None);
    }

    #[test]
    fn req_11_the_summary_counts_structural_approximate_and_partial_files() {
        let report = build_report(
            vec![
                coded("a.rs", 10, Some(parsed(vec![function("f", 1, 1)], false))),
                coded("b.rs", 10, Some(parsed(vec![function("g", 1, 2)], true))),
                coded("c.rs", 10, Some(parsed(Vec::new(), false))),
                coded(
                    "d.sh",
                    10,
                    Some(Structure::Unavailable(ApproxReason::NoGrammar)),
                ),
                coded("e.md", 10, None),
            ],
            tool(),
        );
        let summary = &report.summary.complexity;
        assert_eq!(summary.structural_files, 3);
        assert_eq!(summary.approximate_files, 1);
        assert_eq!(summary.partial_files, 1);
        assert_eq!(summary.structural_percent, 75.0);
    }

    #[test]
    fn req_11_the_structural_percentage_is_rounded_to_one_decimal() {
        let percent = |structural: usize, approximate: usize| {
            let mut files: Vec<FileOutcome> = (0..structural)
                .map(|i| coded(&format!("s{i}.rs"), 1, Some(parsed(Vec::new(), false))))
                .collect();
            files.extend((0..approximate).map(|i| {
                coded(
                    &format!("a{i}.sh"),
                    1,
                    Some(Structure::Unavailable(ApproxReason::Timeout)),
                )
            }));
            build_report(files, tool())
                .summary
                .complexity
                .structural_percent
        };
        assert_eq!(percent(0, 0), 0.0);
        assert_eq!(percent(0, 3), 0.0);
        assert_eq!(percent(3, 0), 100.0);
        assert_eq!(percent(1, 2), 33.3);
        assert_eq!(percent(2, 1), 66.7);
        assert_eq!(percent(1, 5), 16.7);
        assert_eq!(percent(1, 7), 12.5);
        assert_eq!(percent(1, 15), 6.3);
        assert_eq!(percent(1, 199), 0.5);
    }

    #[test]
    fn req_11_files_without_complexity_do_not_count_as_code_files() {
        let report = build_report(vec![coded("a.md", 3, None)], tool());
        assert_eq!(report.summary.complexity, ComplexitySummary::default());
    }

    #[test]
    fn req_11_generated_and_vendored_files_stay_out_of_top_functions_but_keep_their_complexity() {
        let generated = FileOutcome::Analyzed {
            path: "src/gen.rs".to_string(),
            language: "Rust".to_string(),
            analysis: analysis(1, 0, 0),
            generated: true,
            structure: Some(parsed(vec![function("big", 1, 90)], false)),
        };
        let report = build_report(
            vec![
                generated,
                coded(
                    "vendor/lib.rs",
                    1,
                    Some(parsed(vec![function("big", 1, 80)], false)),
                ),
                coded(
                    "web/app.min.js",
                    1,
                    Some(parsed(vec![function("big", 1, 70)], false)),
                ),
                coded(
                    "src/own.rs",
                    1,
                    Some(parsed(vec![function("small", 1, 3)], false)),
                ),
            ],
            tool(),
        );
        let top: Vec<_> = report
            .top_functions
            .iter()
            .map(|f| f.path.as_str())
            .collect();
        assert_eq!(top, ["src/own.rs"]);
        assert_eq!(report.summary.complexity.structural_files, 4);
        for path in ["src/gen.rs", "vendor/lib.rs", "web/app.min.js"] {
            assert!(
                matches!(
                    complexity_of(&report, path),
                    Some(FileComplexity::Structural { .. })
                ),
                "{path}"
            );
        }
    }

    #[test]
    fn req_13_a_report_starts_with_no_dependencies_and_the_schema_version_four() {
        let report = build_report(Vec::new(), tool());
        assert_eq!(report.schema_version, 4);
        assert!(report.dependencies.manifests.is_empty());
        assert!(report.dependencies.lockfiles.is_empty());
        assert_eq!(report.dependencies.summary.errors, 0);
    }

    #[test]
    fn req_16_a_report_starts_without_hygiene_checks() {
        let report = build_report(Vec::new(), tool());
        assert!(report.hygiene.checks.is_empty());
        assert_eq!((report.hygiene.earned, report.hygiene.possible), (0, 0));
        assert!(report.hygiene.percent.abs() < f64::EPSILON);
    }

    #[test]
    fn req_15_a_report_starts_with_no_secrets() {
        let report = build_report(Vec::new(), tool());
        assert!(report.secrets.findings.is_empty());
        assert_eq!(report.secrets.summary.total, 0);
        assert_eq!(report.secrets.summary.files_scanned, 0);
    }

    #[test]
    fn req_12_top_functions_carry_the_extra_metrics_of_their_function() {
        let unit = Unit {
            kind: UnitKind::Function,
            function: FunctionComplexity {
                name: "deep".to_string(),
                line: 7,
                value: 9,
                lines: Some(12),
                max_nesting: 4,
            },
        };
        let module = Unit {
            kind: UnitKind::Module,
            function: FunctionComplexity {
                name: "<module>".to_string(),
                line: 1,
                value: 2,
                lines: None,
                max_nesting: 1,
            },
        };
        let report = build_report(
            vec![coded("a.rs", 1, Some(parsed(vec![unit, module], false)))],
            tool(),
        );
        let top = &report.top_functions;
        assert_eq!(
            (top[0].name.as_str(), top[0].lines, top[0].max_nesting),
            ("deep", Some(12), 4)
        );
        assert_eq!(
            (top[1].name.as_str(), top[1].lines, top[1].max_nesting),
            ("<module>", None, 1)
        );
    }

    #[test]
    fn req_10_top_functions_are_the_twenty_most_complex_with_a_total_order() {
        let outcomes: Vec<FileOutcome> = (0..6)
            .map(|file| {
                let units = (0..5)
                    .map(|i| {
                        function(
                            &format!("f{file}_{i}"),
                            u32::try_from(i).unwrap() + 1,
                            u64::try_from((file * 5 + i) % 7).unwrap() + 1,
                        )
                    })
                    .collect();
                coded(&format!("src/{file}.rs"), 10, Some(parsed(units, false)))
            })
            .collect();
        let report = build_report(outcomes, tool());
        let top = &report.top_functions;
        assert_eq!(top.len(), TOP_FUNCTIONS);
        assert_eq!(TOP_FUNCTIONS, 20);
        assert!(top.windows(2).all(|pair| {
            let key = |f: &TopFunction| (std::cmp::Reverse(f.value), f.path.clone(), f.line);
            key(&pair[0]) < key(&pair[1])
        }));
        // 30 funciones con valores 1 a 7: los valores 3 a 7 aparecen cuatro veces cada
        // uno, justo las 20 mayores.
        assert_eq!(top[0].value, 7);
        assert_eq!(top.last().unwrap().value, 3);
    }

    #[test]
    fn req_10_ties_in_top_functions_go_by_path_then_line_and_include_the_module_unit() {
        let report = build_report(
            vec![
                coded("b.rs", 1, Some(parsed(vec![function("x", 9, 5)], false))),
                coded(
                    "a.rs",
                    1,
                    Some(parsed(
                        vec![function("y", 20, 5), function("z", 2, 5)],
                        false,
                    )),
                ),
            ],
            tool(),
        );
        let order: Vec<(&str, u32)> = report
            .top_functions
            .iter()
            .map(|f| (f.path.as_str(), f.line))
            .collect();
        assert_eq!(order, [("a.rs", 2), ("a.rs", 20), ("b.rs", 9)]);
    }

    #[test]
    fn req_10_the_top_functions_do_not_depend_on_the_order_of_the_files() {
        let outcomes = || {
            vec![
                coded("c.rs", 1, Some(parsed(vec![function("c", 1, 3)], false))),
                coded("a.rs", 1, Some(parsed(vec![function("a", 1, 9)], false))),
                coded("b.rs", 1, Some(parsed(vec![function("b", 1, 3)], false))),
            ]
        };
        let forward = build_report(outcomes(), tool());
        let mut reversed = outcomes();
        reversed.reverse();
        assert_eq!(forward, build_report(reversed, tool()));
    }

    #[test]
    fn req_10_files_without_complexity_add_no_top_functions() {
        let report = build_report(
            vec![
                coded("a.rs", 1, Some(parsed(Vec::new(), false))),
                coded(
                    "b.sh",
                    1,
                    Some(Structure::Unavailable(ApproxReason::NoGrammar)),
                ),
            ],
            tool(),
        );
        assert!(report.top_functions.is_empty());
    }

    #[test]
    fn req_04_the_schema_version_is_four() {
        assert_eq!(SCHEMA_VERSION, 4);
        assert_eq!(build_report(Vec::new(), tool()).schema_version, 4);
    }
}
