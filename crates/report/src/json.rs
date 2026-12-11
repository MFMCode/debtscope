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
    use crate::fixtures::{
        empty, sample, sample_with_dependencies, sample_with_history, sample_with_hygiene,
        sample_with_secrets,
    };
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
        version["schema_version"] = json!(3);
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
    fn req_13_the_dependencies_block_validates_and_the_schema_rejects_its_deformations() {
        let schema = schema();
        let valid = parsed(&sample_with_dependencies());
        assert_valid(&schema, &valid);
        assert_eq!(
            valid["dependencies"]["manifests"].as_array().unwrap().len(),
            3
        );

        let mutate = |edit: &dyn Fn(&mut Value)| {
            let mut instance = valid.clone();
            edit(&mut instance);
            instance
        };
        let cases = [
            (
                "pin desconocido",
                mutate(&|v| {
                    v["dependencies"]["manifests"][2]["declared"][0]["pin"] = json!("loose");
                }),
            ),
            (
                "motivo desconocido",
                mutate(&|v| {
                    v["dependencies"]["errors"][0]["reason"] = json!("corrupt");
                }),
            ),
            (
                "manifiesto sin partial",
                mutate(&|v| {
                    v["dependencies"]["manifests"][0]
                        .as_object_mut()
                        .unwrap()
                        .remove("partial");
                }),
            ),
            (
                "campo adicional en el manifiesto",
                mutate(&|v| {
                    v["dependencies"]["manifests"][0]["extra"] = json!(1);
                }),
            ),
            (
                "campo adicional en el bloque",
                mutate(&|v| {
                    v["dependencies"]["extra"] = json!(1);
                }),
            ),
            (
                "declared mal formado",
                mutate(&|v| {
                    v["dependencies"]["manifests"][0]["declared"] = json!({"name": "serde"});
                }),
            ),
            (
                "dependencia sin source",
                mutate(&|v| {
                    v["dependencies"]["manifests"][0]["declared"][0]
                        .as_object_mut()
                        .unwrap()
                        .remove("source");
                }),
            ),
            (
                "ecosistema desconocido",
                mutate(&|v| {
                    v["dependencies"]["manifests"][0]["ecosystem"] = json!("go");
                }),
            ),
            (
                "duplicado con una sola versión",
                mutate(&|v| {
                    v["dependencies"]["lockfiles"][0]["duplicates"][0]["versions"] =
                        json!(["1.0.0"]);
                }),
            ),
            (
                "ruta absoluta en el lockfile",
                mutate(&|v| {
                    v["dependencies"]["lockfiles"][0]["path"] = json!("/repo/Cargo.lock");
                }),
            ),
            (
                "bloque ausente",
                mutate(&|v| {
                    v.as_object_mut().unwrap().remove("dependencies");
                }),
            ),
        ];
        for (name, instance) in cases {
            assert!(
                !schema.is_valid(&instance),
                "el esquema debería rechazar: {name}"
            );
        }
    }

    #[test]
    fn req_15_the_secrets_block_validates_and_the_schema_rejects_its_deformations() {
        let schema = schema();
        let valid = parsed(&sample_with_secrets());
        assert_valid(&schema, &valid);
        assert_eq!(valid["secrets"]["findings"].as_array().unwrap().len(), 3);
        assert_eq!(
            valid["secrets"]["findings"][1]["masked"],
            json!("ghp_…[40]")
        );

        let mutate = |edit: &dyn Fn(&mut Value)| {
            let mut instance = valid.clone();
            edit(&mut instance);
            instance
        };
        let cases = [
            (
                "hallazgo sin masked",
                mutate(&|v| {
                    v["secrets"]["findings"][0]
                        .as_object_mut()
                        .unwrap()
                        .remove("masked");
                }),
            ),
            (
                "confianza desconocida",
                mutate(&|v| {
                    v["secrets"]["findings"][0]["confidence"] = json!("certain");
                }),
            ),
            (
                "campo adicional en el hallazgo",
                mutate(&|v| {
                    v["secrets"]["findings"][0]["value"] = json!("x");
                }),
            ),
            (
                "línea 0",
                mutate(&|v| {
                    v["secrets"]["findings"][0]["line"] = json!(0);
                }),
            ),
            (
                "ruta absoluta",
                mutate(&|v| {
                    v["secrets"]["findings"][0]["path"] = json!("/home/u/.env");
                }),
            ),
            (
                "resumen sin files_scanned",
                mutate(&|v| {
                    v["secrets"]["summary"]
                        .as_object_mut()
                        .unwrap()
                        .remove("files_scanned");
                }),
            ),
            (
                "contador negativo",
                mutate(&|v| {
                    v["secrets"]["summary"]["suppressed"] = json!(-1);
                }),
            ),
            (
                "bloque ausente",
                mutate(&|v| {
                    v.as_object_mut().unwrap().remove("secrets");
                }),
            ),
        ];
        for (name, instance) in cases {
            assert!(
                !schema.is_valid(&instance),
                "el esquema debería rechazar: {name}"
            );
        }
    }

    #[test]
    fn req_16_the_hygiene_block_validates_and_the_schema_rejects_its_deformations() {
        let schema = schema();
        let valid = parsed(&sample_with_hygiene());
        assert_valid(&schema, &valid);
        assert_eq!(valid["hygiene"]["checks"].as_array().unwrap().len(), 9);
        assert_eq!(
            valid["hygiene"]["checks"][8]["status"],
            json!("not_applicable")
        );
        assert_eq!(
            (
                valid["hygiene"]["earned"].as_u64(),
                valid["hygiene"]["possible"].as_u64()
            ),
            (Some(5), Some(8))
        );

        let mutate = |edit: &dyn Fn(&mut Value)| {
            let mut instance = valid.clone();
            edit(&mut instance);
            instance
        };
        let cases = [
            (
                "estado desconocido",
                mutate(&|v| {
                    v["hygiene"]["checks"][0]["status"] = json!("maybe");
                }),
            ),
            (
                "comprobación desconocida",
                mutate(&|v| {
                    v["hygiene"]["checks"][0]["id"] = json!("beauty");
                }),
            ),
            (
                "comprobación sin detail",
                mutate(&|v| {
                    v["hygiene"]["checks"][0]
                        .as_object_mut()
                        .unwrap()
                        .remove("detail");
                }),
            ),
            (
                "campo adicional",
                mutate(&|v| {
                    v["hygiene"]["checks"][0]["points"] = json!(1);
                }),
            ),
            (
                "porcentaje mayor que 100",
                mutate(&|v| {
                    v["hygiene"]["percent"] = json!(100.1);
                }),
            ),
            (
                "porcentaje negativo",
                mutate(&|v| {
                    v["hygiene"]["percent"] = json!(-1);
                }),
            ),
            (
                "sin earned",
                mutate(&|v| {
                    v["hygiene"].as_object_mut().unwrap().remove("earned");
                }),
            ),
            (
                "bloque ausente",
                mutate(&|v| {
                    v.as_object_mut().unwrap().remove("hygiene");
                }),
            ),
        ];
        for (name, instance) in cases {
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
        assert_eq!(value["schema_version"], json!(4));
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
        assert_eq!(keys.len(), 13);

        let text = render(&sample());
        let positions: Vec<_> = [
            "schema_version",
            "tool",
            "summary",
            "languages",
            "directories",
            "files",
            "top_functions",
            "markers",
            "skipped",
            "dependencies",
            "secrets",
            "hygiene",
            "history",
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
    fn req_11_complexity_is_serialized_per_file_in_the_summary_and_as_top_functions() {
        let value = parsed(&sample());
        let by_path = |path: &str| {
            value["files"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["path"] == path)
                .unwrap()
                .clone()
        };
        assert_eq!(
            by_path("src/main.rs")["complexity"],
            json!({"kind": "structural", "value": 7, "functions": 2,
                   "worst": {"name": "parse", "line": 12, "value": 5, "lines": 18,
                              "max_nesting": 3}, "partial": false})
        );
        assert_eq!(
            by_path("src/util/io.rs")["complexity"]["partial"],
            json!(true)
        );
        assert_eq!(
            by_path("web/app.js")["complexity"],
            json!({"kind": "approximate", "value": 7, "reason": "timeout"})
        );
        assert!(by_path("README.md").get("complexity").is_none());
        assert_eq!(
            value["summary"]["complexity"],
            json!({"structural_files": 2, "approximate_files": 1,
                   "structural_percent": 66.7, "partial_files": 1})
        );
        assert_eq!(
            value["top_functions"],
            json!([
                {"path": "src/main.rs", "name": "parse", "line": 12, "value": 5,
                 "lines": 18, "max_nesting": 3},
                {"path": "src/util/io.rs", "name": "read", "line": 4, "value": 3,
                 "lines": 14, "max_nesting": 2},
                {"path": "src/main.rs", "name": "run", "line": 30, "value": 2,
                 "lines": 12, "max_nesting": 2},
            ])
        );
    }

    #[test]
    fn req_11_an_empty_report_has_zero_percent_and_no_top_functions() {
        let value = parsed(&empty());
        assert_eq!(
            value["summary"]["complexity"]["structural_percent"],
            json!(0.0)
        );
        assert_eq!(value["top_functions"], json!([]));
        assert_valid(&schema(), &value);
    }

    #[test]
    fn req_11_every_approximation_reason_serializes_with_a_name_the_schema_accepts() {
        let schema = schema();
        for reason in ["no_grammar", "feature_disabled", "timeout"] {
            let mut value = parsed(&sample());
            value["files"][3]["complexity"]["reason"] = json!(reason);
            assert_valid(&schema, &value);
        }
    }

    #[test]
    fn req_11_the_schema_rejects_malformed_complexity() {
        let schema = schema();
        let valid = parsed(&sample());
        // Por orden de ruta: files[1] es src/main.rs (estructural) y files[3], web/app.js (aproximado).
        let mutate = |edit: &dyn Fn(&mut Value)| {
            let mut value = valid.clone();
            edit(&mut value);
            value
        };
        let cases = [
            (
                "tipo desconocido",
                mutate(&|v| v["files"][1]["complexity"]["kind"] = json!("exact")),
            ),
            (
                "valor negativo",
                mutate(&|v| v["files"][1]["complexity"]["value"] = json!(-1)),
            ),
            (
                "motivo desconocido",
                mutate(&|v| v["files"][3]["complexity"]["reason"] = json!("slow")),
            ),
            (
                "partial en un aproximado",
                mutate(&|v| v["files"][3]["complexity"]["partial"] = json!(false)),
            ),
            (
                "reason en un estructural",
                mutate(&|v| v["files"][1]["complexity"]["reason"] = json!("timeout")),
            ),
            (
                "worst con línea 0",
                mutate(&|v| v["files"][1]["complexity"]["worst"]["line"] = json!(0)),
            ),
            (
                "sin funciones",
                mutate(&|v| {
                    v["files"][1]["complexity"]
                        .as_object_mut()
                        .unwrap()
                        .remove("functions");
                }),
            ),
            (
                "propiedad añadida",
                mutate(&|v| v["files"][1]["complexity"]["extra"] = json!(1)),
            ),
            (
                "porcentaje superior a 100",
                mutate(&|v| v["summary"]["complexity"]["structural_percent"] = json!(100.1)),
            ),
            (
                "porcentaje negativo",
                mutate(&|v| v["summary"]["complexity"]["structural_percent"] = json!(-0.1)),
            ),
            (
                "resumen sin parciales",
                mutate(&|v| {
                    v["summary"]["complexity"]
                        .as_object_mut()
                        .unwrap()
                        .remove("partial_files");
                }),
            ),
            (
                "resumen ausente",
                mutate(&|v| {
                    v["summary"].as_object_mut().unwrap().remove("complexity");
                }),
            ),
            (
                "top_functions ausente",
                mutate(&|v| {
                    v.as_object_mut().unwrap().remove("top_functions");
                }),
            ),
            (
                "función con línea 0",
                mutate(&|v| v["top_functions"][0]["line"] = json!(0)),
            ),
            (
                "función sin max_nesting",
                mutate(&|v| {
                    v["top_functions"][0]
                        .as_object_mut()
                        .unwrap()
                        .remove("max_nesting");
                }),
            ),
            (
                "función con 0 líneas",
                mutate(&|v| v["top_functions"][0]["lines"] = json!(0)),
            ),
            (
                "función con max_nesting negativo",
                mutate(&|v| v["top_functions"][0]["max_nesting"] = json!(-1)),
            ),
            (
                "worst sin max_nesting",
                mutate(&|v| {
                    v["files"][1]["complexity"]["worst"]
                        .as_object_mut()
                        .unwrap()
                        .remove("max_nesting");
                }),
            ),
            (
                "worst con 0 líneas",
                mutate(&|v| v["files"][1]["complexity"]["worst"]["lines"] = json!(0)),
            ),
            (
                "función con ruta absoluta",
                mutate(&|v| v["top_functions"][0]["path"] = json!("/a.rs")),
            ),
            (
                "más de 20 funciones",
                mutate(&|v| {
                    let item = v["top_functions"][0].clone();
                    v["top_functions"] = json!(vec![item; 21]);
                }),
            ),
        ];
        assert!(schema.is_valid(&valid));
        for (name, instance) in cases {
            assert!(
                !schema.is_valid(&instance),
                "el esquema debería rechazar: {name}"
            );
        }
        // Veinte son el máximo permitido.
        let mut twenty = valid.clone();
        let item = twenty["top_functions"][0].clone();
        twenty["top_functions"] = json!(vec![item; 20]);
        assert!(schema.is_valid(&twenty));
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

    #[test]
    fn req_06_a_report_with_history_validates_against_the_schema() {
        let schema = schema();
        let value = parsed(&sample_with_history());
        assert_eq!(value["history"]["status"], json!("available"));
        assert_valid(&schema, &value);

        for reason in [
            "disabled",
            "not_a_repository",
            "git_not_found",
            "repository_unusable",
            "no_commits",
            "timed_out",
        ] {
            let mut unavailable = parsed(&sample());
            unavailable["history"] = json!({"status": "unavailable", "reason": reason});
            assert_valid(&schema, &unavailable);
        }
    }

    #[test]
    fn req_06_every_unavailable_reason_serializes_with_a_name_the_schema_accepts() {
        use debtscope_core::{History, UnavailableReason};
        let schema = schema();
        let expected = [
            (UnavailableReason::Disabled, "disabled"),
            (UnavailableReason::NotARepository, "not_a_repository"),
            (UnavailableReason::GitNotFound, "git_not_found"),
            (UnavailableReason::RepositoryUnusable, "repository_unusable"),
            (UnavailableReason::NoCommits, "no_commits"),
            (UnavailableReason::TimedOut, "timed_out"),
        ];
        for (reason, name) in expected {
            let mut report = sample();
            report.history = History::Unavailable { reason };
            let value = parsed(&report);
            assert_eq!(
                value["history"],
                json!({"status": "unavailable", "reason": name})
            );
            assert_valid(&schema, &value);
        }
        let mut unknown = parsed(&sample());
        unknown["history"] = json!({"status": "unavailable", "reason": "took_too_long"});
        assert!(!schema.is_valid(&unknown));
    }

    #[test]
    fn req_06_the_history_block_uses_the_published_names() {
        let value = parsed(&sample_with_history());
        let history = &value["history"];
        assert_eq!(history["window"]["reason"], json!("whole_history"));
        assert_eq!(history["window"]["half_life_days"], json!(90.0));
        assert_eq!(history["commits"]["used"], json!(12));
        let hotspot_of = |path: &str| {
            history["files"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["path"] == path)
                .unwrap()["hotspot"]
                .clone()
        };
        // `src/main.rs` tiene complejidad cognitiva; `web/app.js` solo aproximada.
        assert_eq!(
            hotspot_of("src/main.rs")["complexity"]["kind"],
            json!("structural")
        );
        assert_eq!(hotspot_of("src/main.rs")["complexity"]["value"], json!(7));
        assert_eq!(
            hotspot_of("web/app.js")["complexity"]["kind"],
            json!("approximate")
        );
        let hotspot = &history["files"][0]["hotspot"];
        assert!(hotspot["quadrant"].is_string() && hotspot["reason"].is_string());
        assert_eq!(history["coupling"]["pairs_total"], json!(1));
        assert_eq!(
            history["coupling"]["pairs"][0]["cross_directory"],
            json!(true)
        );
    }

    #[test]
    fn req_08_no_email_reaches_the_json_output() {
        let text = render(&sample_with_history());
        assert!(
            !text.contains("example.com") && !text.contains('@'),
            "{text}"
        );
    }

    #[test]
    fn req_04_the_schema_rejects_malformed_history_blocks() {
        let schema = schema();
        let valid = parsed(&sample_with_history());
        let mutate = |edit: &dyn Fn(&mut Value)| {
            let mut value = valid.clone();
            edit(&mut value);
            value
        };
        let cases = [
            (
                "propiedad añadida",
                mutate(&|v| v["history"]["extra"] = json!(1)),
            ),
            (
                "email en un autor",
                mutate(&|v| v["history"]["authors"]["top"][0]["email"] = json!("a@b.c")),
            ),
            (
                "percentil 1",
                mutate(&|v| v["history"]["files"][0]["hotspot"]["churn_percentile"] = json!(1.0)),
            ),
            (
                "percentil 0",
                mutate(&|v| {
                    v["history"]["files"][0]["hotspot"]["complexity_percentile"] = json!(0.0)
                }),
            ),
            (
                "score mayor que 1",
                mutate(&|v| v["history"]["files"][0]["hotspot"]["score"] = json!(1.5)),
            ),
            (
                "motivo de ventana desconocido",
                mutate(&|v| v["history"]["window"]["reason"] = json!("always")),
            ),
            (
                "estado desconocido",
                mutate(&|v| v["history"]["status"] = json!("maybe")),
            ),
            (
                "cuadrante desconocido",
                mutate(&|v| v["history"]["files"][0]["hotspot"]["quadrant"] = json!("hot")),
            ),
            (
                "complejidad como cadena",
                mutate(&|v| v["history"]["files"][0]["hotspot"]["complexity"] = json!("high")),
            ),
            (
                "tipo de complejidad desconocido",
                mutate(&|v| {
                    v["history"]["files"][0]["hotspot"]["complexity"]["kind"] = json!("guess")
                }),
            ),
            (
                "fecha mal formada",
                mutate(&|v| v["history"]["window"]["since"] = json!("2026-12-10")),
            ),
            (
                "vida media 0",
                mutate(&|v| v["history"]["window"]["half_life_days"] = json!(0)),
            ),
            (
                "ruta absoluta en el acoplamiento",
                mutate(&|v| v["history"]["coupling"]["pairs"][0]["a"] = json!("/etc/passwd")),
            ),
            (
                "grado mayor que 1",
                mutate(&|v| v["history"]["coupling"]["pairs"][0]["degree"] = json!(2)),
            ),
            (
                "bus factor 0",
                mutate(&|v| v["history"]["files"][0]["authors"]["bus_factor"] = json!(0)),
            ),
            (
                "sin historia",
                mutate(&|v| {
                    v.as_object_mut().unwrap().remove("history");
                }),
            ),
            (
                "no disponible con ventana",
                mutate(&|v| {
                    v["history"] =
                        json!({"status": "unavailable", "reason": "disabled", "window": {}})
                }),
            ),
        ];
        assert!(schema.is_valid(&valid));
        for (name, instance) in cases {
            assert!(
                !schema.is_valid(&instance),
                "el esquema debería rechazar: {name}"
            );
        }
    }

    #[test]
    fn req_06_the_json_text_with_history_matches_the_reference_snapshot() {
        insta::assert_snapshot!(render(&sample_with_history()));
    }
}
