//! El *treemap* como SVG en línea: área = líneas de código, agrupado por carpeta de primer
//! nivel. El color nunca es el único canal: cada cuadrante tiene un patrón, una letra y un
//! texto en el `<title>` de la celda.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::escape::escape;
use super::style::{self, QUADRANTS};
use super::treemap::{Rect, squarify};
use super::view::{History, View};

pub const WIDTH: f64 = 960.0;
pub const HEIGHT: f64 = 540.0;
/// Máximo de celdas de fichero; el resto se junta en una celda «otros».
pub const MAX_CELLS: usize = 300;
const PADDING: f64 = 2.0;

struct Cell<'a> {
    /// `None` en la celda que junta los archivos que no caben.
    path: Option<&'a str>,
    code: u64,
    quadrant: Option<&'a str>,
}

/// El SVG del *treemap*; vacío de celdas si no hay líneas de código.
pub fn treemap(view: &View) -> String {
    let quadrants = quadrant_by_path(view);
    let mut files: Vec<&_> = view.files.iter().filter(|f| f.code > 0).collect();
    files.sort_by(|a, b| b.code.cmp(&a.code).then_with(|| a.path.cmp(&b.path)));
    let hidden: Vec<_> = files.split_off(files.len().min(MAX_CELLS));
    let hidden_code = hidden
        .iter()
        .fold(0u64, |sum, f| sum.saturating_add(f.code));

    let mut groups: BTreeMap<&str, Vec<Cell>> = BTreeMap::new();
    for file in &files {
        groups
            .entry(top_folder(&file.path))
            .or_default()
            .push(Cell {
                path: Some(&file.path),
                code: file.code,
                quadrant: quadrants.get(file.path.as_str()).copied(),
            });
    }
    let mut ordered: Vec<(Option<&str>, Vec<Cell>)> = groups
        .into_iter()
        .map(|(name, cells)| (Some(name), cells))
        .collect();
    ordered.sort_by(|a, b| total(&b.1).cmp(&total(&a.1)).then_with(|| a.0.cmp(&b.0)));
    if hidden_code > 0 {
        ordered.push((
            None,
            vec![Cell {
                path: None,
                code: hidden_code,
                quadrant: None,
            }],
        ));
    }

    let mut out = String::new();
    let _ = write!(
        out,
        "<svg viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"{WIDTH}\" height=\"{HEIGHT}\" role=\"img\" aria-labelledby=\"treemap-title treemap-desc\">\
<title id=\"treemap-title\">Treemap of the code</title>\
<desc id=\"treemap-desc\">Each rectangle is a file; its area is its lines of code. \
Files are grouped by top-level folder. The letter and pattern of each rectangle give its quadrant: H hotspot, A active and simple, C complex and stable, S stable.</desc>"
    );
    out.push_str("<defs>");
    for q in QUADRANTS {
        out.push_str(&pattern(q.id, q.fill, q.ink));
    }
    out.push_str("</defs>");

    let group_values: Vec<f64> = ordered
        .iter()
        .map(|(_, cells)| total(cells) as f64)
        .collect();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        w: WIDTH,
        h: HEIGHT,
    };
    for ((name, cells), area) in ordered.iter().zip(squarify(&group_values, bounds)) {
        let inner = Rect {
            x: area.x + PADDING,
            y: area.y + PADDING,
            w: (area.w - 2.0 * PADDING).max(0.0),
            h: (area.h - 2.0 * PADDING).max(0.0),
        };
        let values: Vec<f64> = cells.iter().map(|c| c.code as f64).collect();
        for (cell, rect) in cells.iter().zip(squarify(&values, inner)) {
            draw_cell(&mut out, cell, *name, rect, hidden.len());
        }
    }
    out.push_str("</svg>");
    out
}

/// La leyenda de los cuadrantes, en HTML: nombre y letra, nunca solo color. Usa los patrones
/// definidos en el SVG del *treemap*, que debe ir antes en el documento.
pub fn legend() -> String {
    let mut out = String::from("<ul class=\"legend\">");
    for q in QUADRANTS {
        let _ = write!(
            out,
            "<li><svg width=\"24\" height=\"16\" role=\"img\" aria-label=\"{name}\">\
<rect width=\"24\" height=\"16\" fill=\"url(#{id})\" stroke=\"{ink}\"/></svg> <b>{letter}</b> {name}</li>",
            name = q.name,
            id = format_args!("p-{}", q.id),
            ink = q.ink,
            letter = q.letter,
        );
    }
    out.push_str("</ul>");
    out
}

fn total(cells: &[Cell]) -> u64 {
    cells.iter().fold(0u64, |sum, c| sum.saturating_add(c.code))
}

fn top_folder(path: &str) -> &str {
    path.split_once('/').map_or(".", |(first, _)| first)
}

fn quadrant_by_path(view: &View) -> BTreeMap<&str, &str> {
    match &view.history {
        History::Available(history) => history
            .files
            .iter()
            .filter_map(|f| Some((f.path.as_str(), f.hotspot.as_ref()?.quadrant.as_str())))
            .collect(),
        History::Unavailable { .. } => BTreeMap::new(),
    }
}

/// Un patrón distinto por cuadrante, además del color de fondo.
fn pattern(id: &str, fill: &str, ink: &str) -> String {
    let shapes = match id {
        "hotspot" => format!("<path d=\"M0 8L8 0\" stroke=\"{ink}\" stroke-width=\"1.5\"/>"),
        "active_simple" => format!("<circle cx=\"4\" cy=\"4\" r=\"1.4\" fill=\"{ink}\"/>"),
        "complex_stable" => format!("<path d=\"M0 4H8\" stroke=\"{ink}\" stroke-width=\"1.5\"/>"),
        _ => String::new(),
    };
    format!(
        "<pattern id=\"p-{id}\" width=\"8\" height=\"8\" patternUnits=\"userSpaceOnUse\"><rect width=\"8\" height=\"8\" fill=\"{fill}\"/>{shapes}</pattern>"
    )
}

fn draw_cell(out: &mut String, cell: &Cell, group: Option<&str>, rect: Rect, hidden: usize) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let (fill, letter, quadrant_name) = match cell.quadrant {
        Some(id) => {
            let q = style::quadrant(id);
            (format!("url(#p-{})", q.id), q.letter, q.name)
        }
        None => (
            style::NEUTRAL_BACKGROUND.to_string(),
            "",
            if cell.path.is_none() {
                "several files"
            } else {
                "no history"
            },
        ),
    };
    let description = match cell.path {
        None => format!("{hidden} smaller files: {} lines of code", cell.code),
        Some(path) => format!(
            "{path}: {} lines of code, quadrant: {quadrant_name}, folder: {}",
            cell.code,
            group.unwrap_or_default()
        ),
    };
    let _ = write!(
        out,
        "<g><title>{}</title><rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{}\" stroke=\"{}\"/>",
        escape(&description),
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        fill,
        style::RULE,
    );
    if rect.w >= 18.0 && rect.h >= 16.0 {
        let label = match cell.path {
            None => "other".to_string(),
            Some(path) => fit(path.rsplit('/').next().unwrap_or(path), rect.w),
        };
        let text = if letter.is_empty() {
            label
        } else {
            format!("{letter} {label}")
        };
        let _ = write!(
            out,
            "<text x=\"{:.1}\" y=\"{:.1}\">{}</text>",
            rect.x + 4.0,
            rect.y + 13.0,
            escape(&text)
        );
    }
    out.push_str("</g>");
}

/// El texto recortado a lo que cabe en `width` píxeles (unos 6,5 por carácter).
fn fit(text: &str, width: f64) -> String {
    let room = ((width - 8.0) / 6.5).floor().max(0.0) as usize;
    if text.chars().count() <= room {
        return text.to_string();
    }
    let kept: String = text.chars().take(room.saturating_sub(1)).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::json::JsonReporter;
    use debtscope_core::Reporter;

    fn view() -> View {
        let json = JsonReporter.render(&fixtures::full()).expect("json");
        View::parse(&json).expect("fixture")
    }

    #[test]
    fn req_17_the_treemap_is_an_svg_with_title_and_description() {
        let svg = treemap(&view());
        assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"));
        assert!(svg.contains("<title id=\"treemap-title\">") && svg.contains("<desc id="));
        assert!(!svg.contains("http"), "ni xmlns ni enlaces");
        assert!(!svg.contains("<script"));
    }

    #[test]
    fn req_17_each_file_cell_has_a_title_with_its_path_and_lines() {
        let view = view();
        let svg = treemap(&view);
        for file in view.files.iter().filter(|f| f.code > 0) {
            assert!(
                svg.contains(&format!(
                    "<title>{}: {} lines of code",
                    escape(&file.path),
                    file.code
                )),
                "{}",
                file.path
            );
        }
    }

    #[test]
    fn req_17_hotspot_files_carry_letter_and_pattern_not_only_color() {
        let svg = treemap(&view());
        assert!(svg.contains("url(#p-hotspot)") || svg.contains("url(#p-stable)"));
        for q in QUADRANTS {
            assert!(svg.contains(&format!("<pattern id=\"p-{}\"", q.id)));
        }
        assert!(
            svg.contains(">H ")
                || svg.contains(">S ")
                || svg.contains(">A ")
                || svg.contains(">C ")
        );
    }

    #[test]
    fn req_17_cells_stay_inside_the_canvas() {
        let svg = treemap(&view());
        for chunk in svg.split("<rect x=\"").skip(1) {
            let mut numbers = chunk.split('"').filter_map(|p| p.parse::<f64>().ok());
            let x = numbers.next().expect("x");
            let y = numbers.next().expect("y");
            let w = numbers.next().expect("w");
            let h = numbers.next().expect("h");
            assert!(x >= 0.0 && y >= 0.0 && x + w <= WIDTH + 0.5 && y + h <= HEIGHT + 0.5);
        }
    }

    #[test]
    fn req_17_more_than_300_files_are_collapsed_into_one_other_cell() {
        let mut v = view();
        let template = v.files[0].clone();
        v.files = (0..450)
            .map(|i| {
                let mut f = template.clone();
                f.path = format!("src/dir{}/file{i}.rs", i % 7);
                f.code = 10 + i as u64;
                f
            })
            .collect();
        let svg = treemap(&v);
        assert_eq!(svg.matches("<g><title>").count(), MAX_CELLS + 1);
        assert!(svg.contains("150 smaller files"));
    }

    #[test]
    fn req_17_a_hostile_path_is_escaped_in_title_and_label() {
        let mut v = view();
        v.files[0].path = "src/<script>alert(1)</script>\"'&.rs".to_string();
        v.files[0].code = 500;
        let svg = treemap(&v);
        assert!(!svg.contains("<script>"));
        assert!(svg.contains("&lt;script&gt;"));
    }

    #[test]
    fn req_17_without_code_lines_the_treemap_has_no_cells() {
        let mut v = view();
        v.files.clear();
        let svg = treemap(&v);
        assert!(svg.starts_with("<svg ") && !svg.contains("<g>"));
    }

    #[test]
    fn req_17_the_treemap_is_deterministic() {
        assert_eq!(treemap(&view()), treemap(&view()));
    }

    #[test]
    fn req_17_the_legend_names_the_four_quadrants_with_pattern() {
        let legend = legend();
        for q in QUADRANTS {
            assert!(legend.contains(q.name) && legend.contains(&format!("<b>{}</b>", q.letter)));
        }
        assert!(!legend.contains("http"));
    }

    fn cell(path: &str) -> Cell<'_> {
        Cell {
            path: Some(path),
            code: 10,
            quadrant: Some("hotspot"),
        }
    }

    fn drawn(rect: Rect) -> String {
        let mut out = String::new();
        draw_cell(&mut out, &cell("src/main.rs"), Some("src"), rect, 0);
        out
    }

    fn rect(w: f64, h: f64) -> Rect {
        Rect {
            x: 1.0,
            y: 2.0,
            w,
            h,
        }
    }

    #[test]
    fn req_17_a_cell_without_width_or_height_is_not_drawn() {
        assert_eq!(drawn(rect(0.0, 10.0)), "");
        assert_eq!(drawn(rect(10.0, 0.0)), "");
        assert!(drawn(rect(10.0, 10.0)).starts_with("<g>"));
    }

    #[test]
    fn req_17_the_label_needs_18_by_16_pixels() {
        assert!(drawn(rect(18.0, 16.0)).contains("<text"));
        assert!(!drawn(rect(17.9, 16.0)).contains("<text"));
        assert!(!drawn(rect(18.0, 15.9)).contains("<text"));
        assert!(!drawn(rect(100.0, 10.0)).contains("<text"));
        assert!(!drawn(rect(10.0, 100.0)).contains("<text"));
    }

    #[test]
    fn req_17_a_long_name_is_cut_to_what_fits_and_ends_with_an_ellipsis() {
        assert_eq!(fit("abcdefghij", 8.0 + 6.5 * 10.0), "abcdefghij");
        assert_eq!(fit("abcdefghij", 8.0 + 6.5 * 5.0), "abcd…");
        assert_eq!(fit("abc", 8.0), "…");
        assert_eq!(fit("ñandúñandú", 8.0 + 6.5 * 4.0), "ñan…");
    }
}
