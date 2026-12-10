//! Completitud del corpus (F3-SC-23): cada lenguaje con tabla tiene al menos un
//! caso para cada regla de la sección 1 de la spec, y no hay carpetas ni
//! archivos huérfanos.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use debtscope_structure::Grammar;
use debtscope_structure::tables::table_for;

/// Las reglas de la sección 1: estructural, híbrida, fundamental, nivel,
/// secuencias, funciones anidadas y lo que no suma.
const RULES: &[&str] = &[
    "structural",
    "hybrid",
    "fundamental",
    "nesting",
    "sequences",
    "nested_functions",
    "no_count",
];

/// La carpeta del corpus de una gramática. La coincidencia es exhaustiva a
/// propósito: añadir una gramática obliga a decidir dónde va su corpus.
fn corpus_dir(grammar: Grammar) -> &'static str {
    match grammar {
        Grammar::Rust => "rust",
        Grammar::Python => "python",
        Grammar::TypeScript | Grammar::Tsx => "typescript",
        Grammar::JavaScript => "javascript",
        Grammar::Java => "java",
        Grammar::Kotlin => "kotlin",
        Grammar::Swift => "swift",
    }
}

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn files(dir: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(corpus_root().join(dir)) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.map(|e| e.unwrap().path()).collect();
    paths.sort();
    paths
}

/// Las etiquetas de la línea `rules:` de un archivo del corpus.
fn rules_of(path: &Path) -> Vec<String> {
    let text = fs::read_to_string(path).unwrap();
    let line = text.lines().nth(1).unwrap_or("");
    let body = line.trim_start_matches("//").trim_start_matches('#').trim();
    body.strip_prefix("rules:")
        .unwrap_or_else(|| panic!("{}: falta `rules:` en la segunda línea", path.display()))
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

/// Las reglas que no cubre ningún caso.
fn missing_rules(covered: &BTreeSet<String>) -> Vec<&'static str> {
    RULES
        .iter()
        .copied()
        .filter(|rule| !covered.contains(*rule))
        .collect()
}

#[test]
fn req_10_every_language_with_a_table_covers_every_rule_of_the_spec() {
    let mut languages = 0;
    for grammar in Grammar::ALL {
        if table_for(grammar).is_none() {
            continue;
        }
        languages += 1;
        let dir = corpus_dir(grammar);
        let covered: BTreeSet<String> = files(dir).iter().flat_map(|p| rules_of(p)).collect();
        assert_eq!(
            missing_rules(&covered),
            Vec::<&str>::new(),
            "{dir}: reglas sin ningún caso de corpus"
        );
    }
    // Tras el hito 3.2 todas las gramáticas tienen tabla y, por tanto, corpus completo.
    assert_eq!(languages, Grammar::ALL.len());
}

#[test]
fn req_10_the_completeness_check_fails_for_a_language_without_cases() {
    assert_eq!(missing_rules(&BTreeSet::new()), RULES);
    let partial: BTreeSet<String> = ["structural", "hybrid", "nesting"]
        .map(String::from)
        .into_iter()
        .collect();
    assert_eq!(
        missing_rules(&partial),
        ["fundamental", "sequences", "nested_functions", "no_count"]
    );
    let all: BTreeSet<String> = RULES.iter().map(|r| r.to_string()).collect();
    assert!(missing_rules(&all).is_empty());
}

#[test]
fn req_10_every_corpus_file_lives_in_the_folder_of_its_grammar() {
    let known: BTreeSet<&str> = Grammar::ALL.iter().map(|g| corpus_dir(*g)).collect();
    for dir in fs::read_dir(corpus_root()).unwrap() {
        let dir = dir.unwrap().path();
        let name = dir.file_name().unwrap().to_str().unwrap().to_string();
        assert!(known.contains(name.as_str()), "carpeta huérfana: {name}");
        for file in files(&name) {
            let grammar = Grammar::for_path(&file.to_string_lossy())
                .unwrap_or_else(|| panic!("{}: extensión sin gramática", file.display()));
            assert_eq!(corpus_dir(grammar), name, "{}", file.display());
        }
    }
}

#[test]
fn req_10_every_extension_of_a_grammar_has_a_corpus_case() {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for dir in ["rust", "python", "typescript", "javascript"] {
        for file in files(dir) {
            let extension = file.extension().unwrap().to_str().unwrap().to_string();
            seen.insert((dir.to_string(), extension));
        }
    }
    let expected = [
        ("rust", "rs"),
        ("python", "py"),
        ("typescript", "ts"),
        ("typescript", "mts"),
        ("typescript", "cts"),
        ("typescript", "tsx"),
        ("javascript", "js"),
        ("javascript", "mjs"),
        ("javascript", "cjs"),
        ("javascript", "jsx"),
    ];
    for (dir, extension) in expected {
        assert!(
            seen.contains(&(dir.to_string(), extension.to_string())),
            "sin caso para .{extension}"
        );
    }
}
