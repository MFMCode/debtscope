//! Robustez: archivos de código rotos de mil maneras nunca provocan un pánico
//! y el resultado siempre cumple lo que el esquema del informe exige.

// Sin ninguna gramática activa no se ejecuta ninguna comprobación.
#![allow(dead_code, unused_imports)]

use std::fs;
use std::path::{Path, PathBuf};

use debtscope_core::{FileStructure, Structure};
use debtscope_structure::Grammar;
use debtscope_structure::engine::{Limits, MAX_NAME_CHARS, analyze_grammar};

/// Generador congruencial: reproducible, sin dependencias.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next()).unwrap() % bound.max(1)
    }
}

fn corpus_files() -> Vec<(Grammar, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut files = Vec::new();
    for dir in fs::read_dir(root).unwrap() {
        for file in fs::read_dir(dir.unwrap().path()).unwrap() {
            let path: PathBuf = file.unwrap().path();
            if let Some(grammar) = Grammar::for_path(&path.to_string_lossy()) {
                files.push((grammar, fs::read_to_string(&path).unwrap()));
            }
        }
    }
    files.sort_by(|a, b| a.1.cmp(&b.1));
    files
}

/// Ajusta `index` al límite de carácter anterior.
fn boundary(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

const JUNK: &[&str] = &[
    "{",
    "}",
    "(",
    ")",
    "[",
    "]",
    ":",
    ";",
    ",",
    "'",
    "\"",
    "`",
    "<",
    ">",
    "\\",
    "\n",
    "#",
    "/*",
    "//",
    "fn ",
    "def ",
    "function ",
    "class ",
    "if ",
    "else ",
    "=>",
    "||",
    "&&",
    "?",
    "\u{0}",
    "é",
    "\u{1f600}",
    "\t",
    "\r\n",
];

fn mutate(text: &str, rng: &mut Lcg) -> String {
    let a = boundary(text, rng.below(text.len() + 1));
    let b = boundary(text, a + rng.below(40));
    match rng.below(5) {
        0 => text[..a].to_string(),
        1 => format!("{}{}", &text[..a], &text[b..]),
        2 => format!("{}{}{}", &text[..b], &text[a..b], &text[b..]),
        3 => format!(
            "{}{}{}",
            &text[..a],
            JUNK[rng.below(JUNK.len())],
            &text[a..]
        ),
        _ => format!(
            "{}{}",
            &text[..a],
            JUNK[rng.below(JUNK.len())].repeat(1 + rng.below(30))
        ),
    }
}

/// Lo que el esquema del informe y el orden de `top` garantizan.
fn assert_invariants(structure: &FileStructure, context: &str) {
    for function in &structure.top {
        assert!(!function.name.is_empty(), "{context}: nombre vacío");
        assert!(
            function.name.chars().count() <= MAX_NAME_CHARS,
            "{context}: nombre demasiado largo"
        );
        assert!(function.line >= 1, "{context}: línea 0");
        assert!(function.value > 0, "{context}: valor 0 en top");
    }
    assert!(
        structure.top.windows(2).all(|pair| {
            let (a, b) = (&pair[0], &pair[1]);
            a.value > b.value || (a.value == b.value && (a.line, &a.name) <= (b.line, &b.name))
        }),
        "{context}: top desordenado"
    );
    assert_eq!(structure.worst.as_ref(), structure.top.first(), "{context}");
    let listed: u64 = structure.top.iter().map(|f| f.value).sum();
    assert!(
        structure.value >= listed,
        "{context}: el valor no cubre las unidades"
    );
    let functions = structure
        .top
        .iter()
        .filter(|f| f.name != "<module>")
        .count();
    assert!(
        u64::from(structure.functions) >= functions as u64,
        "{context}"
    );
}

fn check(grammar: Grammar, text: &str, context: &str) {
    match analyze_grammar(grammar, text, &Limits::default()) {
        Structure::Parsed(parsed) => assert_invariants(&parsed, context),
        Structure::Unavailable(_) => {}
    }
}

#[test]
fn req_18_mutated_corpus_files_never_panic_and_keep_the_report_invariants() {
    let mut rng = Lcg(0x5eed);
    let mut analyzed = 0;
    for (grammar, text) in corpus_files() {
        if grammar.language().is_none() {
            continue;
        }
        check(grammar, &text, "original");
        for round in 0..120 {
            let broken = mutate(&text, &mut rng);
            check(
                grammar,
                &broken,
                &format!("{grammar:?} ronda {round}: {broken:?}"),
            );
            analyzed += 1;
        }
    }
    assert!(analyzed > 0 || !cfg!(feature = "rust"));
}

#[test]
#[cfg(feature = "javascript")]
fn req_10_a_method_without_a_name_is_anonymous_and_never_empty() {
    let structure = match analyze_grammar(
        Grammar::JavaScript,
        "class A { () { if (x) { } } }",
        &Limits::default(),
    ) {
        Structure::Parsed(parsed) => parsed,
        other => panic!("{other:?}"),
    };
    assert_invariants(&structure, "método sin nombre");
    assert!(structure.top.iter().all(|f| !f.name.is_empty()));
}
