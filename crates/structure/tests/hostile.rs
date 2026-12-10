//! Entrada hostil (F3-SC-16): ni desbordar la pila, ni entrar en pánico, ni
//! pasar del límite de tiempo.

#![cfg(feature = "rust")]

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
fn assert_survives(name: &str, source: String) {
    let limits = Limits::default();
    let started = Instant::now();
    let result = on_small_stack(move || analyze_grammar(Grammar::Rust, &source, &limits));
    let elapsed = started.elapsed();
    assert!(
        matches!(
            result,
            Structure::Parsed(_) | Structure::Unavailable(ApproxReason::Timeout)
        ),
        "{name}: {result:?}"
    );
    assert!(
        elapsed < limits.per_file + Duration::from_secs(5),
        "{name}: {elapsed:?}"
    );
}

#[test]
fn req_18_hostile_files_finish_in_time_without_panicking() {
    assert_survives("paréntesis", "(".repeat(MIB));
    assert_survives("una línea", "fn f(){}".repeat(MIB / 8));
    assert_survives(
        "corchetes",
        format!("fn f() {{ let x = {}; }}", "[".repeat(20_000)),
    );
    assert_survives("llaves", "{".repeat(MIB));
}

#[test]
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
