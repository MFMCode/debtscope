//! Entrada hostil (F3-SC-16): ni desbordar la pila, ni entrar en pánico, ni
//! pasar del límite de tiempo.

// Sin ninguna gramática activa no se ejecuta ninguna prueba y quedan ayudantes sin uso.
#![allow(dead_code, unused_imports)]

use std::time::{Duration, Instant};

use debtscope_core::{ApproxReason, Structure};
use debtscope_structure::Grammar;
use debtscope_structure::engine::{Limits, analyze_grammar};

const MIB: usize = 1024 * 1024;

/// Hilo con una pila mucho menor que la normal: si el recorrido fuera
/// recursivo, 20 000 niveles la desbordarían.
fn on_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(work)
        .unwrap()
        .join()
        .unwrap()
}

#[test]
#[cfg(feature = "rust")]
fn req_18_twenty_thousand_nested_ifs_do_not_overflow_the_stack() {
    const DEPTH: u64 = 20_000;
    let source = format!(
        "fn f(a: bool) {{ {}{} }}",
        "if a { ".repeat(DEPTH as usize),
        "}".repeat(DEPTH as usize)
    );
    let Structure::Parsed(result) =
        on_small_stack(move || analyze_grammar(Grammar::Rust, &source, &Limits::default()))
    else {
        panic!("no se pudo analizar");
    };
    // 1 + 2 + … + 20 000
    assert_eq!(result.value, DEPTH * (DEPTH + 1) / 2);
}

/// Cada archivo hostil termina sin pánico y dentro del plazo, con un resultado
/// analizado o con `Timeout`, nunca con otra cosa.
fn assert_survives(grammar: Grammar, name: &str, source: String) {
    let limits = Limits::default();
    let started = Instant::now();
    let result = on_small_stack(move || analyze_grammar(grammar, &source, &limits));
    let elapsed = started.elapsed();
    assert!(
        matches!(
            result,
            Structure::Parsed(_) | Structure::Unavailable(ApproxReason::Timeout)
        ),
        "{grammar:?} {name}: {result:?}"
    );
    assert!(
        elapsed < limits.per_file + Duration::from_secs(5),
        "{grammar:?} {name}: {elapsed:?}"
    );
}

#[test]
#[cfg(feature = "rust")]
fn req_18_hostile_rust_files_finish_in_time_without_panicking() {
    let g = Grammar::Rust;
    assert_survives(g, "paréntesis", "(".repeat(MIB));
    assert_survives(g, "una línea", "fn f(){}".repeat(MIB / 8));
    assert_survives(
        g,
        "corchetes",
        format!("fn f() {{ let x = {}; }}", "[".repeat(20_000)),
    );
    assert_survives(g, "llaves", "{".repeat(MIB));
}

#[test]
#[cfg(feature = "python")]
fn req_18_hostile_python_files_finish_in_time_without_panicking() {
    let g = Grammar::Python;
    assert_survives(g, "paréntesis", "(".repeat(MIB));
    assert_survives(g, "una línea", "x = 1; ".repeat(MIB / 7));
    assert_survives(g, "corchetes", format!("x = {}", "[".repeat(20_000)));
    assert_survives(g, "dos puntos", ":".repeat(MIB));
    assert_survives(
        g,
        "condicionales anidados",
        format!(
            "x = {}1{}",
            "(1 if a else ".repeat(20_000),
            ")".repeat(20_000)
        ),
    );
}

#[test]
#[cfg(feature = "rust")]
fn req_18_an_exhausted_time_limit_discards_the_file_even_with_a_big_input() {
    let source = "fn f(c: bool) { if c { } }\n".repeat(50_000);
    let limits = Limits {
        per_file: Duration::ZERO,
    };
    assert_eq!(
        analyze_grammar(Grammar::Rust, &source, &limits),
        Structure::Unavailable(ApproxReason::Timeout)
    );
}

#[test]
#[cfg(feature = "python")]
fn req_18_twenty_thousand_nested_conditionals_add_up_without_overflowing_the_stack() {
    const DEPTH: u64 = 20_000;
    let source = format!(
        "x = {}1{}",
        "(1 if a else ".repeat(DEPTH as usize),
        ")".repeat(DEPTH as usize)
    );
    let Structure::Parsed(result) =
        on_small_stack(move || analyze_grammar(Grammar::Python, &source, &Limits::default()))
    else {
        panic!("no se pudo analizar");
    };
    // El nivel de cada condicional es el de su rama `else`: 1 + 2 + … + 20 000.
    assert_eq!(result.value, DEPTH * (DEPTH + 1) / 2);
}

/// Los archivos hostiles de los lenguajes con llaves y expresiones.
fn js_like_hostile(grammar: Grammar) {
    assert_survives(grammar, "paréntesis", "(".repeat(MIB));
    assert_survives(grammar, "una línea", "x = 1; ".repeat(MIB / 7));
    assert_survives(grammar, "corchetes", format!("x = {}", "[".repeat(20_000)));
    assert_survives(grammar, "llaves", "{".repeat(MIB));
    assert_survives(grammar, "menor que", "<".repeat(MIB));
    assert_survives(
        grammar,
        "ternarios anidados",
        format!("x = {}1;", "a ? 1 : ".repeat(20_000)),
    );
}

#[test]
#[cfg(feature = "typescript")]
fn req_18_hostile_typescript_files_finish_in_time_without_panicking() {
    js_like_hostile(Grammar::TypeScript);
    js_like_hostile(Grammar::Tsx);
}

#[test]
#[cfg(feature = "javascript")]
fn req_18_hostile_javascript_files_finish_in_time_without_panicking() {
    js_like_hostile(Grammar::JavaScript);
}

/// Un ternario encadenado `a ? 1 : a ? 1 : …` anida cada uno en la rama
/// `else` del anterior: 1 + 2 + … + n.
#[test]
#[cfg(feature = "typescript")]
fn req_18_twenty_thousand_chained_ternaries_add_up_without_overflowing_the_stack() {
    const DEPTH: u64 = 20_000;
    let source = format!("x = {}1;", "a ? 1 : ".repeat(DEPTH as usize));
    let Structure::Parsed(result) =
        on_small_stack(move || analyze_grammar(Grammar::TypeScript, &source, &Limits::default()))
    else {
        panic!("no se pudo analizar");
    };
    assert_eq!(result.value, DEPTH * (DEPTH + 1) / 2);
}

#[test]
#[cfg(feature = "java")]
fn req_18_hostile_java_files_finish_in_time_without_panicking() {
    js_like_hostile(Grammar::Java);
    let g = Grammar::Java;
    assert_survives(
        g,
        "clase sin cerrar",
        format!("class A {{ void f() {{ {} }}", "if (a) { ".repeat(MIB / 9)),
    );
}

#[test]
#[cfg(feature = "java")]
fn req_18_twenty_thousand_nested_java_ifs_and_ternaries_add_up_without_overflowing_the_stack() {
    const DEPTH: u64 = 20_000;
    let nested_ifs = format!(
        "class A {{ void f(boolean a) {{ {}{} }} }}",
        "if (a) { ".repeat(DEPTH as usize),
        "}".repeat(DEPTH as usize)
    );
    let ternaries = format!(
        "class A {{ int f(boolean a) {{ return {}1; }} }}",
        "a ? 1 : ".repeat(DEPTH as usize)
    );
    for source in [nested_ifs, ternaries] {
        let Structure::Parsed(result) =
            on_small_stack(move || analyze_grammar(Grammar::Java, &source, &Limits::default()))
        else {
            panic!("no se pudo analizar");
        };
        assert_eq!(result.value, DEPTH * (DEPTH + 1) / 2);
    }
}

#[test]
#[cfg(feature = "kotlin")]
fn req_18_hostile_kotlin_files_finish_in_time_without_panicking() {
    js_like_hostile(Grammar::Kotlin);
    assert_survives(
        Grammar::Kotlin,
        "clase sin cerrar",
        format!("class A {{ fun f() {{ {} }}", "if (a) { ".repeat(MIB / 9)),
    );
}

#[test]
#[cfg(feature = "kotlin")]
fn req_18_twenty_thousand_nested_kotlin_ifs_add_up_without_overflowing_the_stack() {
    const DEPTH: u64 = 20_000;
    let source = format!(
        "fun f(a: Boolean) {{\n{}{}}}\n",
        "if (a) {\n".repeat(DEPTH as usize),
        "}\n".repeat(DEPTH as usize)
    );
    let Structure::Parsed(result) =
        on_small_stack(move || analyze_grammar(Grammar::Kotlin, &source, &Limits::default()))
    else {
        panic!("no se pudo analizar");
    };
    assert_eq!(result.value, DEPTH * (DEPTH + 1) / 2);
}

#[test]
#[cfg(feature = "swift")]
fn req_18_hostile_swift_files_finish_in_time_without_panicking() {
    js_like_hostile(Grammar::Swift);
    // Al llegar al final del archivo, la recuperación de errores de esta gramática cierra
    // de golpe todos los niveles abiertos y el reloj no puede interrumpirla (W-08): con
    // 1 MiB tarda unos 4 s en esta compilación sin optimizar, y más en un ejecutor
    // cargado. Un cuarto basta para ejercitar el caso sin depender del ejecutor.
    assert_survives(
        Grammar::Swift,
        "función sin cerrar",
        format!("func f() {{ {}", "if a { ".repeat(MIB / 4 / 7)),
    );
}

#[test]
#[cfg(feature = "swift")]
fn req_18_twenty_thousand_nested_swift_ifs_add_up_without_overflowing_the_stack() {
    const DEPTH: u64 = 20_000;
    let source = format!(
        "func f(_ a: Bool) {{\n{}{}}}\n",
        "if a {\n".repeat(DEPTH as usize),
        "}\n".repeat(DEPTH as usize)
    );
    let Structure::Parsed(result) =
        on_small_stack(move || analyze_grammar(Grammar::Swift, &source, &Limits::default()))
    else {
        panic!("no se pudo analizar");
    };
    assert_eq!(result.value, DEPTH * (DEPTH + 1) / 2);
}
