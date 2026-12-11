//! F4-SC-17: ninguna salida contiene una clave entera ni un fragmento suyo de 8 o más
//! caracteres seguidos que no sea el prefijo fijo, ni siquiera cuando la clave aparece en
//! una ruta, en el nombre de una dependencia, en un comentario o en un mensaje de error.
//! Las claves se fabrican por partes.

mod common;

use std::fs;
use std::path::Path;

use common::run;
use debtscope_secrets::RULES;
use serde_json::Value;
use tempfile::TempDir;

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn key(index: usize, seed: usize) -> String {
    let rule = &RULES[index];
    let sample: Vec<char> = rule.sample.chars().collect();
    let body: String = (0..rule.length)
        .map(|i| sample[(i * 7 + 3 + seed) % sample.len()])
        .collect();
    format!("{}{body}", rule.prefixes[0])
}

fn private_key_block() -> String {
    let line: String = (0..64)
        .map(|i| {
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".as_bytes()
                [(i * 5 + 1) % 64] as char
        })
        .collect();
    format!("-----BEGIN RSA PRIVATE KEY-----\n{line}\n{line}\n-----END RSA PRIVATE KEY-----\n")
}

/// Todas las ventanas de 8 caracteres del cuerpo de una clave (sin su prefijo fijo).
fn fragments(rule: usize, key: &str) -> Vec<String> {
    let body: Vec<char> = key[RULES[rule].prefix_len()..].chars().collect();
    body.windows(8).map(|w| w.iter().collect()).collect()
}

fn assert_no_fragment(output: &str, keys: &[(usize, String)], which: &str) {
    for (rule, key) in keys {
        assert!(
            !output.contains(key.as_str()),
            "{which}: la clave de {} sale entera",
            RULES[*rule].id
        );
        for fragment in fragments(*rule, key) {
            assert!(
                !output.contains(&fragment),
                "{which}: un fragmento de la clave de {} ({fragment})",
                RULES[*rule].id
            );
        }
    }
}

/// Un repositorio con una clave de cada regla en el contenido, más la clave de GitHub en una
/// ruta, en el nombre de una dependencia, en un comentario y en el nombre de una carpeta con
/// un manifiesto roto.
fn repository() -> (TempDir, Vec<(usize, String)>) {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let mut keys = Vec::new();
    for index in 0..RULES.len() {
        let k = key(index, index);
        write(
            root,
            &format!("config/{index}.env"),
            &format!("token = \"{k}\"\n"),
        );
        keys.push((index, k));
    }
    write(root, "deploy/id_rsa", &private_key_block());

    let in_path = key(1, 20);
    write(root, &format!("notes/{in_path}.txt"), "nothing here\n");
    let in_dependency = key(6, 21);
    write(
        root,
        "web/package.json",
        &format!("{{\"dependencies\": {{\"{in_dependency}\": \"1.0.0\"}}}}"),
    );
    let in_comment = key(0, 22);
    write(
        root,
        "src/main.rs",
        &format!("fn main() {{}} // TODO rotate {in_comment}\n"),
    );
    let in_error = key(5, 23);
    write(root, &format!("{in_error}/package.json"), "{ broken");
    keys.extend([
        (1, in_path),
        (6, in_dependency),
        (0, in_comment),
        (5, in_error),
    ]);
    (dir, keys)
}

#[test]
fn req_15_no_output_contains_a_key_or_a_fragment_of_eight_characters_of_it() {
    let (dir, keys) = repository();
    let path = dir.path().to_str().unwrap();
    let terminal = run(&["analyze", path, "--no-history"], None);
    let json = run(&["analyze", path, "--no-history", "--format", "json"], None);
    assert_eq!(terminal.code, 0, "{}", terminal.stderr);
    assert_eq!(json.code, 0, "{}", json.stderr);
    assert_no_fragment(&terminal.stdout, &keys, "terminal");
    assert_no_fragment(&json.stdout, &keys, "json");
    assert_no_fragment(&terminal.stderr, &keys, "stderr");
    assert_no_fragment(&json.stderr, &keys, "stderr json");

    // Cada regla aparece, con regla, confianza, ruta, línea y valor enmascarado.
    let report: Value = serde_json::from_str(&json.stdout).unwrap();
    let findings = report["secrets"]["findings"].as_array().unwrap();
    let rules: std::collections::BTreeSet<&str> = findings
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    for rule in RULES {
        assert!(rules.contains(rule.id), "falta {}", rule.id);
    }
    assert!(rules.contains("private_key"));
    for finding in findings {
        assert!(finding["masked"].as_str().unwrap().contains('…'));
        assert_eq!(finding["confidence"], "high");
        assert!(finding["line"].as_u64().unwrap() >= 1);
    }
    let rsa = findings
        .iter()
        .find(|f| f["rule"] == "private_key")
        .unwrap();
    assert_eq!(rsa["masked"], "RSA PRIVATE KEY block…[3 lines]");
    assert!(terminal.stdout.contains("Secrets: "), "{}", terminal.stdout);
}

#[test]
fn req_15_a_key_in_the_path_of_a_fatal_error_is_masked_on_stderr() {
    let key = key(1, 30);
    let missing = format!("/nonexistent-debtscope-dir/{key}");
    let result = run(&["analyze", &missing, "--no-history"], None);
    assert_eq!(result.code, 1);
    assert!(
        result.stderr.contains("no such file or directory"),
        "{}",
        result.stderr
    );
    assert_no_fragment(&result.stderr, &[(1, key)], "stderr");
    assert!(result.stderr.contains("ghp_…["), "{}", result.stderr);
}

#[test]
fn req_15_include_tests_adds_the_findings_of_test_files() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "tests/data.txt",
        &format!("k = {}\n", key(6, 1)),
    );
    write(dir.path(), "src/a.txt", &format!("k = {}\n", key(6, 2)));
    let path = dir.path().to_str().unwrap();
    let count = |extra: &[&str]| {
        let mut args = vec!["analyze", path, "--no-history", "--format", "json"];
        args.extend_from_slice(extra);
        let report: Value = serde_json::from_str(&run(&args, None).stdout).unwrap();
        report["secrets"]["summary"]["total"].as_u64().unwrap()
    };
    assert_eq!(count(&[]), 1);
    assert_eq!(count(&["--include-tests"]), 2);
}
