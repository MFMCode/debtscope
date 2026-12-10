//! Arnés del corpus (F3-SC-22/23): cada archivo de `tests/corpus/<lenguaje>/`
//! lleva en sus dos primeras líneas, como comentario, los valores esperados.
//!
//! ```text
//! // expect: total=9 functions=1 nombre=9 <module>=1 partial=true
//! // rules: structural nesting
//! ```
//!
//! `total` es el valor del archivo, `functions` el número de funciones y cada
//! `nombre=valor` el de una unidad (las de valor 0 no aparecen en el informe).

// Sin ninguna gramática activa no se ejecuta ningún caso y los ayudantes quedan sin uso.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use debtscope_core::Structure;
use debtscope_structure::Grammar;
use debtscope_structure::engine::{Limits, analyze_grammar};

/// Reglas de la sección 1 de la spec y marcas auxiliares.
const RULES: &[&str] = &[
    "structural",
    "hybrid",
    "fundamental",
    "nesting",
    "sequences",
    "nested_functions",
    "no_count",
];

struct Case {
    path: PathBuf,
    total: u64,
    functions: Option<u32>,
    partial: bool,
    units: BTreeMap<String, u64>,
}

fn header(line: &str, key: &str, path: &Path) -> Vec<String> {
    let body = line.trim_start_matches("//").trim_start_matches('#').trim();
    let words = body
        .strip_prefix(key)
        .and_then(|rest| rest.strip_prefix(':'))
        .unwrap_or_else(|| panic!("{}: se esperaba `{key}:` en `{line}`", path.display()));
    words.split_whitespace().map(str::to_string).collect()
}

fn read_case(path: &Path) -> (Case, String) {
    let source = fs::read_to_string(path).unwrap();
    let mut lines = source.lines();
    let expect = header(lines.next().unwrap_or(""), "expect", path);
    let rules = header(lines.next().unwrap_or(""), "rules", path);
    assert!(!rules.is_empty(), "{}: sin reglas", path.display());
    for rule in &rules {
        assert!(
            RULES.contains(&rule.as_str()),
            "{}: regla `{rule}`",
            path.display()
        );
    }
    let mut case = Case {
        path: path.to_path_buf(),
        total: 0,
        functions: None,
        partial: false,
        units: BTreeMap::new(),
    };
    let mut has_total = false;
    for item in expect {
        let (name, value) = item
            .rsplit_once('=')
            .unwrap_or_else(|| panic!("{}: `{item}`", path.display()));
        match name {
            "total" => {
                case.total = value.parse().unwrap();
                has_total = true;
            }
            "functions" => case.functions = Some(value.parse().unwrap()),
            "partial" => case.partial = value.parse().unwrap(),
            unit => {
                case.units.insert(unit.to_string(), value.parse().unwrap());
            }
        }
    }
    assert!(has_total, "{}: falta total=", path.display());
    (case, source)
}

fn cases(language_dir: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(language_dir);
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "{} está vacío", dir.display());
    paths
}

fn check(path: &Path) {
    let (case, source) = read_case(path);
    let grammar = Grammar::for_path(&path.to_string_lossy())
        .unwrap_or_else(|| panic!("{}: extensión sin gramática", case.path.display()));
    let Structure::Parsed(result) = analyze_grammar(grammar, &source, &Limits::default()) else {
        panic!("{}: no se pudo analizar", case.path.display());
    };
    let name = case.path.display();
    assert_eq!(result.value, case.total, "{name}: total");
    assert_eq!(result.partial, case.partial, "{name}: partial");
    if let Some(functions) = case.functions {
        assert_eq!(result.functions, functions, "{name}: funciones");
    }
    for (unit, value) in &case.units {
        let found = result
            .top
            .iter()
            .find(|f| &f.name == unit)
            .map_or(0, |f| f.value);
        assert_eq!(found, *value, "{name}: unidad `{unit}`");
    }
}

#[test]
#[cfg(feature = "rust")]
fn req_10_rust_corpus_gives_the_expected_values() {
    for path in cases("rust") {
        check(&path);
    }
}

#[test]
#[cfg(feature = "python")]
fn req_10_python_corpus_gives_the_expected_values() {
    for path in cases("python") {
        check(&path);
    }
}

#[test]
#[cfg(feature = "typescript")]
fn req_10_typescript_corpus_gives_the_expected_values() {
    for path in cases("typescript") {
        check(&path);
    }
}

#[test]
#[cfg(feature = "javascript")]
fn req_10_javascript_corpus_gives_the_expected_values() {
    for path in cases("javascript") {
        check(&path);
    }
}

#[test]
#[cfg(feature = "java")]
fn req_10_java_corpus_gives_the_expected_values() {
    for path in cases("java") {
        check(&path);
    }
}

#[test]
#[cfg(feature = "kotlin")]
fn req_10_kotlin_corpus_gives_the_expected_values() {
    for path in cases("kotlin") {
        check(&path);
    }
}

#[test]
#[cfg(feature = "swift")]
fn req_10_swift_corpus_gives_the_expected_values() {
    for path in cases("swift") {
        check(&path);
    }
}
