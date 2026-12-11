//! Presentación en texto plano para la terminal.
//!
//! Sin colores ni secuencias de escape, y sin depender del ancho de la
//! terminal: las columnas se alinean según los datos.

use std::fmt::Write;

use debtscope_core::{
    CheckStatus, Complexity, Confidence, DepErrorReason, Ecosystem, History, HistoryReport,
    MarkerKind, Report, ReportError, Reporter, SkipReason, UnavailableReason,
};

/// Número máximo de archivos omitidos que se listan.
pub const MAX_LISTED_SKIPPED: usize = 10;

/// Funciones que lista la sección de complejidad cognitiva.
pub const MAX_LISTED_FUNCTIONS: usize = 10;

/// Paquetes duplicados y errores que lista la sección de dependencias.
pub const MAX_LISTED_DEPENDENCIES: usize = 20;

/// Hallazgos de secretos que lista la sección de secretos.
pub const MAX_LISTED_SECRETS: usize = 20;

/// Filas de cada lista de la sección de historia (hotspots, autores y parejas).
pub const MAX_LISTED_HISTORY: usize = 10;

const HEADERS: [&str; 5] = ["Language", "Files", "Code", "Comments", "Blank"];

/// Tabla por lenguaje con totales, marcadores, omitidos y no reconocidos.
#[derive(Debug, Clone, Copy, Default)]
pub struct TerminalReporter;

impl Reporter for TerminalReporter {
    fn render(&self, report: &Report) -> Result<String, ReportError> {
        let mut out = String::new();
        let _ = writeln!(out, "{} {}", report.tool.name, report.tool.version);
        out.push('\n');
        if report.languages.is_empty() {
            out.push_str("No analyzable files found.\n");
        } else {
            out.push_str(&language_table(report));
        }
        out.push('\n');
        let _ = writeln!(out, "Markers: {}", marker_summary(report));
        out.push_str(&skipped_section(report));
        let _ = writeln!(
            out,
            "Unrecognized files: {}",
            report.summary.unrecognized_files
        );
        out.push_str(&complexity_section(report));
        out.push_str(&dependencies_section(report));
        out.push_str(&secrets_section(report));
        out.push_str(&hygiene_section(report));
        out.push_str(&history_section(&report.history));
        Ok(out)
    }
}

fn language_table(report: &Report) -> String {
    let header = HEADERS.map(String::from);
    let rows: Vec<[String; 5]> = report
        .languages
        .iter()
        .map(|language| {
            [
                language.name.clone(),
                language.files.to_string(),
                language.counts.code.to_string(),
                language.counts.comments.to_string(),
                language.counts.blank.to_string(),
            ]
        })
        .collect();
    let total = [
        "Total".to_string(),
        report.summary.files.to_string(),
        report.summary.counts.code.to_string(),
        report.summary.counts.comments.to_string(),
        report.summary.counts.blank.to_string(),
    ];

    let widths: [usize; 5] = std::array::from_fn(|column| {
        std::iter::once(&header)
            .chain(&rows)
            .chain(std::iter::once(&total))
            .map(|row| row[column].chars().count())
            .max()
            .unwrap_or(0)
    });
    let rule = widths.map(|width| "-".repeat(width));

    let mut out = String::new();
    for row in std::iter::once(&header)
        .chain(std::iter::once(&rule))
        .chain(&rows)
        .chain(std::iter::once(&rule))
        .chain(std::iter::once(&total))
    {
        out.push_str(&format_row(row, &widths));
        out.push('\n');
    }
    out
}

/// Primera columna alineada a la izquierda y el resto a la derecha.
fn format_row(row: &[String; 5], widths: &[usize; 5]) -> String {
    let mut text = format!("{:<width$}", row[0], width = widths[0]);
    for (cell, width) in row.iter().zip(widths).skip(1) {
        let _ = write!(text, "  {cell:>width$}");
    }
    text
}

fn marker_summary(report: &Report) -> String {
    let parts: Vec<String> = [
        (MarkerKind::Todo, "TODO"),
        (MarkerKind::Fixme, "FIXME"),
        (MarkerKind::Hack, "HACK"),
    ]
    .into_iter()
    .filter_map(|(kind, label)| {
        let count = report.markers.iter().filter(|m| m.kind == kind).count();
        (count > 0).then(|| format!("{count} {label}"))
    })
    .collect();
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(", ")
    }
}

const REASONS: [(SkipReason, &str); 4] = [
    (SkipReason::Binary, "binary"),
    (SkipReason::TooLarge, "too_large"),
    (SkipReason::NotUtf8, "not_utf8"),
    (SkipReason::Unreadable, "unreadable"),
];

fn reason_label(reason: SkipReason) -> &'static str {
    REASONS
        .iter()
        .find(|(candidate, _)| *candidate == reason)
        .map_or("unknown", |(_, label)| label)
}

fn skipped_section(report: &Report) -> String {
    if report.skipped.is_empty() {
        return "Skipped files: none\n".to_string();
    }
    let by_reason: Vec<String> = REASONS
        .iter()
        .filter_map(|(reason, label)| {
            let count = report
                .skipped
                .iter()
                .filter(|s| s.reason == *reason)
                .count();
            (count > 0).then(|| format!("{label}: {count}"))
        })
        .collect();
    let mut out = format!(
        "Skipped files: {} ({})\n",
        report.skipped.len(),
        by_reason.join(", ")
    );
    for file in report.skipped.iter().take(MAX_LISTED_SKIPPED) {
        let _ = writeln!(
            out,
            "  {} ({})",
            printable(&file.path),
            reason_label(file.reason)
        );
    }
    let hidden = report.skipped.len().saturating_sub(MAX_LISTED_SKIPPED);
    if hidden > 0 {
        let _ = writeln!(out, "  ... and {hidden} more");
    }
    out
}

/// Sección de complejidad cognitiva. Sin archivos de código no se escribe nada.
fn complexity_section(report: &Report) -> String {
    let summary = &report.summary.complexity;
    if summary.structural_files + summary.approximate_files == 0 {
        return String::new();
    }
    let mut out = format!(
        "\nCognitive complexity: {:.1} % of code files analyzed structurally ({} partial)\n",
        summary.structural_percent, summary.partial_files
    );
    if report.top_functions.is_empty() {
        out.push_str("Most complex functions: none\n");
        return out;
    }
    let header = ["Value", "Location", "Function"].map(String::from).to_vec();
    let rows: Vec<Vec<String>> = report
        .top_functions
        .iter()
        .take(MAX_LISTED_FUNCTIONS)
        .map(|function| {
            vec![
                function.value.to_string(),
                format!("{}:{}", printable(&function.path), function.line),
                printable(&function.name),
            ]
        })
        .collect();
    out.push_str("Most complex functions\n");
    out.push_str(&table(&header, &rows, &[1, 2]));
    out
}

fn status_label(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Pass => "pass",
        CheckStatus::Fail => "fail",
        CheckStatus::NotApplicable => "not_applicable",
    }
}

fn hygiene_section(report: &Report) -> String {
    let hygiene = &report.hygiene;
    if hygiene.checks.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "\nHygiene: {} of {} checks pass ({:.1} %)\n",
        hygiene.earned, hygiene.possible, hygiene.percent
    );
    let header = ["Status", "Check", "Detail"].map(String::from).to_vec();
    let rows: Vec<Vec<String>> = hygiene
        .checks
        .iter()
        .map(|check| {
            vec![
                status_label(check.status).to_string(),
                check.id.to_string(),
                printable(&check.detail),
            ]
        })
        .collect();
    out.push_str(&table(&header, &rows, &[0, 1, 2]));
    out
}

fn confidence_label(confidence: Confidence) -> &'static str {
    match confidence {
        Confidence::High => "high",
        Confidence::Medium => "medium",
        Confidence::Low => "low",
    }
}

fn secrets_section(report: &Report) -> String {
    let summary = &report.secrets.summary;
    if summary.files_scanned == 0 && summary.total == 0 && summary.suppressed == 0 {
        return String::new();
    }
    let mut out = format!(
        "\nSecrets: {} found ({} high, {} medium, {} low), {} suppressed, {} files scanned\n",
        summary.total,
        summary.high,
        summary.medium,
        summary.low,
        summary.suppressed,
        summary.files_scanned
    );
    if report.secrets.findings.is_empty() {
        return out;
    }
    let header = ["Confidence", "Rule", "Location", "Value"]
        .map(String::from)
        .to_vec();
    let rows: Vec<Vec<String>> = report
        .secrets
        .findings
        .iter()
        .take(MAX_LISTED_SECRETS)
        .map(|finding| {
            vec![
                confidence_label(finding.confidence).to_string(),
                printable(finding.rule),
                format!("{}:{}", printable(&finding.path), finding.line),
                printable(finding.masked.as_str()),
            ]
        })
        .collect();
    if report.secrets.findings.len() > MAX_LISTED_SECRETS {
        let _ = writeln!(
            out,
            "First {MAX_LISTED_SECRETS} of {}",
            report.secrets.findings.len()
        );
    }
    out.push_str(&table(&header, &rows, &[0, 1, 2, 3]));
    out
}

fn ecosystem_label(ecosystem: Ecosystem) -> &'static str {
    match ecosystem {
        Ecosystem::Rust => "rust",
        Ecosystem::Node => "node",
        Ecosystem::Python => "python",
        Ecosystem::Gradle => "gradle",
        Ecosystem::Swift => "swift",
    }
}

fn dependency_error_label(reason: DepErrorReason) -> &'static str {
    match reason {
        DepErrorReason::Malformed => "malformed",
        DepErrorReason::UnsupportedVersion => "unsupported_version",
        DepErrorReason::TooLarge => "too_large",
        DepErrorReason::Unreadable => "unreadable",
    }
}

fn dependencies_section(report: &Report) -> String {
    let dependencies = &report.dependencies;
    if dependencies.manifests.is_empty() && dependencies.errors.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "\nDependencies: {} manifests, {} errors\n",
        dependencies.manifests.len(),
        dependencies.summary.errors
    );
    if !dependencies.summary.ecosystems.is_empty() {
        let header = [
            "Ecosystem",
            "Manifests",
            "Declared",
            "Exact",
            "Range",
            "Any",
            "Locked",
            "Unpinned no lock",
            "Locked packages",
            "Duplicates",
        ]
        .map(String::from)
        .to_vec();
        let rows: Vec<Vec<String>> = dependencies
            .summary
            .ecosystems
            .iter()
            .map(|e| {
                vec![
                    ecosystem_label(e.ecosystem).to_string(),
                    e.manifests.to_string(),
                    e.declared.to_string(),
                    e.exact.to_string(),
                    e.range.to_string(),
                    e.any.to_string(),
                    e.locked.to_string(),
                    e.unpinned_without_lock.to_string(),
                    e.locked_packages.to_string(),
                    e.duplicates.to_string(),
                ]
            })
            .collect();
        out.push_str(&table(&header, &rows, &[0]));
    }
    let duplicates: Vec<(&str, &debtscope_core::Duplicate)> = dependencies
        .lockfiles
        .iter()
        .flat_map(|lock| lock.duplicates.iter().map(|d| (lock.path.as_str(), d)))
        .collect();
    if !duplicates.is_empty() {
        let _ = writeln!(
            out,
            "Duplicated packages ({} of {})",
            duplicates.len().min(MAX_LISTED_DEPENDENCIES),
            duplicates.len()
        );
        for (lock, duplicate) in duplicates.iter().take(MAX_LISTED_DEPENDENCIES) {
            let _ = writeln!(
                out,
                "  {} {} ({})",
                printable(&duplicate.name),
                printable(&duplicate.versions.join(", ")),
                printable(lock)
            );
        }
    }
    if !dependencies.errors.is_empty() {
        let _ = writeln!(
            out,
            "Unreadable manifests ({} of {})",
            dependencies.errors.len().min(MAX_LISTED_DEPENDENCIES),
            dependencies.errors.len()
        );
        for error in dependencies.errors.iter().take(MAX_LISTED_DEPENDENCIES) {
            let detail = error
                .detail
                .as_deref()
                .map(|d| format!(": {}", printable(d)))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "  {} ({}{detail})",
                printable(&error.path),
                dependency_error_label(error.reason)
            );
        }
    }
    out
}

fn unavailable_label(reason: UnavailableReason) -> &'static str {
    match reason {
        UnavailableReason::Disabled => "disabled",
        UnavailableReason::NotARepository => "not a git repository",
        UnavailableReason::GitNotFound => "git not found",
        UnavailableReason::RepositoryUnusable => "repository cannot be read",
        UnavailableReason::NoCommits => "no commits",
        UnavailableReason::TimedOut => "timed out",
    }
}

/// Sección de historia. Con la historia desactivada no se escribe nada.
fn history_section(history: &History) -> String {
    match history {
        History::Unavailable {
            reason: UnavailableReason::Disabled,
        } => String::new(),
        History::Unavailable { reason } => {
            format!("\nHistory: unavailable ({})\n", unavailable_label(*reason))
        }
        History::Available(report) => available_history(report),
    }
}

fn day(timestamp: &str) -> &str {
    timestamp.get(..10).unwrap_or(timestamp)
}

fn available_history(history: &HistoryReport) -> String {
    let window_reason = history.window.reason.as_str();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\nHistory: {} .. {} ({window_reason}), half-life {} days",
        day(&history.window.since),
        day(&history.window.until),
        history.window.half_life_days
    );
    let _ = writeln!(
        out,
        "Commits: {} used, {} discarded for touching more than {} files",
        history.commits.used,
        history.commits.discarded_too_large,
        history.commits.max_files_per_commit
    );
    let q = &history.quadrants;
    let _ = writeln!(
        out,
        "Quadrants: {} hotspot, {} active_simple, {} complex_stable, {} stable",
        q.hotspot, q.active_simple, q.complex_stable, q.stable
    );

    out.push_str(&hotspot_table(history));
    out.push_str(&authors_list(history));
    out.push_str(&coupling_list(history));
    out
}

fn hotspot_table(history: &HistoryReport) -> String {
    let rows: Vec<Vec<String>> = history
        .files
        .iter()
        .filter_map(|file| file.hotspot.as_ref().map(|hotspot| (file, hotspot)))
        .take(MAX_LISTED_HISTORY)
        .map(|(file, hotspot)| {
            let complexity = match hotspot.complexity {
                Complexity::Structural(value) => format!("{value} cognitive"),
                Complexity::Approximate(value) => format!("{value} loc"),
            };
            vec![
                printable(&file.path),
                format!("{:.3}", hotspot.score),
                format_churn(file.churn),
                file.commits.to_string(),
                complexity,
                format!("{:.2}", hotspot.churn_percentile),
                format!("{:.2}", hotspot.complexity_percentile),
                hotspot.quadrant.as_str().to_string(),
            ]
        })
        .collect();
    if rows.is_empty() {
        return "\nHotspots: none\n".to_string();
    }
    let header = [
        "File",
        "Score",
        "Churn",
        "Commits",
        "Complexity",
        "Churn pct",
        "Complexity pct",
        "Quadrant",
    ]
    .map(String::from)
    .to_vec();
    format!(
        "\nTop hotspots by score\n{}",
        table(&header, &rows, &[0, 7])
    )
}

/// Texto del repositorio apto para la terminal. Los nombres de archivo y de autor
/// son datos no confiables: un carácter de control (como `ESC`) podría mover el
/// cursor, borrar la pantalla o cambiar el título de la ventana, y los de
/// dirección de texto pueden disfrazar un nombre. Se escriben como `\xNN` o `\u{N}`.
fn printable(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    for c in text.chars() {
        let unsafe_char = c.is_control()
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        if !unsafe_char {
            clean.push(c);
        } else if let Ok(byte) = u8::try_from(c) {
            let _ = write!(clean, "\\x{byte:02x}");
        } else {
            let _ = write!(clean, "\\u{{{:x}}}", c as u32);
        }
    }
    clean
}

/// Churn con una cifra decimal; los valores muy pequeños (cambios de hace años)
/// en notación científica para que no parezcan cero.
fn format_churn(churn: f64) -> String {
    if churn == 0.0 || churn >= 0.1 {
        format!("{churn:.1}")
    } else {
        format!("{churn:.1e}")
    }
}

/// Tabla de texto: las columnas indicadas en `left` van a la izquierda y el
/// resto a la derecha; el ancho sale de los datos.
fn table(header: &[String], rows: &[Vec<String>], left: &[usize]) -> String {
    let widths: Vec<usize> = (0..header.len())
        .map(|column| {
            std::iter::once(header)
                .chain(rows.iter().map(Vec::as_slice))
                .map(|row| row[column].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let rule: Vec<String> = widths.iter().map(|width| "-".repeat(*width)).collect();
    let mut out = String::new();
    for row in std::iter::once(header)
        .chain(std::iter::once(rule.as_slice()))
        .chain(rows.iter().map(Vec::as_slice))
    {
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(column, cell)| {
                if left.contains(&column) {
                    format!("{cell:<width$}", width = widths[column])
                } else {
                    format!("{cell:>width$}", width = widths[column])
                }
            })
            .collect();
        out.push_str(cells.join("  ").trim_end());
        out.push('\n');
    }
    out
}

fn authors_list(history: &HistoryReport) -> String {
    if history.authors.top.is_empty() {
        return "\nAuthors: none\n".to_string();
    }
    let mut out = format!("\nTop authors ({} in total)\n", history.authors.total);
    for author in history.authors.top.iter().take(MAX_LISTED_HISTORY) {
        let _ = writeln!(
            out,
            "  {}: {} commits, {} files",
            printable(&author.name),
            author.commits,
            author.files
        );
    }
    out
}

fn coupling_list(history: &HistoryReport) -> String {
    let crossing: Vec<_> = history
        .coupling
        .pairs
        .iter()
        .filter(|pair| pair.cross_directory)
        .take(MAX_LISTED_HISTORY)
        .collect();
    if crossing.is_empty() {
        return "\nCoupled files in different folders: none\n".to_string();
    }
    let mut out = format!(
        "\nCoupled files in different folders ({} pairs coupled in total)\n",
        history.coupling.pairs_total
    );
    for pair in crossing {
        let _ = writeln!(
            out,
            "  {} <-> {}  degree {:.2} ({} shared commits)",
            printable(&pair.a),
            printable(&pair.b),
            pair.degree,
            pair.shared
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{
        analyzed, coded, empty, marker, parsed, sample, sample_with_dependencies,
        sample_with_history, sample_with_hygiene, sample_with_secrets, skipped, tool,
    };
    use debtscope_core::{MarkerKind, SkipReason, build_report};

    fn render(report: &Report) -> String {
        TerminalReporter.render(report).unwrap()
    }

    #[test]
    fn req_04_the_terminal_report_shows_languages_totals_markers_skipped_and_unrecognized() {
        let expected = "\
debtscope 0.0.0-test

Language    Files  Code  Comments  Blank
----------  -----  ----  --------  -----
Rust            2    15         3      1
JavaScript      1     7         0      2
Markdown        1     0         3      1
----------  -----  ----  --------  -----
Total           4    22         6      4

Markers: 2 TODO, 1 FIXME
Skipped files: 2 (binary: 1, too_large: 1)
  big.rs (too_large)
  bin.rs (binary)
Unrecognized files: 3

Cognitive complexity: 66.7 % of code files analyzed structurally (1 partial)
Most complex functions
Value  Location          Function
-----  ----------------  --------
    5  src/main.rs:12    parse
    3  src/util/io.rs:4  read
    2  src/main.rs:30    run
";
        assert_eq!(render(&sample()), expected);
    }

    #[test]
    fn req_04_an_empty_report_says_so_and_reports_zero_everything_else() {
        let expected = "\
debtscope 0.0.0-test

No analyzable files found.

Markers: none
Skipped files: none
Unrecognized files: 0
";
        assert_eq!(render(&empty()), expected);
    }

    #[test]
    fn req_04_markers_are_counted_by_kind_and_zero_kinds_are_left_out() {
        let report = build_report(
            vec![analyzed(
                "a.rs",
                "Rust",
                (1, 0, 0),
                vec![
                    marker(1, MarkerKind::Hack, "HACK"),
                    marker(2, MarkerKind::Hack, "HACK"),
                    marker(3, MarkerKind::Fixme, "FIXME"),
                ],
            )],
            tool(),
        );
        assert!(render(&report).contains("\nMarkers: 1 FIXME, 2 HACK\n"));
    }

    #[test]
    fn req_04_skipped_files_are_grouped_by_reason_and_the_list_is_truncated() {
        let mut outcomes = vec![analyzed("ok.rs", "Rust", (1, 0, 0), Vec::new())];
        for index in 1..=12 {
            let reason = if index % 3 == 0 {
                SkipReason::NotUtf8
            } else {
                SkipReason::Unreadable
            };
            outcomes.push(skipped(&format!("f{index:02}.rs"), reason));
        }
        let text = render(&build_report(outcomes, tool()));

        assert!(
            text.contains("\nSkipped files: 12 (not_utf8: 4, unreadable: 8)\n"),
            "{text}"
        );
        assert!(text.contains("\n  f01.rs (unreadable)\n"));
        assert!(text.contains("\n  f10.rs (unreadable)\n"));
        assert!(!text.contains("f11.rs"));
        assert!(text.contains("\n  ... and 2 more\n"));
        assert_eq!(
            text.matches(" (unreadable)\n").count() + text.matches(" (not_utf8)\n").count(),
            10
        );
    }

    #[test]
    fn req_04_columns_stay_aligned_with_long_names_and_big_numbers() {
        let report = build_report(
            vec![
                analyzed("a.ts", "TypeScript", (123_456_789, 5, 0), Vec::new()),
                analyzed("b.py", "Python", (7, 1_234_567, 99), Vec::new()),
            ],
            tool(),
        );
        let text = render(&report);
        let table: Vec<&str> = text
            .lines()
            .skip_while(|line| !line.starts_with("Language"))
            .take_while(|line| !line.is_empty())
            .collect();
        assert_eq!(table.len(), 6);
        let widths: Vec<usize> = table.iter().map(|line| line.chars().count()).collect();
        assert!(widths.iter().all(|width| *width == widths[0]), "{table:#?}");
    }

    #[test]
    fn req_04_the_output_has_no_colors_no_trailing_spaces_and_one_final_newline() {
        for report in [sample(), empty()] {
            let text = render(&report);
            assert!(!text.contains('\u{1b}'));
            assert!(text.ends_with('\n') && !text.ends_with("\n\n"));
            for line in text.lines() {
                assert_eq!(line, line.trim_end(), "espacios al final: {line:?}");
            }
        }
    }

    #[test]
    fn req_04_languages_keep_the_order_of_the_report() {
        let report = build_report(
            vec![
                analyzed("a.py", "Python", (1, 0, 0), Vec::new()),
                analyzed("b.rs", "Rust", (9, 0, 0), Vec::new()),
            ],
            tool(),
        );
        let text = render(&report);
        assert!(text.find("Rust").unwrap() < text.find("Python").unwrap());
    }

    fn history_of(report: &Report) -> &HistoryReport {
        match &report.history {
            History::Available(history) => history,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn req_13_the_terminal_report_with_dependencies_matches_the_reference_snapshot() {
        let text = render(&sample_with_dependencies());
        assert!(!text.contains('\u{1b}'), "{text}");
        insta::assert_snapshot!(text);
    }

    #[test]
    fn req_16_the_terminal_report_with_hygiene_matches_the_reference_snapshot() {
        let text = render(&sample_with_hygiene());
        assert!(!text.contains('\u{1b}'), "{text}");
        insta::assert_snapshot!(text);
    }

    #[test]
    fn req_16_the_terminal_has_no_hygiene_section_before_the_checks_are_evaluated() {
        assert!(!render(&sample()).contains("Hygiene"));
    }

    #[test]
    fn req_15_the_terminal_report_with_secrets_matches_the_reference_snapshot() {
        let text = render(&sample_with_secrets());
        assert!(!text.contains('\u{1b}'), "{text}");
        insta::assert_snapshot!(text);
    }

    #[test]
    fn req_15_the_terminal_has_no_secrets_section_before_any_file_is_scanned() {
        assert!(!render(&sample()).contains("Secrets"));
    }

    #[test]
    fn req_15_a_clean_scan_says_how_many_files_it_looked_at() {
        use debtscope_core::SecretReport;
        let mut report = sample();
        report.secrets = SecretReport::new(Vec::new(), 0, 7);
        let text = render(&report);
        assert!(
            text.contains(
                "Secrets: 0 found (0 high, 0 medium, 0 low), 0 suppressed, 7 files scanned\n"
            ),
            "{text}"
        );
        assert!(!text.contains("Confidence"));
    }

    #[test]
    fn req_15_the_terminal_lists_at_most_twenty_findings() {
        use debtscope_core::{Confidence, Masked, SecretFinding, SecretReport};
        let findings = (1..=25)
            .map(|line| SecretFinding {
                rule: "npm_token",
                confidence: Confidence::High,
                path: "a.env".to_string(),
                line,
                masked: Masked::with_prefix("npm_", 40).unwrap(),
            })
            .collect();
        let mut report = sample();
        report.secrets = SecretReport::new(findings, 0, 1);
        let text = render(&report);
        assert!(text.contains("First 20 of 25"), "{text}");
        assert!(
            text.contains("a.env:20") && !text.contains("a.env:21"),
            "{text}"
        );
    }

    #[test]
    fn req_13_the_terminal_has_no_dependencies_section_without_manifests() {
        assert!(!render(&sample()).contains("Dependencies"));
    }

    #[test]
    fn req_13_the_terminal_lists_at_most_twenty_duplicates_and_errors() {
        use debtscope_core::{
            DepError, DepErrorReason, DependencyReport, Duplicate, Ecosystem, Lockfile,
        };
        let duplicates = (0..25)
            .map(|i| Duplicate {
                name: format!("pkg{i:02}"),
                versions: vec!["1.0.0".to_string(), "2.0.0".to_string()],
            })
            .collect();
        let errors = (0..25)
            .map(|i| DepError {
                path: format!("m{i:02}/package.json"),
                reason: DepErrorReason::TooLarge,
                detail: None,
            })
            .collect();
        let mut report = sample();
        report.dependencies = DependencyReport::new(
            Vec::new(),
            vec![Lockfile {
                path: "Cargo.lock".to_string(),
                ecosystem: Ecosystem::Rust,
                packages: 50,
                duplicates,
            }],
            errors,
        );
        let text = render(&report);
        assert!(text.contains("Duplicated packages (20 of 25)"), "{text}");
        assert!(
            text.contains("pkg19 ") && !text.contains("pkg20 "),
            "{text}"
        );
        assert!(text.contains("Unreadable manifests (20 of 25)"), "{text}");
        assert!(text.contains("m19/package.json") && !text.contains("m20/package.json"));
    }

    #[test]
    fn req_06_the_terminal_report_with_history_matches_the_reference_snapshot() {
        insta::assert_snapshot!(render(&sample_with_history()));
    }

    #[test]
    fn req_06_history_that_is_disabled_adds_nothing_and_any_other_reason_is_explained() {
        let mut report = sample();
        let base = render(&report);
        assert!(!base.contains("History"));

        for (reason, label) in [
            (UnavailableReason::NotARepository, "not a git repository"),
            (UnavailableReason::GitNotFound, "git not found"),
            (
                UnavailableReason::RepositoryUnusable,
                "repository cannot be read",
            ),
            (UnavailableReason::NoCommits, "no commits"),
            (UnavailableReason::TimedOut, "timed out"),
        ] {
            report.history = History::Unavailable { reason };
            let text = render(&report);
            assert!(text.starts_with(&base), "{reason:?}");
            assert_eq!(
                &text[base.len()..],
                format!("\nHistory: unavailable ({label})\n")
            );
        }
    }

    #[test]
    fn req_06_the_window_commits_and_quadrants_are_shown_with_their_reason() {
        let text = render(&sample_with_history());
        assert!(
            text.contains(
                "\nHistory: 2026-07-19 .. 2027-01-15 (whole_history), half-life 90 days\n"
            )
        );
        assert!(text.contains("\nCommits: 12 used, 0 discarded for touching more than 50 files\n"));
        assert!(
            text.contains("\nQuadrants: 1 hotspot, 0 active_simple, 0 complex_stable, 2 stable\n")
        );
    }

    #[test]
    fn req_07_only_the_ten_best_hotspots_are_listed_and_files_without_hotspot_are_skipped() {
        let mut report = sample_with_history();
        let template = history_of(&report).files[0].clone();
        let mut many = Vec::new();
        for index in 0..14 {
            let mut file = template.clone();
            file.path = format!("f{index:02}.rs");
            many.push(file);
        }
        let mut plain = template;
        plain.path = "plain.md".to_string();
        plain.hotspot = None;
        many.insert(0, plain);
        if let History::Available(history) = &mut report.history {
            history.files = many;
        }
        let text = render(&report);
        assert_eq!(text.matches(" cognitive  ").count(), 10);
        assert!(text.contains("f09.rs") && !text.contains("f10.rs") && !text.contains("plain.md"));
    }

    #[test]
    fn req_09_pairs_in_the_same_folder_are_not_listed_and_the_section_says_so() {
        let mut report = sample_with_history();
        if let History::Available(history) = &mut report.history {
            history.coupling.pairs[0].cross_directory = false;
        }
        assert!(render(&report).contains("\nCoupled files in different folders: none\n"));
    }

    #[test]
    fn req_07_a_history_without_hotspots_or_authors_says_none() {
        let mut report = sample_with_history();
        if let History::Available(history) = &mut report.history {
            history.files.clear();
            history.authors.top.clear();
            history.coupling.pairs.clear();
        }
        let text = render(&report);
        assert!(text.contains("\nHotspots: none\n") && text.contains("\nAuthors: none\n"));
    }

    #[test]
    fn req_07_tiny_churn_is_not_shown_as_zero() {
        assert_eq!(format_churn(0.0), "0.0");
        assert_eq!(format_churn(42.0), "42.0");
        assert_eq!(format_churn(0.1), "0.1");
        assert_eq!(format_churn(0.000_234), "2.3e-4");
        assert_eq!(format_churn(6.4e-13), "6.4e-13");
    }

    #[test]
    fn rnf_04_control_and_direction_characters_from_the_repository_are_escaped() {
        assert_eq!(printable("plain/ünï.rs"), "plain/ünï.rs");
        assert_eq!(printable("a\u{1b}[31mb"), "a\\x1b[31mb");
        assert_eq!(printable("t\tn\nr\r"), "t\\x09n\\x0ar\\x0d");
        assert_eq!(printable("\u{7f}\u{9b}"), "\\x7f\\x9b");
        assert_eq!(printable("a\u{202e}b"), "a\\u{202e}b");
        assert_eq!(printable("\u{200e}\u{2066}"), "\\u{200e}\\u{2066}");
    }

    #[test]
    fn rnf_04_hostile_names_never_reach_the_terminal_raw() {
        let mut report = sample_with_history();
        report.skipped.push(debtscope_core::SkippedFile {
            path: "bad\u{1b}]0;title\u{7}.rs".to_string(),
            reason: SkipReason::Binary,
        });
        if let History::Available(history) = &mut report.history {
            history.files[0].path = "src\u{1b}[2Jmain.rs".to_string();
            history.authors.top[0].name = "Eve\u{1b}[31m".to_string();
            history.coupling.pairs[0].a = "x\u{202e}y".to_string();
        }
        let text = render(&report);
        assert!(
            !text.chars().any(|c| c.is_control() && c != '\n'),
            "{text:?}"
        );
        assert!(text.contains("src\\x1b[2Jmain.rs") && text.contains("Eve\\x1b[31m"));
        assert!(text.contains("bad\\x1b]0;title\\x07.rs"));
    }

    #[test]
    fn req_11_the_terminal_shows_the_structural_percentage_partial_files_and_top_functions() {
        let text = render(&sample());
        let expected = "\
Cognitive complexity: 66.7 % of code files analyzed structurally (1 partial)
Most complex functions
Value  Location          Function
-----  ----------------  --------
    5  src/main.rs:12    parse
    3  src/util/io.rs:4  read
    2  src/main.rs:30    run
";
        assert!(text.contains(expected), "{text}");
        // La sección va tras los no reconocidos y separada por una línea en blanco.
        assert!(
            text.contains("Unrecognized files: 3\n\nCognitive complexity:"),
            "{text}"
        );
    }

    #[test]
    fn req_11_without_code_files_the_section_is_left_out() {
        assert!(!render(&empty()).contains("Cognitive"));
        let docs = build_report(
            vec![analyzed("README.md", "Markdown", (0, 3, 1), Vec::new())],
            tool(),
        );
        assert!(!render(&docs).contains("Cognitive"));
    }

    #[test]
    fn req_11_the_section_is_shown_whenever_there_is_at_least_one_code_file() {
        use debtscope_core::{ApproxReason, Structure};
        let structural =
            |path: &str| coded(path, "Rust", (1, 0, 0), Vec::new(), parsed(&[], false));
        let approximate = |path: &str| {
            coded(
                path,
                "Shell",
                (1, 0, 0),
                Vec::new(),
                Structure::Unavailable(ApproxReason::NoGrammar),
            )
        };
        for (files, expected) in [
            (vec![structural("a.rs"), approximate("b.sh")], "50.0 %"),
            (vec![approximate("b.sh")], "0.0 %"),
            (vec![structural("a.rs")], "100.0 %"),
        ] {
            let text = render(&build_report(files, tool()));
            assert!(
                text.contains(&format!("Cognitive complexity: {expected} ")),
                "{text}"
            );
        }
    }

    #[test]
    fn req_11_files_without_complex_functions_say_none() {
        let flat = build_report(
            vec![coded(
                "a.rs",
                "Rust",
                (3, 0, 0),
                Vec::new(),
                parsed(&[("f", 1, 0)], false),
            )],
            tool(),
        );
        let text = render(&flat);
        assert!(
            text.contains("Cognitive complexity: 100.0 % of code files analyzed structurally (0 partial)\nMost complex functions: none\n"),
            "{text}"
        );
    }

    #[test]
    fn req_11_only_the_ten_most_complex_functions_are_listed() {
        let functions: Vec<(String, u32, u64)> = (1..=15)
            .map(|i| (format!("f{i}"), i, 100 - u64::from(i)))
            .collect();
        let borrowed: Vec<(&str, u32, u64)> = functions
            .iter()
            .map(|(n, l, v)| (n.as_str(), *l, *v))
            .collect();
        let report = build_report(
            vec![coded(
                "a.rs",
                "Rust",
                (3, 0, 0),
                Vec::new(),
                parsed(&borrowed, false),
            )],
            tool(),
        );
        assert_eq!(report.top_functions.len(), 15);
        let text = render(&report);
        let listed = text.lines().filter(|l| l.contains("a.rs:")).count();
        assert_eq!(listed, MAX_LISTED_FUNCTIONS);
        assert_eq!(MAX_LISTED_FUNCTIONS, 10);
        assert!(text.contains("a.rs:10") && !text.contains("a.rs:11"));
    }

    #[test]
    fn req_11_function_and_file_names_are_escaped() {
        let report = build_report(
            vec![coded(
                "src\u{1b}[2J.rs",
                "Rust",
                (3, 0, 0),
                Vec::new(),
                parsed(&[("evil\u{1b}]0;t\u{7}", 1, 4)], false),
            )],
            tool(),
        );
        let text = render(&report);
        assert!(!text.contains('\u{1b}') && !text.contains('\u{7}'));
        assert!(
            text.contains("src\\x1b[2J.rs:1") && text.contains("evil\\x1b]0;t\\x07"),
            "{text}"
        );
    }

    #[test]
    fn req_11_the_section_has_no_trailing_spaces() {
        let text = render(&sample());
        assert!(text.lines().all(|line| line == line.trim_end()));
    }

    #[test]
    fn req_04_the_history_section_has_no_escape_sequences_and_no_emails() {
        let text = render(&sample_with_history());
        assert!(!text.contains('\u{1b}') && !text.contains('@'));
    }

    #[test]
    fn req_06_the_labels_match_the_names_used_in_the_json() {
        use debtscope_core::{Quadrant, WindowReason};
        for quadrant in [
            Quadrant::Hotspot,
            Quadrant::ActiveSimple,
            Quadrant::ComplexStable,
            Quadrant::Stable,
        ] {
            assert_eq!(serde_json::to_value(quadrant).unwrap(), quadrant.as_str());
        }
        for reason in [
            WindowReason::Last12Months,
            WindowReason::ExtendedToMinCommits,
            WindowReason::WholeHistory,
            WindowReason::CappedAtMaxCommits,
            WindowReason::UserRange,
        ] {
            assert_eq!(serde_json::to_value(reason).unwrap(), reason.as_str());
        }
    }
}
