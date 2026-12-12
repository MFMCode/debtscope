//! El CSS del informe y su paleta. Los colores del texto tienen un contraste de al menos
//! 4,5:1 sobre su fondo (WCAG AA) y los de los gráficos de 3:1; una prueba lo calcula.

pub const TEXT: &str = "#1b1f23";
pub const BACKGROUND: &str = "#ffffff";
pub const MUTED: &str = "#454d56";
pub const HEADER_BACKGROUND: &str = "#eef1f4";
pub const RULE: &str = "#8b949e";
pub const BAR_FILL: &str = "#1f5aa6";
pub const BAR_TRACK: &str = "#d8dee4";
pub const PASS_BACKGROUND: &str = "#dcf5e1";
pub const FAIL_BACKGROUND: &str = "#fbdcd9";
pub const NEUTRAL_BACKGROUND: &str = "#e8eaed";

/// Un cuadrante del *treemap*: el color es solo un apoyo; lo que lo distingue es el nombre,
/// la letra y el patrón.
#[derive(Debug, Clone, Copy)]
pub struct QuadrantStyle {
    pub id: &'static str,
    pub name: &'static str,
    pub letter: &'static str,
    pub fill: &'static str,
    /// El color del trazo del patrón.
    pub ink: &'static str,
}

pub const QUADRANTS: [QuadrantStyle; 4] = [
    QuadrantStyle {
        id: "hotspot",
        name: "Hotspot",
        letter: "H",
        fill: "#f5b8b0",
        ink: "#8c2f23",
    },
    QuadrantStyle {
        id: "active_simple",
        name: "Active, simple",
        letter: "A",
        fill: "#f6dc9b",
        ink: "#6b4e00",
    },
    QuadrantStyle {
        id: "complex_stable",
        name: "Complex, stable",
        letter: "C",
        fill: "#b9d4f0",
        ink: "#1f4a7d",
    },
    QuadrantStyle {
        id: "stable",
        name: "Stable",
        letter: "S",
        fill: "#d7e8d0",
        ink: "#2f5a22",
    },
];

/// El estilo de un cuadrante por su `id`; los desconocidos (de una versión futura) van al último.
pub fn quadrant(id: &str) -> &'static QuadrantStyle {
    QUADRANTS
        .iter()
        .find(|style| style.id == id)
        .unwrap_or(&QUADRANTS[3])
}

/// Contraste WCAG entre dos colores `#rrggbb` (1 a 21). 1 si alguno no se entiende.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (Some(la), Some(lb)) = (luminance(a), luminance(b)) else {
        return 1.0;
    };
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn luminance(color: &str) -> Option<f64> {
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let channel = |at: usize| {
        let value = u8::from_str_radix(hex.get(at..at + 2)?, 16).ok()?;
        let c = f64::from(value) / 255.0;
        Some(if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        })
    };
    Some(0.2126 * channel(0)? + 0.7152 * channel(2)? + 0.0722 * channel(4)?)
}

/// La hoja de estilo, con los colores de la paleta. Todo constante: ningún dato del informe.
pub fn css() -> String {
    format!(
        "\
:root{{color-scheme:light}}\
*{{box-sizing:border-box}}\
body{{margin:0 auto;max-width:72rem;padding:1.5rem;font:16px/1.5 system-ui,-apple-system,Segoe UI,sans-serif;color:{TEXT};background:{BACKGROUND}}}\
h1{{font-size:1.75rem;margin:0 0 .25rem}}\
h2{{font-size:1.3rem;margin:2.25rem 0 .75rem;padding-bottom:.25rem;border-bottom:2px solid {RULE}}}\
h3{{font-size:1.05rem;margin:1.25rem 0 .5rem}}\
p,li{{margin:.4rem 0}}\
.muted{{color:{MUTED}}}\
nav ul{{display:flex;flex-wrap:wrap;gap:.25rem 1.25rem;padding:0;list-style:none}}\
a{{color:{BAR_FILL}}}\
table{{border-collapse:collapse;width:100%;margin:.5rem 0 1rem;font-size:.95rem}}\
caption{{text-align:left;font-weight:600;padding:.25rem 0;color:{TEXT}}}\
th,td{{border:1px solid {RULE};padding:.3rem .55rem;text-align:left;vertical-align:top;overflow-wrap:anywhere}}\
th{{background:{HEADER_BACKGROUND};white-space:nowrap}}\
td.num,th.num{{text-align:right;font-variant-numeric:tabular-nums}}\
.bar{{display:inline-block;width:8rem;height:.75rem;background:{BAR_TRACK};border:1px solid {RULE};vertical-align:middle;margin-right:.5rem}}\
.bar>span{{display:block;height:100%;background:{BAR_FILL}}}\
.status{{display:inline-block;min-width:6.5rem;padding:0 .4rem;border:1px solid {RULE};font-weight:600}}\
.status.pass{{background:{PASS_BACKGROUND}}}\
.status.fail{{background:{FAIL_BACKGROUND}}}\
.status.na{{background:{NEUTRAL_BACKGROUND}}}\
.cards{{display:flex;flex-wrap:wrap;gap:.75rem;margin:.75rem 0}}\
.card{{border:1px solid {RULE};padding:.5rem .9rem;min-width:9rem}}\
.card b{{display:block;font-size:1.4rem}}\
.scroll{{overflow-x:auto;max-width:100%}}\
.scroll:focus-visible{{outline:2px solid {BAR_FILL};outline-offset:2px}}\
details{{margin:.5rem 0}}\
summary{{cursor:pointer;font-weight:600}}\
svg{{max-width:100%;height:auto;border:1px solid {RULE}}}\
svg text{{font:12px system-ui,sans-serif;fill:{TEXT}}}\
code,.path{{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.9em}}\
.legend{{display:flex;flex-wrap:wrap;gap:.5rem 1.25rem;padding:0;list-style:none}}\
@media (max-width:48rem){{body{{padding:1rem}}table{{min-width:max-content}}.scroll>svg{{min-width:720px}}}}\
@media print{{body{{max-width:none;padding:0}}details>*{{display:block}}.scroll{{overflow:visible}}}}\
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_17_the_contrast_formula_matches_the_published_values() {
        assert!((contrast("#000000", "#ffffff") - 21.0).abs() < 1e-9);
        assert!((contrast("#ffffff", "#ffffff") - 1.0).abs() < 1e-9);
        // Un color oscuro usa la rama lineal de la fórmula.
        assert!((contrast("#0a0a0a", "#ffffff") - 19.80).abs() < 0.01);
        // Un gris conocido: #767676 sobre blanco es 4,54.
        assert!((contrast("#767676", "#ffffff") - 4.54).abs() < 0.01);
        assert!((contrast("#ffffff", "#000000") - contrast("#000000", "#ffffff")).abs() < 1e-12);
        assert!((contrast("rojo", "#ffffff") - 1.0).abs() < 1e-12);
    }

    #[test]
    fn req_17_every_text_color_has_at_least_4_5_to_1_on_its_background() {
        let mut pairs = vec![
            (TEXT, BACKGROUND),
            (MUTED, BACKGROUND),
            (TEXT, HEADER_BACKGROUND),
            (TEXT, PASS_BACKGROUND),
            (TEXT, FAIL_BACKGROUND),
            (TEXT, NEUTRAL_BACKGROUND),
            (BAR_FILL, BACKGROUND),
        ];
        for q in QUADRANTS {
            pairs.push((TEXT, q.fill));
        }
        for (fg, bg) in pairs {
            assert!(
                contrast(fg, bg) >= 4.5,
                "{fg} sobre {bg}: {}",
                contrast(fg, bg)
            );
        }
    }

    #[test]
    fn req_17_graphics_have_at_least_3_to_1_against_what_is_behind_them() {
        assert!(contrast(BAR_FILL, BAR_TRACK) >= 3.0);
        assert!(contrast(RULE, BACKGROUND) >= 3.0);
        for q in QUADRANTS {
            assert!(contrast(q.ink, q.fill) >= 3.0, "{}", q.id);
        }
    }

    #[test]
    fn req_17_the_four_quadrants_have_distinct_names_letters_and_patterns() {
        let mut names: Vec<_> = QUADRANTS.iter().map(|q| q.name).collect();
        let mut letters: Vec<_> = QUADRANTS.iter().map(|q| q.letter).collect();
        let mut ids: Vec<_> = QUADRANTS.iter().map(|q| q.id).collect();
        let mut fills: Vec<_> = QUADRANTS.iter().map(|q| q.fill).collect();
        for list in [&mut names, &mut letters, &mut ids, &mut fills] {
            list.sort_unstable();
            list.dedup();
            assert_eq!(list.len(), 4);
        }
    }

    #[test]
    fn req_17_an_unknown_quadrant_falls_back_to_stable() {
        assert_eq!(quadrant("hotspot").letter, "H");
        assert_eq!(quadrant("from_the_future").id, "stable");
    }

    #[test]
    fn req_17_the_stylesheet_has_no_external_reference_and_uses_the_palette() {
        let css = css();
        assert!(!css.contains("url(") && !css.contains("@import") && !css.contains("http"));
        assert!(css.contains(TEXT) && css.contains(BAR_FILL));
        assert!(css.contains("@media print"));
        // Las tablas y el treemap se desplazan en lugar de aplastarse en pantallas estrechas.
        assert!(css.contains(".scroll{overflow-x:auto"));
        assert!(
            css.contains("@media (max-width:48rem)")
                && css.contains(".scroll>svg{min-width:720px}")
        );
        assert!(css.contains("th{background:#eef1f4;white-space:nowrap}"));
    }
}
