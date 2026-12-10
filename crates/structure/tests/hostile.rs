//! Entrada hostil (F3-SC-16): ni desbordar la pila ni entrar en pánico.

#![cfg(feature = "rust")]

use debtscope_core::Structure;
use debtscope_structure::Grammar;
use debtscope_structure::engine::analyze_grammar;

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
    let Structure::Parsed(result) = on_small_stack(move || analyze_grammar(Grammar::Rust, &source))
    else {
        panic!("no se pudo analizar");
    };
    // 1 + 2 + … + 20 000
    assert_eq!(result.value, DEPTH * (DEPTH + 1) / 2);
}
