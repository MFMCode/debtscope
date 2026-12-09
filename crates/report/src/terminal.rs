//! Presentación en texto plano para la terminal.
//!
//! Sin colores ni secuencias de escape, y sin depender del ancho de la
//! terminal: las columnas se alinean según los datos.

use std::fmt::Write;

use debtscope_core::{MarkerKind, Report, ReportError, Reporter, SkipReason};

/// Número máximo de archivos omitidos que se listan.
pub const MAX_LISTED_SKIPPED: usize = 10;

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
        let _ = writeln!(out, "  {} ({})", file.path, reason_label(file.reason));
    }
    let hidden = report.skipped.len().saturating_sub(MAX_LISTED_SKIPPED);
    if hidden > 0 {
        let _ = writeln!(out, "  ... and {hidden} more");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{analyzed, empty, marker, sample, skipped, tool};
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
}
