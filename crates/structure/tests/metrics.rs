//! Métricas extra por función (REQ-12, F3-SC-25): `lines` (de la primera a la última
//! línea, ambas incluidas) y `max_nesting` (el nivel más profundo alcanzado).

// Sin ninguna gramática activa no se ejecuta ninguna comprobación.
#![allow(dead_code, unused_imports)]

use debtscope_core::{FunctionComplexity, Structure};
use debtscope_structure::Grammar;
use debtscope_structure::engine::{Limits, analyze_grammar};

fn units(grammar: Grammar, source: &str) -> Vec<FunctionComplexity> {
    match analyze_grammar(grammar, source, &Limits::default()) {
        Structure::Parsed(p) => p.top,
        other => panic!("{other:?}"),
    }
}

fn find(units: &[FunctionComplexity], name: &str) -> FunctionComplexity {
    units
        .iter()
        .find(|u| u.name == name)
        .unwrap_or_else(|| panic!("sin la unidad {name}: {units:?}"))
        .clone()
}

/// La función del escenario F3-SC-03, una vez por lenguaje: ocupa todo el archivo,
/// vale 9 y anida `if` → `for` → `while`.
fn nested_samples() -> Vec<(Grammar, &'static str)> {
    let samples: [(Grammar, &'static str); _] = [
        #[cfg(feature = "rust")]
        (
            Grammar::Rust,
            "fn nested(c1: bool, c2: bool, r: Result<(), ()>) {\n    if c1 {\n        for _ in 0..10 {\n            while c2 { }\n        }\n    }\n    match r {\n        Err(_) => { if c2 { } }\n        _ => {}\n    }\n}\n",
        ),
        #[cfg(feature = "python")]
        (
            Grammar::Python,
            "def nested(c1, c2):\n    if c1:\n        for _ in range(10):\n            while c2:\n                pass\n    try:\n        pass\n    except Exception:\n        if c2:\n            pass\n",
        ),
        #[cfg(feature = "typescript")]
        (
            Grammar::TypeScript,
            "function nested(c1: boolean, c2: boolean): void {\n  if (c1) {\n    for (let i = 0; i < 10; i++) {\n      while (c2) { }\n    }\n  }\n  try {\n  } catch (e) {\n    if (c2) { }\n  }\n}\n",
        ),
        #[cfg(feature = "javascript")]
        (
            Grammar::JavaScript,
            "function nested(c1, c2) {\n  if (c1) {\n    for (let i = 0; i < 10; i++) {\n      while (c2) { }\n    }\n  }\n  try {\n  } catch (e) {\n    if (c2) { }\n  }\n}\n",
        ),
        #[cfg(feature = "java")]
        (
            Grammar::Java,
            "class N {\n    void nested(boolean c1, boolean c2) {\n        try {\n            if (c1) {\n                for (int i = 0; i < 10; i++) {\n                    while (c2) { }\n                }\n            }\n        } catch (RuntimeException e) {\n            if (c2) { }\n        }\n    }\n}\n",
        ),
        #[cfg(feature = "kotlin")]
        (
            Grammar::Kotlin,
            "fun nested(c1: Boolean, c2: Boolean) {\n    try {\n        if (c1) {\n            for (i in 0 until 10) {\n                while (c2) { }\n            }\n        }\n    } catch (e: Exception) {\n        if (c2) { }\n    }\n}\n",
        ),
        #[cfg(feature = "swift")]
        (
            Grammar::Swift,
            "func nested(_ c1: Bool, _ c2: Bool) {\n    do {\n        if c1 {\n            for _ in 0..<10 {\n                while c2 { }\n            }\n        }\n    } catch {\n        if c2 { }\n    }\n}\n",
        ),
    ];
    samples.to_vec()
}

#[test]
fn req_12_the_function_of_the_spec_has_three_nested_levels_in_every_language() {
    for (grammar, source) in nested_samples() {
        let nested = find(&units(grammar, source), "nested");
        assert_eq!(nested.value, 9, "{grammar:?}");
        assert_eq!(nested.max_nesting, 3, "{grammar:?}");
    }
}

#[test]
fn req_12_lines_run_from_the_first_to_the_last_line_of_the_function_inclusive() {
    for (grammar, source) in nested_samples() {
        let nested = find(&units(grammar, source), "nested");
        let expected = u32::try_from(source.lines().count()).unwrap();
        // Java envuelve el método en una clase de dos líneas más.
        let wrapper = if grammar == Grammar::Java { 2 } else { 0 };
        assert_eq!(nested.lines, Some(expected - wrapper), "{grammar:?}");
    }
}

#[cfg(feature = "rust")]
mod rust {
    use super::*;

    fn rust(source: &str) -> Vec<FunctionComplexity> {
        units(Grammar::Rust, source)
    }

    #[test]
    fn req_12_a_one_line_function_has_one_line_and_blank_or_comment_lines_around_it_do_not_count() {
        let source = "// cabecera\n\nfn a(c: bool) { if c { } }\n\n// pie\n\nfn b(c: bool) {\n    if c { }\n\n    if c { }\n}\n\n\n";
        let units = rust(source);
        let (a, b) = (find(&units, "a"), find(&units, "b"));
        assert_eq!((a.line, a.lines), (3, Some(1)));
        assert_eq!((b.line, b.lines), (7, Some(5)));
    }

    #[test]
    fn req_12_a_flat_function_has_nesting_one_and_methods_are_measured_apart() {
        let source = "struct S;\nimpl S {\n    fn flat(&self, c: bool) { if c { } }\n    fn deep(&self, c: bool) { if c { if c { if c { } } } }\n}\n";
        let units = rust(source);
        assert_eq!(find(&units, "flat").max_nesting, 1);
        assert_eq!(find(&units, "deep").max_nesting, 3);
    }

    #[test]
    fn req_12_an_else_if_chain_does_not_deepen_but_an_if_inside_an_else_does() {
        let chain = rust(
            "fn f(a: bool, b: bool, c: bool) { if a { } else if b { } else if c { } else { } }",
        );
        assert_eq!(find(&chain, "f").max_nesting, 1);
        let inside = rust("fn f(a: bool, b: bool) { if a { } else { if b { } } }");
        assert_eq!(find(&inside, "f").max_nesting, 2);
    }

    #[test]
    fn req_12_closures_and_nested_functions_deepen_the_enclosing_function() {
        let closure = rust("fn f(c: bool) { let r = || { if c { } }; }");
        assert_eq!(find(&closure, "f").max_nesting, 2);
        let local = rust("fn f(c: bool) { fn g(x: bool) { if x { } } }");
        assert_eq!(find(&local, "f").max_nesting, 2);
    }

    #[test]
    fn req_12_the_module_unit_has_nesting_but_no_lines() {
        let units = rust("const _: () = if true { if true { } };\n");
        let module = find(&units, "<module>");
        assert_eq!((module.lines, module.max_nesting), (None, 2));
    }

    #[test]
    fn req_12_the_extra_metrics_never_change_the_complexity_value() {
        // El mismo programa con distinta forma (líneas y anidamiento) y el mismo valor.
        let compact = rust("fn f(a: bool, b: bool) { if a { } if b { } }");
        let spread =
            rust("fn f(a: bool, b: bool) {\n\n    if a {\n    }\n\n    if b {\n    }\n\n}\n");
        let (c, s) = (find(&compact, "f"), find(&spread, "f"));
        assert_eq!(c.value, s.value);
        assert!(s.lines > c.lines);
    }
}
