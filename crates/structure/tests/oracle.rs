//! Oráculo de los ejemplos publicados (F3-SC-22): los totales son los del
//! documento de SonarSource (versión 1.7); el código del corpus es propio.
//!
//! Cada fila dice en qué archivo y función del corpus vive el ejemplo en cada
//! lenguaje. El valor se calcula al ejecutar y se compara con el publicado, sin
//! pasar por la cabecera `expect` del archivo.

// Sin ninguna gramática activa no se ejecuta ninguna comprobación de valores.
#![allow(dead_code, unused_imports)]

use std::fs;
use std::path::Path;

use debtscope_core::Structure;
use debtscope_structure::Grammar;
use debtscope_structure::engine::{Limits, analyze_grammar};

struct Entry {
    example: &'static str,
    /// Total publicado.
    total: u64,
    /// Carpeta del corpus.
    language: &'static str,
    file: &'static str,
    function: &'static str,
}

const fn entry(
    example: &'static str,
    total: u64,
    language: &'static str,
    file: &'static str,
    function: &'static str,
) -> Entry {
    Entry {
        example,
        total,
        language,
        file,
        function,
    }
}

/// Ejemplos y lenguajes en los que la spec exige reproducirlos.
const EXPECTED: &[(&str, &[&str])] = &[
    (
        "getWords",
        &["rust", "python", "typescript", "java", "kotlin", "swift"],
    ),
    (
        "sumOfPrimes",
        &["rust", "python", "typescript", "java", "kotlin", "swift"],
    ),
    (
        "myMethod",
        &["rust", "python", "typescript", "java", "kotlin", "swift"],
    ),
    (
        "myMethod2",
        &["rust", "python", "typescript", "java", "kotlin", "swift"],
    ),
    (
        "myMethod2 dentro de #if",
        &["rust", "python", "typescript", "java", "kotlin", "swift"],
    ),
    (
        "secuencia de cuatro",
        &["rust", "python", "typescript", "java", "kotlin", "swift"],
    ),
    (
        "secuencia de tres",
        &["rust", "python", "typescript", "java", "kotlin", "swift"],
    ),
    (
        "overriddenSymbolFrom",
        &["rust", "python", "typescript", "java"],
    ),
    ("addVersion", &["rust", "python", "typescript", "java"]),
    ("toRegexp", &["rust", "python", "typescript", "java"]),
    ("save", &["typescript", "javascript"]),
];

const PUBLISHED: &[Entry] = &[
    entry("getWords", 1, "rust", "match.rs", "get_words"),
    entry("sumOfPrimes", 7, "rust", "labels.rs", "sum_of_primes"),
    entry("myMethod", 9, "rust", "nested.rs", "nested"),
    entry("myMethod2", 2, "rust", "closures.rs", "plain"),
    entry("myMethod2 dentro de #if", 4, "rust", "closures.rs", "in_if"),
    entry(
        "secuencia de cuatro",
        4,
        "rust",
        "sequences.rs",
        "mixed_long",
    ),
    entry("secuencia de tres", 3, "rust", "sequences.rs", "negated"),
    entry(
        "overriddenSymbolFrom",
        19,
        "rust",
        "published.rs",
        "find_provider",
    ),
    entry("addVersion", 35, "rust", "published.rs", "publish_entry"),
    entry("toRegexp", 20, "rust", "published.rs", "translate_mask"),
    entry("getWords", 1, "python", "match.py", "get_words"),
    // Python no tiene saltos con etiqueta: 6 y no 7.
    entry("sumOfPrimes", 6, "python", "labels.py", "sum_of_primes"),
    entry("myMethod", 9, "python", "nested.py", "nested"),
    entry("myMethod2", 2, "python", "closures.py", "plain"),
    entry(
        "myMethod2 dentro de #if",
        4,
        "python",
        "closures.py",
        "in_if",
    ),
    entry(
        "secuencia de cuatro",
        4,
        "python",
        "sequences.py",
        "mixed_long",
    ),
    entry("secuencia de tres", 3, "python", "sequences.py", "negated"),
    entry(
        "overriddenSymbolFrom",
        19,
        "python",
        "published.py",
        "find_provider",
    ),
    entry("addVersion", 35, "python", "published.py", "publish_entry"),
    entry("toRegexp", 20, "python", "published.py", "translate_mask"),
    entry("getWords", 1, "typescript", "switch.ts", "getWords"),
    entry("sumOfPrimes", 7, "typescript", "labels.ts", "sumOfPrimes"),
    entry("myMethod", 9, "typescript", "nested.ts", "nested"),
    entry("myMethod2", 2, "typescript", "closures.ts", "plain"),
    entry(
        "myMethod2 dentro de #if",
        4,
        "typescript",
        "closures.ts",
        "in_if",
    ),
    entry(
        "secuencia de cuatro",
        4,
        "typescript",
        "sequences.ts",
        "mixed_long",
    ),
    entry(
        "secuencia de tres",
        3,
        "typescript",
        "sequences.ts",
        "negated",
    ),
    entry(
        "overriddenSymbolFrom",
        19,
        "typescript",
        "published.ts",
        "findProvider",
    ),
    entry(
        "addVersion",
        35,
        "typescript",
        "published.ts",
        "publishEntry",
    ),
    entry(
        "toRegexp",
        20,
        "typescript",
        "published.ts",
        "translateMask",
    ),
    entry("getWords", 1, "java", "Switch.java", "getWords"),
    entry("sumOfPrimes", 7, "java", "Labels.java", "sumOfPrimes"),
    entry("myMethod", 9, "java", "Nested.java", "nested"),
    entry("myMethod2", 2, "java", "Closures.java", "plain"),
    entry(
        "myMethod2 dentro de #if",
        4,
        "java",
        "Closures.java",
        "in_if",
    ),
    entry(
        "secuencia de cuatro",
        4,
        "java",
        "Sequences.java",
        "mixed_long",
    ),
    entry("secuencia de tres", 3, "java", "Sequences.java", "negated"),
    entry(
        "overriddenSymbolFrom",
        19,
        "java",
        "Published.java",
        "findProvider",
    ),
    entry("addVersion", 35, "java", "Published.java", "publishEntry"),
    entry("toRegexp", 20, "java", "Published.java", "translateMask"),
    entry("getWords", 1, "kotlin", "When.kt", "getWords"),
    entry("sumOfPrimes", 7, "kotlin", "Labels.kt", "sumOfPrimes"),
    entry("myMethod", 9, "kotlin", "Nested.kt", "nested"),
    entry("myMethod2", 2, "kotlin", "Closures.kt", "plain"),
    entry(
        "myMethod2 dentro de #if",
        4,
        "kotlin",
        "Closures.kt",
        "in_if",
    ),
    entry(
        "secuencia de cuatro",
        4,
        "kotlin",
        "Sequences.kt",
        "mixed_long",
    ),
    entry("secuencia de tres", 3, "kotlin", "Sequences.kt", "negated"),
    entry("getWords", 1, "swift", "Switch.swift", "getWords"),
    entry("sumOfPrimes", 7, "swift", "Labels.swift", "sumOfPrimes"),
    entry("myMethod", 9, "swift", "Nested.swift", "nested"),
    entry("myMethod2", 2, "swift", "Closures.swift", "plain"),
    entry(
        "myMethod2 dentro de #if",
        4,
        "swift",
        "Closures.swift",
        "in_if",
    ),
    entry(
        "secuencia de cuatro",
        4,
        "swift",
        "Sequences.swift",
        "mixed_long",
    ),
    entry(
        "secuencia de tres",
        3,
        "swift",
        "Sequences.swift",
        "negated",
    ),
    entry("save", 20, "typescript", "published.ts", "persist"),
    entry("save", 20, "javascript", "published.js", "persist"),
];

fn value_in_corpus(entry: &Entry) -> u64 {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(entry.language)
        .join(entry.file);
    let source = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let grammar = Grammar::for_path(entry.file).unwrap();
    let Structure::Parsed(result) = analyze_grammar(grammar, &source, &Limits::default()) else {
        panic!("{}: no se pudo analizar", path.display());
    };
    assert!(!result.partial, "{}: errores de sintaxis", path.display());
    result
        .top
        .iter()
        .find(|f| f.name == entry.function)
        .unwrap_or_else(|| panic!("{}: sin la función {}", path.display(), entry.function))
        .value
}

fn check_language(language: &str) {
    let mut checked = 0;
    for entry in PUBLISHED.iter().filter(|e| e.language == language) {
        assert_eq!(
            value_in_corpus(entry),
            entry.total,
            "{} en {language} ({})",
            entry.example,
            entry.function
        );
        checked += 1;
    }
    assert!(checked > 0, "{language}: sin ejemplos");
}

#[test]
fn req_10_every_published_example_has_an_entry_in_each_required_language() {
    for (example, languages) in EXPECTED {
        for language in *languages {
            let found = PUBLISHED
                .iter()
                .filter(|e| e.example == *example && e.language == *language)
                .count();
            assert_eq!(found, 1, "{example} en {language}");
        }
    }
    for entry in PUBLISHED {
        let (_, languages) = EXPECTED
            .iter()
            .find(|(example, _)| *example == entry.example)
            .unwrap_or_else(|| panic!("ejemplo desconocido: {}", entry.example));
        assert!(languages.contains(&entry.language), "{}", entry.example);
    }
}

#[test]
fn req_10_the_published_totals_are_the_ones_of_the_paper() {
    let published = |example: &str| {
        let mut totals: Vec<u64> = PUBLISHED
            .iter()
            .filter(|e| e.example == example)
            .map(|e| e.total)
            .collect();
        totals.sort_unstable();
        totals.dedup();
        totals
    };
    assert_eq!(published("getWords"), [1]);
    // 7 con etiquetas y 6 en Python, que no las tiene.
    assert_eq!(published("sumOfPrimes"), [6, 7]);
    assert_eq!(published("myMethod"), [9]);
    assert_eq!(published("myMethod2"), [2]);
    assert_eq!(published("myMethod2 dentro de #if"), [4]);
    assert_eq!(published("secuencia de cuatro"), [4]);
    assert_eq!(published("secuencia de tres"), [3]);
    assert_eq!(published("overriddenSymbolFrom"), [19]);
    assert_eq!(published("addVersion"), [35]);
    assert_eq!(published("toRegexp"), [20]);
    assert_eq!(published("save"), [20]);
}

#[test]
#[cfg(feature = "rust")]
fn req_10_rust_gives_the_published_totals() {
    check_language("rust");
}

#[test]
#[cfg(feature = "python")]
fn req_10_python_gives_the_published_totals() {
    check_language("python");
}

#[test]
#[cfg(feature = "typescript")]
fn req_10_typescript_gives_the_published_totals() {
    check_language("typescript");
}

#[test]
#[cfg(feature = "javascript")]
fn req_10_javascript_gives_the_published_totals() {
    check_language("javascript");
}

#[test]
#[cfg(feature = "java")]
fn req_10_java_gives_the_published_totals() {
    check_language("java");
}

#[test]
#[cfg(feature = "kotlin")]
fn req_10_kotlin_gives_the_published_totals() {
    check_language("kotlin");
}

#[test]
#[cfg(feature = "swift")]
fn req_10_swift_gives_the_published_totals() {
    check_language("swift");
}

/// Los ejemplos de Kotlin y Swift de F3-SC-24, escritos en la propia spec. Se comprueban
/// aquí con sus totales de la spec, sin pasar por la cabecera `expect` de sus archivos.
#[test]
fn req_10_the_kotlin_and_swift_examples_of_the_spec_give_five_and_seven() {
    let examples = [
        (Grammar::Kotlin, "kotlin", "Shapes.kt", "k", 5),
        (Grammar::Swift, "swift", "Shapes.swift", "s", 7),
    ];
    for (grammar, language, file, function, total) in examples {
        if grammar.language().is_none() {
            continue;
        }
        let entry = entry("F3-SC-24", total, language, file, function);
        assert_eq!(value_in_corpus(&entry), total, "{file}");
    }
}
