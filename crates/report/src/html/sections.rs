//! Las secciones del informe. Todo texto que viene del JSON pasa por `text()` (que llama a
//! `escape`); lo único que se escribe sin escapar son las constantes de este archivo y los
//! números formateados aquí.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::escape::escape;
use super::svg;
use super::view::{Counted, Dependencies, History, HistoryView, Hygiene, Secrets, Summary, View};

/// Los identificadores de sección, en orden y constantes.
pub const SECTIONS: [(&str, &str); 9] = [
    ("summary", "Summary"),
    ("composition", "Composition"),
    ("hotspots", "Hotspots"),
    ("authors", "Authors"),
    ("coupling", "Coupling"),
    ("complexity", "Complexity"),
    ("dependencies", "Dependencies"),
    ("secrets", "Secrets"),
    ("hygiene", "Hygiene"),
];

/// Filas visibles de una tabla larga, y máximo de las que se pueden desplegar.
pub const TOP_ROWS: usize = 20;
pub const MAX_ROWS: usize = 200;

pub fn render(view: &View, section: &str) -> String {
    let body = match section {
        "summary" => summary(view),
        "composition" => composition(view),
        "hotspots" => hotspots(view),
        "authors" => authors(view),
        "coupling" => coupling(view),
        "complexity" => complexity(view),
        "dependencies" => dependencies(&view.dependencies),
        "secrets" => secrets(&view.secrets),
        _ => hygiene(&view.hygiene),
    };
    let title = SECTIONS
        .iter()
        .find(|(id, _)| *id == section)
        .map_or("Hygiene", |(_, title)| title);
    format!("<section id=\"{section}\"><h2>{title}</h2>{body}</section>")
}

/// Un recuadro que se desplaza en horizontal cuando su contenido no cabe; se llega a él con
/// el teclado (`tabindex`) y tiene nombre para los lectores de pantalla.
fn scroll_region(label: &str, content: &str) -> String {
    format!(
        "<div class=\"scroll\" role=\"region\" aria-label=\"{}\" tabindex=\"0\">{content}</div>",
        escape(label)
    )
}

fn text(value: &str) -> String {
    escape(value).into_owned()
}

fn path(value: &str) -> String {
    format!("<span class=\"path\">{}</span>", escape(value))
}

fn number(value: u64) -> String {
    value.to_string()
}

fn card(label: &str, value: &str) -> String {
    format!("<div class=\"card\"><b>{value}</b>{label}</div>")
}

fn paragraph(class: &str, content: &str) -> String {
    format!("<p class=\"{class}\">{content}</p>")
}

/// Un porcentaje con su barra; el valor siempre aparece también como número.
fn bar(percent: f64) -> String {
    let clamped = if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("<span class=\"bar\"><span style=\"width:{clamped:.1}%\"></span></span>{clamped:.1}%")
}

fn share(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 * 100.0 / whole as f64
    }
}

struct Column {
    header: &'static str,
    numeric: bool,
}

const fn col(header: &'static str) -> Column {
    Column {
        header,
        numeric: false,
    }
}

const fn num(header: &'static str) -> Column {
    Column {
        header,
        numeric: true,
    }
}

/// Una tabla con título; las celdas ya vienen en HTML seguro.
fn table(caption: &str, columns: &[Column], rows: &[Vec<String>]) -> String {
    let mut out = format!(
        "<div class=\"scroll\" role=\"region\" aria-label=\"{}\" tabindex=\"0\"><table><caption>{caption}</caption><thead><tr>",
        escape(caption)
    );
    for c in columns {
        let class = if c.numeric { " class=\"num\"" } else { "" };
        let _ = write!(out, "<th scope=\"col\"{class}>{}</th>", c.header);
    }
    out.push_str("</tr></thead><tbody>");
    for row in rows {
        out.push_str("<tr>");
        for (c, cell) in columns.iter().zip(row) {
            let class = if c.numeric { " class=\"num\"" } else { "" };
            let _ = write!(out, "<td{class}>{cell}</td>");
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table></div>");
    out
}

/// Las `TOP_ROWS` primeras filas en la tabla y hasta `MAX_ROWS` en total en un `<details>`.
fn limited_table(caption: &str, columns: &[Column], rows: &[Vec<String>]) -> String {
    let top = &rows[..rows.len().min(TOP_ROWS)];
    let mut out = table(caption, columns, top);
    if rows.len() > TOP_ROWS {
        let shown = rows.len().min(MAX_ROWS);
        let _ = write!(
            out,
            "<details><summary>Show {shown} of {} rows</summary>{}</details>",
            rows.len(),
            table(caption, columns, &rows[..shown])
        );
    }
    out
}

fn summary(view: &View) -> String {
    let Summary {
        files,
        skipped_files,
        unrecognized_files,
        code,
        comments,
        blank,
        complexity,
    } = &view.summary;
    let mut out = String::from("<div class=\"cards\">");
    out.push_str(&card("files", &number(*files)));
    out.push_str(&card("lines of code", &number(*code)));
    out.push_str(&card("comment lines", &number(*comments)));
    out.push_str(&card("blank lines", &number(*blank)));
    out.push_str(&card("skipped files", &number(*skipped_files)));
    out.push_str(&card("unrecognized files", &number(*unrecognized_files)));
    out.push_str("</div>");
    let _ = write!(
        out,
        "<p>Complexity: {} files measured structurally, {} approximately ({:.1}% structural); {} partial.</p>",
        complexity.structural_files,
        complexity.approximate_files,
        complexity.structural_percent,
        complexity.partial_files
    );
    match &view.history {
        History::Available(h) => {
            let _ = write!(
                out,
                "<p>History window: {} to {} ({}). {} commits used, {} discarded as too large (more than {} files).</p>",
                text(&h.window.since),
                text(&h.window.until),
                text(&h.window.reason),
                h.commits.used,
                h.commits.discarded_too_large,
                h.commits.max_files_per_commit
            );
        }
        History::Unavailable { reason } => {
            out.push_str(&paragraph(
                "muted",
                &format!("History not available: {}.", text(reason)),
            ));
        }
    }
    let _ = write!(
        out,
        "<ul><li><a href=\"#secrets\">Secrets</a>: {} findings ({} high confidence), values masked.</li>\
<li><a href=\"#hygiene\">Hygiene</a>: {} of {} points ({:.0}%).</li></ul>",
        view.secrets.total,
        view.secrets.high,
        view.hygiene.earned,
        view.hygiene.possible,
        view.hygiene.percent
    );
    if !view.skipped.is_empty() {
        let rows: Vec<Vec<String>> = view
            .skipped
            .iter()
            .map(|s| vec![path(&s.path), text(&s.reason)])
            .collect();
        out.push_str(&details(
            "Skipped files",
            &limited_table("Skipped files", &[col("File"), col("Reason")], &rows),
        ));
    }
    out
}

fn details(summary: &str, inner: &str) -> String {
    format!("<details><summary>{summary}</summary>{inner}</details>")
}

fn counted_table(caption: &str, first: &'static str, items: &[Counted], total_code: u64) -> String {
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|c| {
            vec![
                text(&c.name),
                number(c.files),
                number(c.code),
                number(c.comments),
                number(c.blank),
                bar(share(c.code, total_code)),
            ]
        })
        .collect();
    limited_table(
        caption,
        &[
            col(first),
            num("Files"),
            num("Code"),
            num("Comments"),
            num("Blank"),
            col("Share of code"),
        ],
        &rows,
    )
}

fn composition(view: &View) -> String {
    let mut out = String::new();
    let total = view.summary.code;
    out.push_str(&counted_table(
        "Languages",
        "Language",
        &view.languages,
        total,
    ));
    out.push_str(&counted_table(
        "Directories",
        "Directory",
        &view.directories,
        total,
    ));
    out
}

fn history_unavailable(reason: &str) -> String {
    paragraph(
        "muted",
        &format!("Not available without git history: {}.", text(reason)),
    )
}

fn hotspots(view: &View) -> String {
    let mut out = String::new();
    out.push_str(&scroll_region("Treemap of the code", &svg::treemap(view)));
    out.push_str(&svg::legend());
    out.push_str(&paragraph(
        "muted",
        "Area is lines of code. Quadrants need git history; without it all cells are grey.",
    ));
    let History::Available(h) = &view.history else {
        out.push_str(&history_unavailable(unavailable_reason(&view.history)));
        return out;
    };
    out.push_str(&quadrant_table(h));
    let mut ranked: Vec<_> = h
        .files
        .iter()
        .filter_map(|f| f.hotspot.as_ref().map(|hs| (f, hs)))
        .collect();
    ranked.sort_by(|a, b| {
        b.1.score
            .total_cmp(&a.1.score)
            .then_with(|| a.0.path.cmp(&b.0.path))
    });
    let rows: Vec<Vec<String>> = ranked
        .iter()
        .map(|(f, hs)| {
            let style = super::style::quadrant(&hs.quadrant);
            vec![
                path(&f.path),
                format!("<b>{}</b> {}", style.letter, text(&hs.quadrant)),
                format!("{:.2}", hs.score),
                number(f.commits),
                format!("{:.0}", f.churn),
                format!(
                    "{} {}",
                    number(hs.complexity_value),
                    text(&hs.complexity_kind)
                ),
                f.authors.as_ref().map_or_else(
                    || "-".to_string(),
                    |a| format!("{} ({:.0}%)", text(&a.top), a.top_share * 100.0),
                ),
                f.authors
                    .as_ref()
                    .map_or_else(|| "-".to_string(), |a| number(a.bus_factor)),
                text(&hs.reason),
            ]
        })
        .collect();
    out.push_str(&limited_table(
        "Files by hotspot score",
        &[
            col("File"),
            col("Quadrant"),
            num("Score"),
            num("Commits"),
            num("Churn"),
            num("Complexity"),
            col("Main author"),
            num("Bus factor"),
            col("Reason"),
        ],
        &rows,
    ));
    out
}

fn unavailable_reason(history: &History) -> &str {
    match history {
        History::Unavailable { reason } => reason,
        History::Available(_) => "",
    }
}

fn quadrant_table(h: &HistoryView) -> String {
    let rows = vec![
        vec!["<b>H</b> Hotspot".to_string(), number(h.quadrants.hotspot)],
        vec![
            "<b>A</b> Active, simple".to_string(),
            number(h.quadrants.active_simple),
        ],
        vec![
            "<b>C</b> Complex, stable".to_string(),
            number(h.quadrants.complex_stable),
        ],
        vec!["<b>S</b> Stable".to_string(), number(h.quadrants.stable)],
    ];
    table(
        "Files per quadrant",
        &[col("Quadrant"), num("Files")],
        &rows,
    )
}

fn authors(view: &View) -> String {
    let History::Available(h) = &view.history else {
        return history_unavailable(unavailable_reason(&view.history));
    };
    let rows: Vec<Vec<String>> = h
        .authors
        .iter()
        .map(|a| vec![text(&a.name), number(a.commits), number(a.files)])
        .collect();
    let mut out = paragraph(
        "muted",
        &format!("{} authors in the window.", h.authors_total),
    );
    out.push_str(&limited_table(
        "Authors",
        &[col("Author"), num("Commits"), num("Files")],
        &rows,
    ));
    let mut files: Vec<_> = h
        .files
        .iter()
        .filter_map(|f| Some((f, f.authors.as_ref().filter(|a| a.bus_factor <= 1)?)))
        .collect();
    files.sort_by(|(a, _), (b, _)| b.commits.cmp(&a.commits).then_with(|| a.path.cmp(&b.path)));
    let rows: Vec<Vec<String>> = files
        .iter()
        .map(|(f, a)| {
            vec![
                path(&f.path),
                text(&a.top),
                format!("{:.0}%", a.top_share * 100.0),
                number(f.commits),
            ]
        })
        .collect();
    out.push_str(&limited_table(
        "Files with bus factor 1",
        &[
            col("File"),
            col("Main author"),
            num("Share"),
            num("Commits"),
        ],
        &rows,
    ));
    out
}

fn coupling(view: &View) -> String {
    let History::Available(h) = &view.history else {
        return history_unavailable(unavailable_reason(&view.history));
    };
    let rows: Vec<Vec<String>> = h
        .pairs
        .iter()
        .map(|p| {
            vec![
                path(&p.a),
                path(&p.b),
                number(p.shared),
                format!("{:.2}", p.degree),
                if p.cross_directory { "yes" } else { "no" }.to_string(),
            ]
        })
        .collect();
    let mut out = paragraph(
        "muted",
        &format!("{} pairs of files change together.", h.pairs_total),
    );
    out.push_str(&limited_table(
        "Files that change together",
        &[
            col("File A"),
            col("File B"),
            num("Shared commits"),
            num("Degree"),
            col("Across directories"),
        ],
        &rows,
    ));
    out
}

fn complexity(view: &View) -> String {
    let rows: Vec<Vec<String>> = view
        .top_functions
        .iter()
        .map(|f| {
            vec![
                text(&f.name),
                path(&f.path),
                number(f.line),
                number(f.value),
                f.lines.map_or_else(|| "-".to_string(), number),
                number(f.max_nesting),
            ]
        })
        .collect();
    let mut out = limited_table(
        "Most complex functions",
        &[
            col("Function"),
            col("File"),
            num("Line"),
            num("Complexity"),
            num("Lines"),
            num("Nesting"),
        ],
        &rows,
    );
    let mut files: Vec<_> = view
        .files
        .iter()
        .filter(|f| f.complexity.is_some())
        .collect();
    files.sort_by(|a, b| {
        let value = |f: &&super::view::FileRow| f.complexity.as_ref().map_or(0, |c| c.1);
        value(b).cmp(&value(a)).then_with(|| a.path.cmp(&b.path))
    });
    let rows: Vec<Vec<String>> = files
        .iter()
        .filter_map(|f| {
            let (kind, value) = f.complexity.as_ref()?;
            Some(vec![
                path(&f.path),
                text(&f.language),
                number(*value),
                text(kind),
                number(f.code),
            ])
        })
        .collect();
    out.push_str(&limited_table(
        "Files by complexity",
        &[
            col("File"),
            col("Language"),
            num("Complexity"),
            col("Kind"),
            num("Code"),
        ],
        &rows,
    ));
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for m in &view.markers {
        *counts.entry(m.kind.as_str()).or_default() += 1;
    }
    if !counts.is_empty() {
        let rows: Vec<Vec<String>> = counts
            .iter()
            .map(|(kind, n)| vec![text(kind), number(*n)])
            .collect();
        out.push_str(&limited_table(
            "Markers",
            &[col("Marker"), num("Count")],
            &rows,
        ));
    }
    out
}

fn dependencies(d: &Dependencies) -> String {
    if d.manifests.is_empty() && d.lockfiles.is_empty() && d.errors.is_empty() {
        return paragraph("muted", "No dependency manifests found.");
    }
    let rows: Vec<Vec<String>> = d
        .ecosystems
        .iter()
        .map(|e| {
            vec![
                text(&e.ecosystem),
                number(e.manifests),
                number(e.declared),
                number(e.exact),
                number(e.range),
                number(e.any),
                number(e.locked),
                number(e.unpinned_without_lock),
                number(e.locked_packages),
                number(e.duplicates),
            ]
        })
        .collect();
    let mut out = table(
        "Dependencies by ecosystem",
        &[
            col("Ecosystem"),
            num("Manifests"),
            num("Declared"),
            num("Exact"),
            num("Range"),
            num("Any"),
            num("Locked"),
            num("Unpinned, no lock"),
            num("Locked packages"),
            num("Duplicates"),
        ],
        &rows,
    );
    let rows: Vec<Vec<String>> = d
        .lockfiles
        .iter()
        .flat_map(|l| {
            l.duplicates.iter().map(move |dup| {
                vec![
                    path(&l.path),
                    text(&dup.name),
                    text(&dup.versions.join(", ")),
                ]
            })
        })
        .collect();
    if !rows.is_empty() {
        out.push_str(&limited_table(
            "Duplicated packages",
            &[col("Lockfile"), col("Package"), col("Versions")],
            &rows,
        ));
    }
    let rows: Vec<Vec<String>> = d
        .manifests
        .iter()
        .flat_map(|m| {
            m.declared
                .iter()
                .filter(|dep| {
                    matches!(dep.pin.as_deref(), Some("range" | "any")) && dep.resolved.is_none()
                })
                .map(move |dep| {
                    vec![
                        path(&m.path),
                        text(&dep.name),
                        text(&dep.kind),
                        text(dep.requirement.as_deref().unwrap_or("-")),
                        text(dep.resolved.as_deref().unwrap_or("-")),
                        text(&dep.source),
                        text(dep.pin.as_deref().unwrap_or("-")),
                    ]
                })
        })
        .collect();
    if !rows.is_empty() {
        out.push_str(&details(
            "Unpinned dependencies",
            &limited_table(
                "Dependencies with a range or any version and no resolved version",
                &[
                    col("Manifest"),
                    col("Name"),
                    col("Kind"),
                    col("Requirement"),
                    col("Resolved"),
                    col("Source"),
                    col("Pin"),
                ],
                &rows,
            ),
        ));
    }
    if !d.errors.is_empty() {
        let rows: Vec<Vec<String>> = d
            .errors
            .iter()
            .map(|e| {
                vec![
                    path(&e.path),
                    text(&e.reason),
                    text(e.detail.as_deref().unwrap_or("-")),
                ]
            })
            .collect();
        out.push_str(&limited_table(
            "Files that could not be read",
            &[col("File"), col("Reason"), col("Detail")],
            &rows,
        ));
    }
    out
}

fn secrets(s: &Secrets) -> String {
    let mut out = paragraph(
        "",
        &format!(
            "{} findings in {} files scanned: {} high, {} medium, {} low confidence; {} suppressed. Values are masked.",
            s.total, s.files_scanned, s.high, s.medium, s.low, s.suppressed
        ),
    );
    let rows: Vec<Vec<String>> = s
        .findings
        .iter()
        .map(|f| {
            vec![
                text(&f.confidence),
                text(&f.rule),
                path(&f.path),
                number(f.line),
                format!("<code>{}</code>", text(&f.masked)),
            ]
        })
        .collect();
    if !rows.is_empty() {
        out.push_str(&limited_table(
            "Findings",
            &[
                col("Confidence"),
                col("Rule"),
                col("File"),
                num("Line"),
                col("Masked value"),
            ],
            &rows,
        ));
    }
    out
}

fn hygiene(h: &Hygiene) -> String {
    let mut out = paragraph(
        "",
        &format!(
            "{} of {} points ({}).",
            h.earned,
            h.possible,
            bar(h.percent)
        ),
    );
    let rows: Vec<Vec<String>> = h
        .checks
        .iter()
        .map(|c| {
            let (class, label) = match c.status.as_str() {
                "pass" => ("pass", "PASS"),
                "fail" => ("fail", "FAIL"),
                _ => ("na", "N/A"),
            };
            vec![
                text(&c.id),
                format!("<span class=\"status {class}\">{label}</span>"),
                text(&c.detail),
            ]
        })
        .collect();
    out.push_str(&table(
        "Repository hygiene checks",
        &[col("Check"), col("Status"), col("Detail")],
        &rows,
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<Vec<String>> {
        (0..n).map(|i| vec![i.to_string()]).collect()
    }

    #[test]
    fn req_17_a_table_of_exactly_20_rows_has_no_details_and_21_has() {
        let columns = [num("N")];
        let exact = limited_table("t", &columns, &rows(TOP_ROWS));
        assert!(!exact.contains("<details>") && exact.matches("<tr>").count() == TOP_ROWS + 1);
        let more = limited_table("t", &columns, &rows(TOP_ROWS + 1));
        assert!(more.contains("Show 21 of 21 rows"));
        let top = more.split("<details>").next().unwrap();
        assert_eq!(top.matches("<tr>").count(), TOP_ROWS + 1);
    }

    #[test]
    fn req_17_a_table_of_exactly_200_rows_shows_all_and_201_is_cut() {
        let columns = [num("N")];
        assert!(limited_table("t", &columns, &rows(MAX_ROWS)).contains("Show 200 of 200 rows"));
        assert!(limited_table("t", &columns, &rows(MAX_ROWS + 1)).contains("Show 200 of 201 rows"));
    }
}
