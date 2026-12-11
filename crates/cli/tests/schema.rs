//! La salida real de la CLI cumple el esquema publicado en situaciones poco habituales
//! (esquema 4: dependencias, secretos e higiene).

mod common;

use std::fs;
use std::path::Path;

use common::run;
use serde_json::Value;
use tempfile::TempDir;

fn write(root: &Path, relative: &str, content: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn assert_valid(dir: &TempDir, extra: &[&str]) -> Value {
    let mut args = vec![
        "analyze",
        dir.path().to_str().unwrap(),
        "--no-history",
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    let result = run(&args, None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let report: Value = serde_json::from_str(&result.stdout).expect("JSON válido");
    let schema_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/report-schema.json");
    let schema: Value = serde_json::from_str(&fs::read_to_string(schema_path).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = validator
        .iter_errors(&report)
        .map(|e| e.to_string())
        .collect();
    assert!(
        errors.is_empty(),
        "no cumple el esquema:\n{}",
        errors.join("\n")
    );
    report
}

fn key() -> String {
    format!("npm_{}", "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8")
}

#[test]
fn req_16_an_empty_folder_and_a_folder_of_only_binaries_follow_the_schema() {
    let empty = TempDir::new().unwrap();
    let report = assert_valid(&empty, &[]);
    assert_eq!(report["secrets"]["summary"]["files_scanned"], 0);
    assert_eq!(
        report["dependencies"]["manifests"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let binaries = TempDir::new().unwrap();
    for i in 0..5 {
        let mut bytes = vec![0u8; 64];
        bytes.extend_from_slice(key().as_bytes());
        write(binaries.path(), &format!("b{i}.bin"), &bytes);
    }
    let report = assert_valid(&binaries, &[]);
    assert_eq!(report["secrets"]["summary"]["total"], 0);
}

#[test]
fn req_16_a_single_file_at_the_size_limit_and_one_over_it_follow_the_schema() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "big.txt", "a ".repeat(500_000).as_bytes());
    write(dir.path(), "bigger.rs", &vec![b'x'; 1_048_577]);
    let report = assert_valid(&dir, &[]);
    assert_eq!(report["secrets"]["summary"]["files_scanned"], 1);
}

#[test]
fn req_16_paths_with_unicode_spaces_and_a_key_still_give_valid_json_and_schema() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, &format!("notes/{}.md", key()), b"# x\n");
    write(
        root,
        "ñandú/ü ö/config.ini",
        format!("api_key = {}\n", key()).as_bytes(),
    );
    write(root, "docs/日本語.md", b"# titulo\n");
    write(
        root,
        "Cargo.toml",
        b"[package]\nname = \"a\"\n[dependencies]\nserde = \"1\"\n",
    );
    write(root, "Cargo.lock", b"version = 4\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\ndependencies = [\"serde\"]\n[[package]]\nname = \"serde\"\nversion = \"1.0.1\"\nsource = \"x\"\n[[package]]\nname = \"serde\"\nversion = \"1.0.2\"\nsource = \"x\"\n");
    write(
        root,
        "web/package.json",
        b"{\"dependencies\": {\"a\": \"^1\"}}",
    );
    write(root, "svc/requirements.txt", b"flask>=2\n");
    write(
        root,
        "app/build.gradle",
        b"dependencies { implementation 'g:a:1.+' }\n",
    );
    write(
        root,
        "ios/Package.swift",
        b".package(url: \"https://github.com/o/kit\", from: \"1.0.0\")\n",
    );
    write(root, "bad/package.json", b"{");
    let report = assert_valid(&dir, &[]);
    // Con una clave en una ruta, el JSON sale con la ruta enmascarada y sigue siendo válido.
    let text = report.to_string();
    assert!(!text.contains("aB3dE5gH7jK9"), "{text}");
    assert!(text.contains("npm_…["), "{text}");
    assert_eq!(
        report["dependencies"]["lockfiles"][0]["duplicates"][0]["name"],
        "serde"
    );
    let ecosystems = report["dependencies"]["summary"]["ecosystems"]
        .as_array()
        .unwrap();
    assert_eq!(ecosystems.len(), 5);
}

#[test]
fn req_16_hidden_files_and_include_tests_follow_the_schema() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), ".env", format!("TOKEN={}\n", key()).as_bytes());
    write(
        dir.path(),
        "tests/data.txt",
        format!("TOKEN={}\n", key()).as_bytes(),
    );
    write(dir.path(), ".hidden/a.rs", b"fn a() {}\n");
    for extra in [
        vec![],
        vec!["--hidden"],
        vec!["--include-tests"],
        vec!["--hidden", "--include-tests"],
    ] {
        assert_valid(&dir, &extra);
    }
}
