//! Pruebas del documento entero: estructura, seguridad (SC-04) y accesibilidad.

use super::*;
use crate::fixtures::{empty, full, sample};
use crate::json::JsonReporter;
use debtscope_core::Reporter;
use serde_json::{Value, json};

const HOSTILE: &str =
    "<script>alert(1)</script><img src=x onerror=alert(1)>\"'&\u{1b}[31m\n\t\u{202e}";

fn json_of(report: &debtscope_core::Report) -> String {
    JsonReporter.render(report).unwrap()
}

fn html_of(report: &debtscope_core::Report) -> String {
    render(&json_of(report)).expect("render")
}

/// Cambia todos los textos del JSON por uno hostil (menos las claves).
fn hostile_everywhere(value: &mut Value) {
    match value {
        Value::String(s) => *s = HOSTILE.to_string(),
        Value::Array(items) => items.iter_mut().for_each(hostile_everywhere),
        Value::Object(map) => map.values_mut().for_each(hostile_everywhere),
        _ => {}
    }
}

const TAGS: &[&str] = &[
    "html", "head", "meta", "title", "style", "body", "header", "nav", "ul", "li", "a", "h1", "h2",
    "h3", "main", "section", "p", "div", "b", "span", "code", "table", "caption", "thead", "tbody",
    "tr", "th", "td", "details", "summary", "svg", "desc", "defs", "pattern", "rect", "path",
    "circle", "g", "text",
];
const ATTRIBUTES: &[&str] = &[
    "lang",
    "charset",
    "http-equiv",
    "content",
    "name",
    "href",
    "class",
    "id",
    "style",
    "scope",
    "viewbox",
    "width",
    "height",
    "role",
    "tabindex",
    "aria-labelledby",
    "aria-label",
    "x",
    "y",
    "fill",
    "stroke",
    "stroke-width",
    "patternunits",
    "d",
    "cx",
    "cy",
    "r",
];

/// Un tokenizador mínimo: devuelve la primera etiqueta o atributo que no esté permitido.
/// Cada `<` abre una etiqueta, así que un `<` del dato sin escapar se vería como una etiqueta.
fn first_disallowed(html: &str) -> Option<String> {
    let mut rest = html.strip_prefix("<!DOCTYPE html>\n").unwrap_or(html);
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        let end = after.find('>')?;
        let inside = after[..end].trim_end_matches('/');
        let closing = inside.starts_with('/');
        let inside = inside.trim_start_matches('/');
        let name = inside.split_whitespace().next().unwrap_or("");
        if !TAGS.contains(&name) {
            return Some(format!("etiqueta <{name}>"));
        }
        if !closing {
            let mut attrs = inside[name.len()..].trim_start();
            while !attrs.is_empty() {
                let Some((key, tail)) = attrs.split_once('=') else {
                    return Some(format!("atributo sin valor en <{name}>: {attrs}"));
                };
                let key = key.trim();
                if !ATTRIBUTES.contains(&key.to_ascii_lowercase().as_str()) {
                    return Some(format!("atributo {key} en <{name}>"));
                }
                let Some(value) = tail.strip_prefix('"') else {
                    return Some(format!("valor sin comillas en {key}"));
                };
                let Some(close) = value.find('"') else {
                    return Some(format!("comillas abiertas en {key}"));
                };
                attrs = value[close + 1..].trim_start();
            }
        }
        rest = &after[end + 1..];
    }
    None
}

#[test]
fn req_17_the_tokenizer_catches_scripts_handlers_and_unknown_attributes() {
    assert!(first_disallowed("<p>ok</p>").is_none());
    assert!(first_disallowed("<script>x</script>").is_some());
    assert!(first_disallowed("<p onclick=\"x\">").is_some());
    assert!(first_disallowed("<img src=\"x\">").is_some());
    assert!(first_disallowed("<a href=\"x\" onmouseover=\"y\">").is_some());
    assert!(first_disallowed("<p class=x>").is_some());
}

#[test]
fn req_17_the_document_has_the_policy_and_the_sections_in_order() {
    let html = html_of(&full());
    assert!(html.starts_with("<!DOCTYPE html>\n<html lang=\"en\">"));
    assert!(html.contains(&format!("content=\"{CONTENT_SECURITY_POLICY}\"")));
    assert_eq!(html.matches("<h1>").count(), 1);
    let mut last = 0;
    for (id, _) in sections::SECTIONS {
        let at = html
            .find(&format!("<section id=\"{id}\">"))
            .unwrap_or_else(|| panic!("falta la sección {id}"));
        assert!(at > last, "{id} fuera de orden");
        assert!(html.contains(&format!("<a href=\"#{id}\">")));
        last = at;
    }
}

#[test]
fn req_17_the_document_never_loads_anything_or_runs_anything() {
    for report in [full(), sample(), empty()] {
        let html = html_of(&report);
        for forbidden in [
            "<script",
            "<link",
            "<img",
            "<iframe",
            "src=",
            "http:",
            "https:",
            "javascript:",
            "@import",
            "url(http",
        ] {
            assert!(!html.contains(forbidden), "contiene {forbidden}");
        }
        assert_eq!(first_disallowed(&html), None);
        assert!(!html.contains("xmlns"));
    }
}

#[test]
fn req_17_hostile_text_in_every_field_stays_inert() {
    for report in [full(), sample()] {
        let mut value: Value = serde_json::from_str(&json_of(&report)).unwrap();
        let status = value["history"]["status"].clone();
        hostile_everywhere(&mut value);
        value["history"]["status"] = status;
        let html = match render(&value.to_string()) {
            Ok(html) => html,
            Err(error) => panic!("el JSON hostil no se acepta: {error}"),
        };
        assert_eq!(first_disallowed(&html), None);
        assert!(!html.contains("<script") && !html.contains("<img"));
        assert!(!html.contains('\u{1b}') && !html.contains('\u{202e}'));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("\\x1b") && html.contains("\\u{202e}"));
    }
}

#[test]
fn req_17_the_output_is_deterministic() {
    let json = json_of(&full());
    assert_eq!(render(&json).unwrap(), render(&json).unwrap());
}

#[test]
fn req_17_every_table_has_caption_and_column_headers() {
    let html = html_of(&full());
    let tables = html.matches("<table>").count();
    assert!(tables >= 8, "{tables}");
    assert_eq!(html.matches("<caption>").count(), tables);
    assert_eq!(html.matches("<thead>").count(), tables);
    assert!(!html.contains("<th>"), "los encabezados llevan scope");
}

#[test]
fn req_17_the_treemap_has_title_description_and_a_legend_with_patterns() {
    let html = html_of(&full());
    assert!(
        html.contains("<title id=\"treemap-title\">")
            && html.contains("<desc id=\"treemap-desc\">")
    );
    assert!(html.contains("role=\"img\""));
    assert!(html.contains("<pattern id=\"p-hotspot\"") && html.contains("class=\"legend\""));
}

#[test]
fn req_17_status_is_shown_as_text_and_not_only_as_color() {
    let html = html_of(&full());
    assert!(html.contains(">PASS</span>") && html.contains(">FAIL</span>"));
    assert!(html.contains("class=\"bar\"") && html.contains("%</"));
}

#[test]
fn req_17_without_history_the_history_sections_explain_why() {
    let html = html_of(&sample());
    assert!(html.contains("History not available"));
    assert_eq!(html.matches("Not available without git history").count(), 3);
    assert!(!html.contains("Files by hotspot score"));
}

#[test]
fn req_17_long_tables_show_20_rows_and_unfold_up_to_200() {
    let mut value: Value = serde_json::from_str(&json_of(&full())).unwrap();
    value["skipped"] = Value::Array(
        (0..300)
            .map(|i| json!({"path": format!("big/{i}.bin"), "reason": "too_large"}))
            .collect(),
    );
    let html = render(&value.to_string()).unwrap();
    assert!(html.contains("Show 200 of 300 rows"));
    assert_eq!(html.matches("big/").count(), 20 + 200);
}

#[test]
fn req_17_secrets_appear_only_as_the_masked_value_of_the_report() {
    let mut value: Value = serde_json::from_str(&json_of(&full())).unwrap();
    value["secrets"]["findings"][0]["masked"] = json!("AKIA****MPLE");
    let html = render(&value.to_string()).unwrap();
    assert!(html.contains("<code>AKIA****MPLE</code>"));
}

#[test]
fn req_17_an_empty_report_renders_every_section_without_tables_of_nothing() {
    let html = html_of(&empty());
    for (id, _) in sections::SECTIONS {
        assert!(html.contains(&format!("<section id=\"{id}\">")));
    }
    assert_eq!(first_disallowed(&html), None);
}

#[test]
fn req_17_errors_from_the_view_come_out_of_render_unchanged() {
    assert!(matches!(
        render("no json").unwrap_err().cause,
        Cause::InvalidJson { .. }
    ));
    assert!(matches!(
        render("{\"schema_version\": 3}").unwrap_err().cause,
        Cause::UnsupportedVersion(Some(3))
    ));
}

mod snapshots {
    use super::*;

    #[test]
    fn req_17_snapshot_full_report() {
        insta::assert_snapshot!(html_of(&full()));
    }

    #[test]
    fn req_17_snapshot_report_without_history() {
        insta::assert_snapshot!(html_of(&sample()));
    }

    #[test]
    fn req_17_snapshot_empty_report() {
        insta::assert_snapshot!(html_of(&empty()));
    }
}

#[test]
fn req_17_element_ids_are_unique() {
    let html = html_of(&full());
    let mut ids: Vec<&str> = html
        .split(" id=\"")
        .skip(1)
        .filter_map(|p| p.split('"').next())
        .collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), total);
}

#[test]
fn req_17_a_large_report_renders_in_under_5_seconds_and_under_8_mib() {
    let mut value: Value = serde_json::from_str(&json_of(&full())).unwrap();
    let file = value["files"][0].clone();
    value["files"] = Value::Array(
        (0..20_000)
            .map(|i| {
                let mut f = file.clone();
                f["path"] = json!(format!("src/dir{}/mod{}/file{i}.rs", i % 40, i % 400));
                f["code"] = json!(10 + i % 500);
                f
            })
            .collect(),
    );
    let history_file = value["history"]["files"][0].clone();
    value["history"]["files"] = Value::Array(
        (0..5_000)
            .map(|i| {
                let mut f = history_file.clone();
                f["path"] = json!(format!("src/dir{}/mod{}/file{i}.rs", i % 40, i % 400));
                f
            })
            .collect(),
    );
    let json = value.to_string();
    let started = std::time::Instant::now();
    let html = render(&json).expect("render");
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs_f64() < 5.0, "{elapsed:?}");
    assert!(html.len() < 8 * 1024 * 1024, "{} bytes", html.len());
}

fn full_value() -> Value {
    serde_json::from_str(&json_of(&full())).unwrap()
}

#[test]
fn req_17_the_code_of_two_huge_files_does_not_overflow() {
    let mut value = full_value();
    let file = value["files"][0].clone();
    value["files"] = Value::Array(
        (0..3)
            .map(|i| {
                let mut f = file.clone();
                f["path"] = json!(format!("big/{i}.rs"));
                f["code"] = json!(u64::MAX);
                f
            })
            .collect(),
    );
    let html = render(&value.to_string()).unwrap();
    assert_eq!(first_disallowed(&html), None);
    assert!(html.contains("big/0.rs"));
}

#[test]
fn req_17_the_treemap_sits_in_the_hotspots_section_with_author_and_bus_factor() {
    let html = html_of(&full());
    let hotspots = html.split("<section id=\"hotspots\">").nth(1).unwrap();
    let hotspots = hotspots.split("</section>").next().unwrap();
    assert!(hotspots.contains("<svg viewBox") && hotspots.contains("class=\"legend\""));
    assert!(hotspots.contains("Main author") && hotspots.contains("Bus factor"));
    let composition = html.split("<section id=\"composition\">").nth(1).unwrap();
    assert!(
        !composition
            .split("</section>")
            .next()
            .unwrap()
            .contains("<svg")
    );
    // Sin historia, el treemap sigue y la sección dice el motivo.
    let plain = html_of(&sample());
    let hotspots = plain.split("<section id=\"hotspots\">").nth(1).unwrap();
    assert!(hotspots.contains("<svg viewBox") && hotspots.contains("Not available"));
}

#[test]
fn req_17_the_summary_has_one_line_each_for_secrets_and_hygiene() {
    let html = html_of(&full());
    let summary = html.split("<section id=\"summary\">").nth(1).unwrap();
    let summary = summary.split("</section>").next().unwrap();
    assert!(summary.contains("<a href=\"#secrets\">Secrets</a>: "));
    assert!(summary.contains("<a href=\"#hygiene\">Hygiene</a>: "));
}

#[test]
fn req_17_only_unpinned_dependencies_are_listed_with_their_manifest() {
    let mut value = full_value();
    let manifest = &mut value["dependencies"]["manifests"][0];
    let dep = manifest["declared"][0].clone();
    let mk = |name: &str, pin: &str, resolved: Value| {
        let mut d = dep.clone();
        d["name"] = json!(name);
        d["pin"] = json!(pin);
        d["resolved"] = resolved;
        d
    };
    manifest["declared"] = json!([
        mk("loose-range", "range", Value::Null),
        mk("loose-any", "any", Value::Null),
        mk("locked-range", "range", json!("1.0.0")),
        mk("exact-one", "exact", Value::Null),
    ]);
    let html = render(&value.to_string()).unwrap();
    assert!(html.contains("loose-range") && html.contains("loose-any"));
    assert!(!html.contains("locked-range") && !html.contains("exact-one"));
}

#[test]
fn req_17_many_distinct_marker_kinds_are_capped_like_any_other_list() {
    let mut value = full_value();
    value["markers"] = Value::Array(
        (0..300)
            .map(|i| {
                let mut m = value["markers"][0].clone();
                m["kind"] = json!(format!("KIND{i:03}"));
                m
            })
            .collect(),
    );
    let html = render(&value.to_string()).unwrap();
    assert!(html.contains("Show 200 of 300 rows"));
    assert!(!html.contains("KIND250"));
}

#[test]
fn req_17_a_file_named_like_an_internal_marker_is_just_a_file() {
    let mut value = full_value();
    value["files"][0]["path"] = json!("\u{0}other");
    value["files"][0]["code"] = json!(500);
    let html = render(&value.to_string()).unwrap();
    assert!(!html.contains("smaller files"));
    assert!(html.contains("\\x00other"));
}

#[test]
fn req_17_every_table_and_the_treemap_scroll_inside_a_focusable_named_region() {
    let html = html_of(&full());
    let tables = html.matches("<table>").count();
    let regions = html
        .matches("<div class=\"scroll\" role=\"region\" aria-label=\"")
        .count();
    assert_eq!(regions, tables + 1, "una por tabla y otra para el treemap");
    assert_eq!(html.matches("tabindex=\"0\"").count(), regions);
    // El treemap va dentro de su recuadro, no suelto.
    assert!(html.contains("aria-label=\"Treemap of the code\" tabindex=\"0\"><svg viewBox"));
    // Un recuadro se cierra siempre tras su tabla: las etiquetas están equilibradas.
    assert_eq!(html.matches("<div").count(), html.matches("</div>").count());
}
