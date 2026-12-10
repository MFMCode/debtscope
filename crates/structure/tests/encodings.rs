//! Archivos reales con BOM, finales de línea de Windows, *shebang* y tabulaciones:
//! se analizan igual que sin ellos, sin quedar marcados como parciales.

// Sin ninguna gramática activa no se ejecuta ninguna comprobación.
#![allow(dead_code, unused_imports)]

use debtscope_core::Structure;
use debtscope_structure::Grammar;
use debtscope_structure::engine::{Limits, analyze_grammar};

fn value(grammar: Grammar, source: &str) -> (u64, bool, Vec<(String, u32)>) {
    match analyze_grammar(grammar, source, &Limits::default()) {
        Structure::Parsed(p) => (
            p.value,
            p.partial,
            p.top.iter().map(|f| (f.name.clone(), f.line)).collect(),
        ),
        other => panic!("{other:?}"),
    }
}

/// Cada gramática con un archivo mínimo cuyo valor es 1 y la función `a` en la línea 1.
fn samples() -> Vec<(Grammar, &'static str)> {
    // Cada elemento existe solo con su *feature*; sin ninguna, la lista queda vacía.
    let samples: [(Grammar, &'static str); _] = [
        #[cfg(feature = "rust")]
        (Grammar::Rust, "fn a(c: bool) {\n    if c { }\n}\n"),
        #[cfg(feature = "python")]
        (Grammar::Python, "def a(c):\n    if c:\n        pass\n"),
        #[cfg(feature = "typescript")]
        (
            Grammar::TypeScript,
            "function a(c: boolean) {\n  if (c) { }\n}\n",
        ),
        #[cfg(feature = "typescript")]
        (Grammar::Tsx, "function a(c: boolean) {\n  if (c) { }\n}\n"),
        #[cfg(feature = "javascript")]
        (Grammar::JavaScript, "function a(c) {\n  if (c) { }\n}\n"),
        #[cfg(feature = "java")]
        (
            Grammar::Java,
            "class K { void a(boolean c) {\n    if (c) { }\n} }\n",
        ),
        #[cfg(feature = "kotlin")]
        (Grammar::Kotlin, "fun a(c: Boolean) {\n    if (c) { }\n}\n"),
        #[cfg(feature = "swift")]
        (Grammar::Swift, "func a(_ c: Bool) {\n    if c { }\n}\n"),
    ];
    samples.to_vec()
}

#[test]
fn req_18_a_leading_bom_does_not_change_the_result() {
    for (grammar, source) in samples() {
        let plain = value(grammar, source);
        assert_eq!(plain, (1, false, vec![("a".to_string(), 1)]), "{grammar:?}");
        assert_eq!(
            value(grammar, &format!("\u{feff}{source}")),
            plain,
            "{grammar:?}"
        );
    }
}

#[test]
fn req_18_windows_line_endings_do_not_change_the_result() {
    for (grammar, source) in samples() {
        assert_eq!(
            value(grammar, &source.replace('\n', "\r\n")),
            value(grammar, source),
            "{grammar:?}"
        );
    }
}

#[test]
fn req_18_a_shebang_line_is_accepted_and_shifts_the_lines_by_one() {
    for (grammar, source) in samples() {
        let (expected, comment) = match grammar {
            Grammar::Rust | Grammar::Python | Grammar::JavaScript => (1, "#!/usr/bin/env run\n"),
            // TypeScript no admite *shebang* en todas las posiciones; se prueba solo donde es de uso común.
            _ => continue,
        };
        let (value, partial, top) = value(grammar, &format!("{comment}{source}"));
        assert_eq!((value, partial), (expected, false), "{grammar:?}");
        assert_eq!(top, vec![("a".to_string(), 2)], "{grammar:?}");
    }
}

#[test]
#[cfg(feature = "python")]
fn req_18_python_indented_with_tabs_is_analyzed() {
    assert_eq!(
        value(Grammar::Python, "def a(c):\n\tif c:\n\t\tpass\n"),
        (1, false, vec![("a".to_string(), 1)])
    );
}
