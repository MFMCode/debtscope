//! Pruebas de extremo a extremo del subcomando `report`: ejecutan el binario.

mod common;

use std::fs;
use std::path::Path;

use common::run;
use serde_json::{Value, json};
use tempfile::TempDir;

const SECRET_TEXT: &str = "contenido-que-no-debe-salir-en-un-error";

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn analyzed_json(jobs: &str) -> String {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "src/a.rs",
        "fn a(c: bool) { if c { } }\n// TODO: x\n",
    );
    write(dir.path(), "web/app.js", "let x = 1;\n");
    let result = run(
        &[
            "analyze",
            dir.path().to_str().unwrap(),
            "--format",
            "json",
            "--jobs",
            jobs,
        ],
        None,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    result.stdout
}

fn input(dir: &TempDir, content: &str) -> String {
    write(dir.path(), "in.json", content);
    dir.path().join("in.json").to_str().unwrap().to_string()
}

fn assert_fails_without_content(args: &[&str]) -> String {
    let result = run(args, None);
    assert_eq!(result.code, 1, "{}", result.stderr);
    assert!(
        result.stdout.is_empty(),
        "no debe escribir HTML: {}",
        result.stdout
    );
    assert!(result.stderr.starts_with("error: "), "{}", result.stderr);
    assert!(!result.stderr.contains(SECRET_TEXT), "{}", result.stderr);
    result.stderr
}

#[test]
fn req_17_report_turns_the_analyze_json_into_html_on_stdout() {
    let dir = TempDir::new().unwrap();
    let path = input(&dir, &analyzed_json("2"));
    let result = run(&["report", &path], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stderr.is_empty(), "{}", result.stderr);
    assert!(result.stdout.starts_with("<!DOCTYPE html>"));
    assert!(result.stdout.contains("<section id=\"hygiene\">"));
    assert!(!result.stdout.contains("<script"));
}

/// Un script con lógica a nivel de módulo: `<module>` es la función más compleja y no
/// tiene `lines`. Así falló el workflow de ejemplo sobre un repositorio real. Necesita
/// la gramática de Python: sin ella el archivo es aproximado y no hay `<module>`.
#[cfg(feature = "python")]
#[test]
fn req_17_report_accepts_a_module_level_script_as_the_most_complex_function() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "script.py",
        "import sys\nfor a in sys.argv:\n    if a:\n        print(a)\n",
    );
    let analyzed = run(
        &[
            "analyze",
            dir.path().to_str().unwrap(),
            "--format",
            "json",
            "--no-history",
        ],
        None,
    );
    assert_eq!(analyzed.code, 0, "{}", analyzed.stderr);
    let json: Value = serde_json::from_str(&analyzed.stdout).unwrap();
    assert_eq!(json["top_functions"][0]["name"], "<module>");
    assert!(json["top_functions"][0].get("lines").is_none());
    let out = TempDir::new().unwrap();
    let path = input(&out, &analyzed.stdout);
    let result = run(&["report", &path], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stdout.contains("&lt;module&gt;"));
}

#[test]
fn req_17_report_writes_the_file_with_output_and_nothing_to_stdout() {
    let dir = TempDir::new().unwrap();
    let path = input(&dir, &analyzed_json("2"));
    let out = dir.path().join("out.html");
    let result = run(&["report", &path, "-o", out.to_str().unwrap()], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stdout.is_empty());
    let html = fs::read_to_string(&out).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>") && html.contains("src/a.rs"));
    let on_stdout = run(&["report", &path], None).stdout;
    assert_eq!(html, on_stdout);
}

#[test]
fn req_17_the_html_does_not_depend_on_the_number_of_threads() {
    let dir = TempDir::new().unwrap();
    let one = input(&dir, &analyzed_json("1"));
    let html_one = run(&["report", &one], None).stdout;
    write(dir.path(), "in.json", &analyzed_json("8"));
    let html_eight = run(&["report", &one], None).stdout;
    assert!(!html_one.is_empty());
    assert_eq!(html_one, html_eight);
}

#[test]
fn req_17_report_rejects_invalid_json_without_echoing_it() {
    let dir = TempDir::new().unwrap();
    let path = input(&dir, &format!("{{\"a\": \"{SECRET_TEXT}\""));
    let stderr = assert_fails_without_content(&["report", &path]);
    assert!(stderr.contains("line 1"), "{stderr}");
    assert!(
        stderr.starts_with("error: cannot render the report: "),
        "{stderr}"
    );
}

#[test]
fn req_17_report_rejects_schema_3_a_missing_field_and_a_wrong_type() {
    let dir = TempDir::new().unwrap();
    let good: Value = serde_json::from_str(&analyzed_json("2")).unwrap();

    let mut old = good.clone();
    old["schema_version"] = json!(3);
    old["extra"] = json!(SECRET_TEXT);
    let path = input(&dir, &old.to_string());
    let stderr = assert_fails_without_content(&["report", &path]);
    assert!(stderr.contains("schema_version"), "{stderr}");

    let mut missing = good.clone();
    missing["summary"].as_object_mut().unwrap().remove("code");
    let path = input(&dir, &missing.to_string());
    let stderr = assert_fails_without_content(&["report", &path]);
    assert!(stderr.contains("summary.code"), "{stderr}");

    let mut wrong = good;
    wrong["summary"]["code"] = json!(SECRET_TEXT);
    let path = input(&dir, &wrong.to_string());
    let stderr = assert_fails_without_content(&["report", &path]);
    assert!(stderr.contains("summary.code"), "{stderr}");
}

#[test]
fn req_17_report_fails_cleanly_on_a_missing_directory_non_utf8_or_huge_input() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("nope.json");
    assert_fails_without_content(&["report", missing.to_str().unwrap()]);
    assert_fails_without_content(&["report", dir.path().to_str().unwrap()]);

    let binary = dir.path().join("bin.json");
    fs::write(&binary, [0x7b, 0xff, 0xfe, 0x7d]).unwrap();
    let stderr = assert_fails_without_content(&["report", binary.to_str().unwrap()]);
    assert!(stderr.contains("UTF-8 or UTF-16"), "{stderr}");

    let huge = dir.path().join("huge.json");
    fs::File::create(&huge)
        .unwrap()
        .set_len(64 * 1024 * 1024 + 1)
        .unwrap();
    let stderr = assert_fails_without_content(&["report", huge.to_str().unwrap()]);
    assert!(stderr.contains("64 MiB"), "{stderr}");
}

#[test]
fn req_17_a_failed_report_does_not_create_the_output_file() {
    let dir = TempDir::new().unwrap();
    let path = input(&dir, "no es json");
    let out = dir.path().join("out.html");
    let result = run(&["report", &path, "-o", out.to_str().unwrap()], None);
    assert_eq!(result.code, 1);
    assert!(!out.exists());
}

#[test]
fn req_17_an_unwritable_output_is_an_error() {
    let dir = TempDir::new().unwrap();
    let path = input(&dir, &analyzed_json("2"));
    let result = run(&["report", &path, "-o", dir.path().to_str().unwrap()], None);
    assert_eq!(result.code, 1);
    assert!(
        result.stderr.contains("could not write"),
        "{}",
        result.stderr
    );
}

#[test]
fn req_17_report_masks_a_fixed_format_key_planted_in_a_path() {
    let dir = TempDir::new().unwrap();
    // Partido en dos para que el archivo no contenga un literal con forma de secreto.
    let key = format!("{}{}", "AKIA", "Q7XK2MZP5WRT4HVB");
    let mut report: Value = serde_json::from_str(&analyzed_json("2")).unwrap();
    report["files"][0]["path"] = json!(format!("src/{key}.rs"));
    let path = input(&dir, &report.to_string());
    let result = run(&["report", &path], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(!result.stdout.contains(&key), "la clave salió entera");
}

#[test]
fn req_17_help_lists_the_report_subcommand() {
    let top = run(&["--help"], None);
    assert!(top.stdout.contains("report"), "{}", top.stdout);
    let help = run(&["report", "--help"], None);
    assert_eq!(help.code, 0);
    assert!(help.stdout.contains("--output") && help.stdout.contains("HTML"));
}

fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    let mut out = if big_endian {
        vec![0xFE, 0xFF]
    } else {
        vec![0xFF, 0xFE]
    };
    for unit in text.encode_utf16() {
        let bytes = if big_endian {
            unit.to_be_bytes()
        } else {
            unit.to_le_bytes()
        };
        out.extend(bytes);
    }
    out
}

#[test]
fn req_17_report_reads_json_saved_by_windows_powershell_as_utf16_or_with_a_bom() {
    let dir = TempDir::new().unwrap();
    let json = analyzed_json("2");
    let reference = run(&["report", &input(&dir, &json)], None).stdout;
    assert!(reference.starts_with("<!DOCTYPE html>"));

    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend(json.as_bytes());
    for (name, bytes) in [
        ("bom.json", with_bom),
        ("le.json", utf16(&json, false)),
        ("be.json", utf16(&json, true)),
    ] {
        let path = dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        let result = run(&["report", path.to_str().unwrap()], None);
        assert_eq!(result.code, 0, "{name}: {}", result.stderr);
        assert_eq!(result.stdout, reference, "{name}");
    }
}

#[test]
fn req_17_a_truncated_utf16_file_is_an_error_without_content() {
    let dir = TempDir::new().unwrap();
    let mut bytes = utf16(&format!("{{\"a\": \"{SECRET_TEXT}\"}}"), false);
    bytes.pop();
    let path = dir.path().join("cut.json");
    fs::write(&path, bytes).unwrap();
    let stderr = assert_fails_without_content(&["report", path.to_str().unwrap()]);
    assert!(stderr.contains("UTF-8 or UTF-16"), "{stderr}");
}
