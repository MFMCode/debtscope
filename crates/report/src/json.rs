//! Presentación en JSON versionado.

use debtscope_core::{Report, ReportError, Reporter};

/// Serializa el informe como JSON con sangría, con los campos en el orden de
/// declaración. El resultado cumple `docs/report-schema.json`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonReporter;

impl Reporter for JsonReporter {
    fn render(&self, report: &Report) -> Result<String, ReportError> {
        let mut text = serde_json::to_string_pretty(report)
            .map_err(|error| ReportError::Serialization(error.to_string()))?;
        text.push('\n');
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{empty, sample};
    use serde_json::{Value, json};
    use std::path::Path;

    fn schema() -> jsonschema::Validator {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/report-schema.json");
        let text = std::fs::read_to_string(&path).unwrap();
        jsonschema::validator_for(&serde_json::from_str::<Value>(&text).unwrap()).unwrap()
    }

    fn render(report: &Report) -> String {
        JsonReporter.render(report).unwrap()
    }

    fn parsed(report: &Report) -> Value {
        serde_json::from_str(&render(report)).unwrap()
    }

    fn assert_valid(schema: &jsonschema::Validator, instance: &Value) {
        let errors: Vec<String> = schema
            .iter_errors(instance)
            .map(|e| e.to_string())
            .collect();
        assert!(
            errors.is_empty(),
            "no cumple el esquema:\n{}",
            errors.join("\n")
        );
    }

    #[test]
    fn req_04_the_output_validates_against_the_published_schema() {
        let schema = schema();
        assert_valid(&schema, &parsed(&sample()));
        assert_valid(&schema, &parsed(&empty()));
    }

    #[test]
    fn req_04_the_schema_rejects_reports_that_change_shape() {
        let schema = schema();
        let valid = parsed(&sample());

        let mut extra = valid.clone();
        extra["extra"] = json!(1);
        let mut missing = valid.clone();
        missing.as_object_mut().unwrap().remove("markers");
        let mut version = valid.clone();
        version["schema_version"] = json!(2);
        let mut reason = valid.clone();
        reason["skipped"][0]["reason"] = json!("corrupt");
        let mut kind = valid.clone();
        kind["markers"][0]["kind"] = json!("note");
        let mut line_zero = valid.clone();
        line_zero["markers"][0]["line"] = json!(0);
        let mut negative = valid.clone();
        negative["summary"]["code"] = json!(-1);
        let mut nested = valid.clone();
        nested["files"][0]["counts"] = json!({"code": 1});
        let mut absolute = valid.clone();
        absolute["files"][0]["path"] = json!("/home/usuario/a.rs");
        let mut windows = valid.clone();
        windows["files"][0]["path"] = json!("src\\main.rs");
        let mut drive = valid.clone();
        drive["files"][0]["path"] = json!("C:/a.rs");

        assert!(schema.is_valid(&valid));
        for (name, instance) in [
            ("propiedad añadida", extra),
            ("propiedad ausente", missing),
            ("versión distinta", version),
            ("motivo desconocido", reason),
            ("tipo de marcador desconocido", kind),
            ("línea 0", line_zero),
            ("contador negativo", negative),
            ("contadores anidados", nested),
            ("ruta absoluta", absolute),
            ("ruta con barra invertida", windows),
            ("ruta con unidad", drive),
        ] {
            assert!(
                !schema.is_valid(&instance),
                "el esquema debería rechazar: {name}"
            );
        }
    }

    #[test]
    fn req_07_the_generated_flag_only_appears_when_true_and_the_schema_accepts_it() {
        let schema = schema();
        let mut report = sample();
        let plain = parsed(&report);
        assert!(plain["files"][0].get("generated").is_none());

        report.files[0].generated = true;
        let flagged = parsed(&report);
        assert_eq!(flagged["files"][0]["generated"], json!(true));
        assert_valid(&schema, &flagged);

        let mut explicit_false = plain;
        explicit_false["files"][0]["generated"] = json!(false);
        assert!(!schema.is_valid(&explicit_false));
    }

    #[test]
    fn req_04_the_report_has_version_tool_and_counters_at_the_same_level_as_their_names() {
        let value = parsed(&sample());
        assert_eq!(value["schema_version"], json!(1));
        assert_eq!(
            value["tool"],
            json!({"name": "debtscope", "version": "0.0.0-test"})
        );
        assert_eq!(
            value["files"][0],
            json!({"path": "README.md", "language": "Markdown", "code": 0, "comments": 3, "blank": 1})
        );
        assert_eq!(
            value["markers"][0],
            json!({"path": "README.md", "line": 2, "kind": "todo", "text": "más TODO aquí"})
        );
        assert_eq!(
            value["skipped"][0],
            json!({"path": "big.rs", "reason": "too_large"})
        );
        let keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys.len(), 8);

        let text = render(&sample());
        let positions: Vec<_> = [
            "schema_version",
            "tool",
            "summary",
            "languages",
            "directories",
            "files",
            "markers",
            "skipped",
        ]
        .iter()
        .map(|key| text.find(&format!("\n  \"{key}\":")).unwrap())
        .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "orden de los campos"
        );
    }

    #[test]
    fn req_04_the_output_is_deterministic_and_ends_with_one_newline() {
        let text = render(&sample());
        assert_eq!(text, render(&sample()));
        assert!(text.ends_with("}\n") && !text.ends_with("\n\n"));
    }

    #[test]
    fn req_04_the_output_has_no_timestamps_or_absolute_paths() {
        let text = render(&sample());
        for forbidden in ["generated", "timestamp", "date", "/Users", "/home", "\\\\"] {
            assert!(!text.contains(forbidden), "no debería contener {forbidden}");
        }
    }

    #[test]
    fn req_04_the_json_text_matches_the_reference_snapshot() {
        insta::assert_snapshot!(render(&sample()));
    }
}
