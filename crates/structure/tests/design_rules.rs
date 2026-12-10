//! Reglas de diseño del crate (F3-SC-23): el motor es independiente del lenguaje.

use std::fs;
use std::path::Path;

/// Lenguajes y gramáticas que el código del motor no debe nombrar.
const FORBIDDEN: &[&str] = &[
    "rust",
    "python",
    "typescript",
    "javascript",
    "ecmascript",
    "tsx",
    "jsx",
    "java",
    "kotlin",
    "swift",
];

/// Archivos del motor: formato de tabla, compilación y recorrido. `engine.rs`
/// se añade en la tarea del recorrido y a partir de ahí es obligatorio.
const ENGINE_FILES: &[&str] = &["table.rs", "compile.rs", "engine.rs"];
const REQUIRED_ENGINE_FILES: &[&str] = &["table.rs", "compile.rs"];

/// El código sin su módulo de pruebas (el primer `#[cfg(...)]` que menciona
/// `test`), que sí usa gramáticas concretas.
fn production_code(source: &str) -> &str {
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(") && trimmed.contains("test") {
            return &source[..offset];
        }
        offset += line.len();
    }
    source
}

/// Palabras prohibidas que aparecen, sin distinguir mayúsculas y como palabra
/// completa (`trust` no cuenta como `rust`).
fn forbidden_words(source: &str) -> Vec<String> {
    let mut found: Vec<String> = production_code(source)
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|word| FORBIDDEN.contains(&word.as_str()))
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn req_10_engine_source_names_no_language() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for name in ENGINE_FILES {
        let path = src.join(name);
        if !path.exists() {
            assert!(!REQUIRED_ENGINE_FILES.contains(name), "falta {name}");
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        assert_eq!(
            forbidden_words(&source),
            Vec::<String>::new(),
            "{name} nombra un lenguaje: va en una tabla, no en el motor"
        );
    }
}

#[test]
fn req_10_the_language_name_check_detects_violations_and_ignores_tests() {
    assert_eq!(forbidden_words("if lang == \"Python\" {}"), ["python"]);
    assert_eq!(forbidden_words("// para Rust y rust_table"), ["rust"]);
    assert_eq!(
        forbidden_words("x.TypeScript + kotlin"),
        ["kotlin", "typescript"]
    );
    assert!(forbidden_words("let trust = crusty;").is_empty());
    assert!(forbidden_words("fn a() {}\n#[cfg(test)]\nmod t { fn rust() {} }").is_empty());
    assert_eq!(
        forbidden_words("fn rust() {}\n#[cfg(test)]\nmod t {}"),
        ["rust"]
    );
    assert!(
        forbidden_words("fn a() {}\n#[cfg(all(test, feature = \"x\"))]\nmod t { fn rust() {} }")
            .is_empty()
    );
    assert_eq!(
        forbidden_words("#[cfg(feature = \"x\")]\nfn rust() {}"),
        ["rust"]
    );
}
