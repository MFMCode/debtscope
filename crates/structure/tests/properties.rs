//! Propiedades del motor con un oráculo independiente: se generan programas
//! aleatorios a partir de un pequeño AST, se calcula su complejidad con una
//! referencia recursiva sobre ese AST (la definición de la spec, sin
//! `tree-sitter`) y el motor debe coincidir.

// Sin ninguna gramática activa no se ejecuta ninguna prueba y quedan ayudantes sin uso.
#![allow(dead_code, unused_imports)]

use debtscope_core::Structure;
use debtscope_structure::Grammar;
use debtscope_structure::engine::{Limits, analyze_grammar};
use proptest::prelude::*;

#[derive(Debug, Clone)]
enum Else {
    None,
    Block(Vec<Node>),
    If(Vec<Node>, Box<Else>),
}

#[derive(Debug, Clone)]
enum Node {
    Plain,
    If(Vec<Node>, Else),
    Loop(u8, Vec<Node>),
    Closure(Vec<Node>),
    /// Operadores de una expresión lógica: `true` es `&&` y `false`, `||`.
    Logical(Vec<bool>),
}

fn arb_nodes() -> impl Strategy<Value = Vec<Node>> {
    let leaf = prop_oneof![
        Just(Node::Plain),
        proptest::collection::vec(any::<bool>(), 1..6).prop_map(Node::Logical),
    ];
    let node = leaf.prop_recursive(4, 40, 4, |inner| {
        let body = proptest::collection::vec(inner, 0..4);
        let else_branch = {
            let leaf = prop_oneof![Just(Else::None), body.clone().prop_map(Else::Block)];
            leaf.prop_recursive(3, 12, 2, {
                let body = body.clone();
                move |e| (body.clone(), e).prop_map(|(b, e)| Else::If(b, Box::new(e)))
            })
        };
        prop_oneof![
            (body.clone(), else_branch).prop_map(|(b, e)| Node::If(b, e)),
            (0u8..3, body.clone()).prop_map(|(k, b)| Node::Loop(k, b)),
            body.prop_map(Node::Closure),
        ]
    });
    proptest::collection::vec(node, 0..5)
}

fn render(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Plain => out.push_str("let _p = 1; "),
            Node::If(body, orelse) => {
                out.push_str("if c { ");
                render(body, out);
                out.push_str("} ");
                render_else(orelse, out);
            }
            Node::Loop(kind, body) => {
                out.push_str(match kind {
                    0 => "for _i in xs { ",
                    1 => "while c { ",
                    _ => "loop { ",
                });
                render(body, out);
                out.push_str("} ");
            }
            Node::Closure(body) => {
                out.push_str("let _c = || { ");
                render(body, out);
                out.push_str("}; ");
            }
            Node::Logical(ops) => {
                out.push_str("let _l = a");
                for op in ops {
                    out.push_str(if *op { " && a" } else { " || a" });
                }
                out.push_str("; ");
            }
        }
    }
}

fn render_else(orelse: &Else, out: &mut String) {
    match orelse {
        Else::None => {}
        Else::Block(body) => {
            out.push_str("else { ");
            render(body, out);
            out.push_str("} ");
        }
        Else::If(body, rest) => {
            out.push_str("else if c { ");
            render(body, out);
            out.push_str("} ");
            render_else(rest, out);
        }
    }
}

/// Los mismos programas escritos en Python, con sangrado.
fn render_py(nodes: &[Node], depth: usize, out: &mut String) {
    let pad = "    ".repeat(depth);
    if nodes.is_empty() {
        out.push_str(&format!("{pad}pass\n"));
    }
    for node in nodes {
        match node {
            Node::Plain => out.push_str(&format!("{pad}_p = 1\n")),
            Node::If(body, orelse) => {
                out.push_str(&format!("{pad}if c:\n"));
                render_py(body, depth + 1, out);
                render_else_py(orelse, depth, out);
            }
            Node::Loop(kind, body) => {
                out.push_str(&format!(
                    "{pad}{}\n",
                    match kind {
                        0 => "for _i in xs:",
                        1 => "while c:",
                        _ => "while True:",
                    }
                ));
                render_py(body, depth + 1, out);
            }
            Node::Closure(body) => {
                out.push_str(&format!("{pad}def _c():\n"));
                render_py(body, depth + 1, out);
            }
            Node::Logical(ops) => {
                out.push_str(&format!("{pad}_l = a"));
                for op in ops {
                    out.push_str(if *op { " and a" } else { " or a" });
                }
                out.push('\n');
            }
        }
    }
}

fn render_else_py(orelse: &Else, depth: usize, out: &mut String) {
    let pad = "    ".repeat(depth);
    match orelse {
        Else::None => {}
        Else::Block(body) => {
            out.push_str(&format!("{pad}else:\n"));
            render_py(body, depth + 1, out);
        }
        Else::If(body, rest) => {
            out.push_str(&format!("{pad}elif c:\n"));
            render_py(body, depth + 1, out);
            render_else_py(rest, depth, out);
        }
    }
}

/// Los mismos programas escritos en TypeScript o JavaScript.
fn render_js(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Plain => out.push_str("_p = 1; "),
            Node::If(body, orelse) => {
                out.push_str("if (c) { ");
                render_js(body, out);
                out.push_str("} ");
                render_else_js(orelse, out);
            }
            Node::Loop(kind, body) => {
                out.push_str(match kind {
                    0 => "for (const _i of xs) { ",
                    1 => "while (c) { ",
                    _ => "for (;;) { ",
                });
                render_js(body, out);
                out.push_str("} ");
            }
            Node::Closure(body) => {
                out.push_str("const _c = () => { ");
                render_js(body, out);
                out.push_str("}; ");
            }
            Node::Logical(ops) => {
                out.push_str("_l = a");
                for op in ops {
                    out.push_str(if *op { " && a" } else { " || a" });
                }
                out.push_str("; ");
            }
        }
    }
}

fn render_else_js(orelse: &Else, out: &mut String) {
    match orelse {
        Else::None => {}
        Else::Block(body) => {
            out.push_str("else { ");
            render_js(body, out);
            out.push_str("} ");
        }
        Else::If(body, rest) => {
            out.push_str("else if (c) { ");
            render_js(body, out);
            out.push_str("} ");
            render_else_js(rest, out);
        }
    }
}

/// Los mismos programas escritos en Java.
fn render_java(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Plain => out.push_str("int _p = 1; "),
            Node::If(body, orelse) => {
                out.push_str("if (c) { ");
                render_java(body, out);
                out.push_str("} ");
                render_else_java(orelse, out);
            }
            Node::Loop(kind, body) => {
                out.push_str(match kind {
                    0 => "for (int _i : xs) { ",
                    1 => "while (c) { ",
                    _ => "for (;;) { ",
                });
                render_java(body, out);
                out.push_str("} ");
            }
            Node::Closure(body) => {
                out.push_str("Runnable _c = () -> { ");
                render_java(body, out);
                out.push_str("}; ");
            }
            Node::Logical(ops) => {
                out.push_str("boolean _l = a");
                for op in ops {
                    out.push_str(if *op { " && a" } else { " || a" });
                }
                out.push_str("; ");
            }
        }
    }
}

fn render_else_java(orelse: &Else, out: &mut String) {
    match orelse {
        Else::None => {}
        Else::Block(body) => {
            out.push_str("else { ");
            render_java(body, out);
            out.push_str("} ");
        }
        Else::If(body, rest) => {
            out.push_str("else if (c) { ");
            render_java(body, out);
            out.push_str("} ");
            render_else_java(rest, out);
        }
    }
}

/// Los mismos programas escritos en Kotlin, una sentencia por línea.
fn render_kotlin(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Plain => out.push_str("val _p = 1\n"),
            Node::If(body, orelse) => {
                out.push_str("if (c) {\n");
                render_kotlin(body, out);
                out.push('}');
                render_else_kotlin(orelse, out);
                out.push('\n');
            }
            Node::Loop(kind, body) => {
                out.push_str(match kind {
                    0 => "for (_i in xs) {\n",
                    1 => "while (c) {\n",
                    _ => "while (true) {\n",
                });
                render_kotlin(body, out);
                out.push_str("}\n");
            }
            Node::Closure(body) => {
                out.push_str("val _c = {\n");
                render_kotlin(body, out);
                out.push_str("}\n");
            }
            Node::Logical(ops) => {
                out.push_str("val _l = a");
                for op in ops {
                    out.push_str(if *op { " && a" } else { " || a" });
                }
                out.push('\n');
            }
        }
    }
}

fn render_else_kotlin(orelse: &Else, out: &mut String) {
    match orelse {
        Else::None => {}
        Else::Block(body) => {
            out.push_str(" else {\n");
            render_kotlin(body, out);
            out.push('}');
        }
        Else::If(body, rest) => {
            out.push_str(" else if (c) {\n");
            render_kotlin(body, out);
            out.push('}');
            render_else_kotlin(rest, out);
        }
    }
}

/// Los mismos programas escritos en Swift, una sentencia por línea.
fn render_swift(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Plain => out.push_str("let _p = 1\n"),
            Node::If(body, orelse) => {
                out.push_str("if c {\n");
                render_swift(body, out);
                out.push('}');
                render_else_swift(orelse, out);
                out.push('\n');
            }
            Node::Loop(kind, body) => {
                out.push_str(match kind {
                    0 => "for _ in xs {\n",
                    1 => "while c {\n",
                    _ => "while true {\n",
                });
                render_swift(body, out);
                out.push_str("}\n");
            }
            Node::Closure(body) => {
                out.push_str("let _c = {\n");
                render_swift(body, out);
                out.push_str("}\n");
            }
            Node::Logical(ops) => {
                out.push_str("let _l = a");
                for op in ops {
                    out.push_str(if *op { " && a" } else { " || a" });
                }
                out.push('\n');
            }
        }
    }
}

fn render_else_swift(orelse: &Else, out: &mut String) {
    match orelse {
        Else::None => {}
        Else::Block(body) => {
            out.push_str(" else {\n");
            render_swift(body, out);
            out.push('}');
        }
        Else::If(body, rest) => {
            out.push_str(" else if c {\n");
            render_swift(body, out);
            out.push('}');
            render_else_swift(rest, out);
        }
    }
}

/// Definición de la spec: `+1 + nivel` por estructura, `+1` por `else if` y
/// `else`, el cuerpo de un `else` sube el nivel, los cierres lo suben y cada
/// secuencia de operadores iguales suma 1.
fn reference(nodes: &[Node], level: u64) -> u64 {
    nodes
        .iter()
        .map(|node| match node {
            Node::Plain => 0,
            Node::If(body, orelse) => {
                1 + level + reference(body, level + 1) + reference_else(orelse, level)
            }
            Node::Loop(_, body) => 1 + level + reference(body, level + 1),
            Node::Closure(body) => reference(body, level + 1),
            Node::Logical(ops) => {
                1 + ops.windows(2).filter(|pair| pair[0] != pair[1]).count() as u64
            }
        })
        .sum()
}

fn reference_else(orelse: &Else, level: u64) -> u64 {
    match orelse {
        Else::None => 0,
        Else::Block(body) => 1 + reference(body, level + 1),
        Else::If(body, rest) => 1 + reference(body, level + 1) + reference_else(rest, level),
    }
}

/// Nivel más profundo que alcanza el contenido de las estructuras (REQ-12): cada `if`,
/// bucle y cierre abre un nivel, y las ramas `else` y `else if` quedan en el de su `if`.
fn reference_depth(nodes: &[Node], level: u64) -> u64 {
    nodes
        .iter()
        .map(|node| match node {
            Node::Plain | Node::Logical(_) => 0,
            Node::If(body, orelse) => (level + 1)
                .max(reference_depth(body, level + 1))
                .max(reference_else_depth(orelse, level)),
            Node::Loop(_, body) | Node::Closure(body) => {
                (level + 1).max(reference_depth(body, level + 1))
            }
        })
        .max()
        .unwrap_or(0)
}

fn reference_else_depth(orelse: &Else, level: u64) -> u64 {
    match orelse {
        Else::None => 0,
        Else::Block(body) => (level + 1).max(reference_depth(body, level + 1)),
        Else::If(body, rest) => (level + 1)
            .max(reference_depth(body, level + 1))
            .max(reference_else_depth(rest, level)),
    }
}

/// Un lenguaje de los que se generan programas.
trait Lang {
    const GRAMMAR: Grammar;
    fn program(nodes: &[Node]) -> String;
    /// Programa con `nodes` envuelto por `before` y `after` (a nivel de función).
    fn wrapped(nodes: &[Node], wrap: Wrap) -> String;
    fn two_functions(first: &[Node], second: &[Node]) -> String;
}

#[derive(Clone, Copy)]
enum Wrap {
    Nothing,
    TrailingIf,
    InIf,
    InClosure,
}

fn value_of(grammar: Grammar, source: &str) -> u64 {
    match analyze_grammar(grammar, source, &Limits::default()) {
        Structure::Parsed(s) => {
            assert!(!s.partial, "el programa generado no es válido:\n{source}");
            s.value
        }
        other => panic!("{other:?}"),
    }
}

#[cfg(feature = "rust")]
struct RustLang;

#[cfg(feature = "rust")]
impl Lang for RustLang {
    const GRAMMAR: Grammar = Grammar::Rust;
    fn program(nodes: &[Node]) -> String {
        Self::wrapped(nodes, Wrap::Nothing)
    }
    fn wrapped(nodes: &[Node], wrap: Wrap) -> String {
        let mut body = String::new();
        render(nodes, &mut body);
        let body = match wrap {
            Wrap::Nothing => body,
            Wrap::TrailingIf => format!("{body} if c {{ }}"),
            Wrap::InIf => format!("if c {{ {body} }}"),
            Wrap::InClosure => format!("let _c = || {{ {body} }};"),
        };
        format!("fn f(c: bool, a: bool, xs: &[i32]) {{ {body} }}\n")
    }
    fn two_functions(first: &[Node], second: &[Node]) -> String {
        let (mut a, mut b) = (String::new(), String::new());
        render(first, &mut a);
        render(second, &mut b);
        format!(
            "fn one(c: bool, a: bool, xs: &[i32]) {{ {a} }}\nfn two(c: bool, a: bool, xs: &[i32]) {{ {b} }}\n"
        )
    }
}

#[cfg(feature = "python")]
struct PythonLang;

#[cfg(feature = "python")]
impl Lang for PythonLang {
    const GRAMMAR: Grammar = Grammar::Python;
    fn program(nodes: &[Node]) -> String {
        Self::wrapped(nodes, Wrap::Nothing)
    }
    fn wrapped(nodes: &[Node], wrap: Wrap) -> String {
        let mut body = String::new();
        render_py(nodes, 1, &mut body);
        let body = match wrap {
            Wrap::Nothing => body,
            Wrap::TrailingIf => format!("{body}    if c:\n        pass\n"),
            Wrap::InIf => {
                let mut inner = String::new();
                render_py(nodes, 2, &mut inner);
                format!("    if c:\n{inner}")
            }
            Wrap::InClosure => {
                let mut inner = String::new();
                render_py(nodes, 2, &mut inner);
                format!("    def _w():\n{inner}")
            }
        };
        format!("def f(c, a, xs):\n{body}")
    }
    fn two_functions(first: &[Node], second: &[Node]) -> String {
        let (mut a, mut b) = (String::new(), String::new());
        render_py(first, 1, &mut a);
        render_py(second, 1, &mut b);
        format!("def one(c, a, xs):\n{a}def two(c, a, xs):\n{b}")
    }
}

macro_rules! js_like_language {
    ($name:ident, $feature:literal, $grammar:expr) => {
        #[cfg(feature = $feature)]
        struct $name;

        #[cfg(feature = $feature)]
        impl Lang for $name {
            const GRAMMAR: Grammar = $grammar;
            fn program(nodes: &[Node]) -> String {
                Self::wrapped(nodes, Wrap::Nothing)
            }
            fn wrapped(nodes: &[Node], wrap: Wrap) -> String {
                let mut body = String::new();
                render_js(nodes, &mut body);
                let body = match wrap {
                    Wrap::Nothing => body,
                    Wrap::TrailingIf => format!("{body} if (c) {{ }}"),
                    Wrap::InIf => format!("if (c) {{ {body} }}"),
                    Wrap::InClosure => format!("const _w = () => {{ {body} }};"),
                };
                format!("function f(c, a, xs) {{ {body} }}\n")
            }
            fn two_functions(first: &[Node], second: &[Node]) -> String {
                let (mut a, mut b) = (String::new(), String::new());
                render_js(first, &mut a);
                render_js(second, &mut b);
                format!("function one(c, a, xs) {{ {a} }}\nfunction two(c, a, xs) {{ {b} }}\n")
            }
        }
    };
}

js_like_language!(TypeScriptLang, "typescript", Grammar::TypeScript);
js_like_language!(TsxLang, "typescript", Grammar::Tsx);
js_like_language!(JavaScriptLang, "javascript", Grammar::JavaScript);

#[cfg(feature = "java")]
struct JavaLang;

#[cfg(feature = "java")]
impl Lang for JavaLang {
    const GRAMMAR: Grammar = Grammar::Java;
    fn program(nodes: &[Node]) -> String {
        Self::wrapped(nodes, Wrap::Nothing)
    }
    fn wrapped(nodes: &[Node], wrap: Wrap) -> String {
        let mut body = String::new();
        render_java(nodes, &mut body);
        let body = match wrap {
            Wrap::Nothing => body,
            Wrap::TrailingIf => format!("{body} if (c) {{ }}"),
            Wrap::InIf => format!("if (c) {{ {body} }}"),
            Wrap::InClosure => format!("Runnable _w = () -> {{ {body} }};"),
        };
        format!("class K {{ void f(boolean c, boolean a, int[] xs) {{ {body} }} }}\n")
    }
    fn two_functions(first: &[Node], second: &[Node]) -> String {
        let (mut a, mut b) = (String::new(), String::new());
        render_java(first, &mut a);
        render_java(second, &mut b);
        format!(
            "class K {{ void one(boolean c, boolean a, int[] xs) {{ {a} }} void two(boolean c, boolean a, int[] xs) {{ {b} }} }}\n"
        )
    }
}

#[cfg(feature = "kotlin")]
struct KotlinLang;

#[cfg(feature = "kotlin")]
impl Lang for KotlinLang {
    const GRAMMAR: Grammar = Grammar::Kotlin;
    fn program(nodes: &[Node]) -> String {
        Self::wrapped(nodes, Wrap::Nothing)
    }
    fn wrapped(nodes: &[Node], wrap: Wrap) -> String {
        let mut body = String::new();
        render_kotlin(nodes, &mut body);
        let body = match wrap {
            Wrap::Nothing => body,
            Wrap::TrailingIf => format!("{body}if (c) {{ }}\n"),
            Wrap::InIf => format!("if (c) {{\n{body}}}\n"),
            Wrap::InClosure => format!("val _w = {{\n{body}}}\n"),
        };
        format!("fun f(c: Boolean, a: Boolean, xs: List<Int>) {{\n{body}}}\n")
    }
    fn two_functions(first: &[Node], second: &[Node]) -> String {
        let (mut a, mut b) = (String::new(), String::new());
        render_kotlin(first, &mut a);
        render_kotlin(second, &mut b);
        format!(
            "fun one(c: Boolean, a: Boolean, xs: List<Int>) {{\n{a}}}\nfun two(c: Boolean, a: Boolean, xs: List<Int>) {{\n{b}}}\n"
        )
    }
}

#[cfg(feature = "swift")]
struct SwiftLang;

#[cfg(feature = "swift")]
impl Lang for SwiftLang {
    const GRAMMAR: Grammar = Grammar::Swift;
    fn program(nodes: &[Node]) -> String {
        Self::wrapped(nodes, Wrap::Nothing)
    }
    fn wrapped(nodes: &[Node], wrap: Wrap) -> String {
        let mut body = String::new();
        render_swift(nodes, &mut body);
        let body = match wrap {
            Wrap::Nothing => body,
            Wrap::TrailingIf => format!("{body}if c {{ }}\n"),
            Wrap::InIf => format!("if c {{\n{body}}}\n"),
            Wrap::InClosure => format!("let _w = {{\n{body}}}\n"),
        };
        format!("func f(_ c: Bool, _ a: Bool, _ xs: [Int]) {{\n{body}}}\n")
    }
    fn two_functions(first: &[Node], second: &[Node]) -> String {
        let (mut a, mut b) = (String::new(), String::new());
        render_swift(first, &mut a);
        render_swift(second, &mut b);
        format!(
            "func one(_ c: Bool, _ a: Bool, _ xs: [Int]) {{\n{a}}}\nfunc two(_ c: Bool, _ a: Bool, _ xs: [Int]) {{\n{b}}}\n"
        )
    }
}

fn matches_the_reference<L: Lang>(nodes: &[Node]) -> Result<(), TestCaseError> {
    prop_assert_eq!(
        value_of(L::GRAMMAR, &L::program(nodes)),
        reference(nodes, 0)
    );
    Ok(())
}

fn extra_if_adds_one<L: Lang>(nodes: &[Node]) -> Result<(), TestCaseError> {
    let base = value_of(L::GRAMMAR, &L::program(nodes));
    prop_assert_eq!(
        value_of(L::GRAMMAR, &L::wrapped(nodes, Wrap::TrailingIf)),
        base + 1
    );
    Ok(())
}

fn wrapping_never_lowers<L: Lang>(nodes: &[Node]) -> Result<(), TestCaseError> {
    let base = value_of(L::GRAMMAR, &L::program(nodes));
    prop_assert!(value_of(L::GRAMMAR, &L::wrapped(nodes, Wrap::InIf)) > base);
    prop_assert!(value_of(L::GRAMMAR, &L::wrapped(nodes, Wrap::InClosure)) >= base);
    Ok(())
}

fn function_order_is_irrelevant<L: Lang>(
    first: &[Node],
    second: &[Node],
) -> Result<(), TestCaseError> {
    prop_assert_eq!(
        value_of(L::GRAMMAR, &L::two_functions(first, second)),
        value_of(L::GRAMMAR, &L::two_functions(second, first))
    );
    Ok(())
}

fn max_nesting_matches_the_reference<L: Lang>(nodes: &[Node]) -> Result<(), TestCaseError> {
    // Con un `if` final el valor es siempre positivo y la función aparece en `top`.
    let source = L::wrapped(nodes, Wrap::TrailingIf);
    let structure = match analyze_grammar(L::GRAMMAR, &source, &Limits::default()) {
        Structure::Parsed(s) => s,
        other => panic!("{other:?}"),
    };
    let function = structure.top.iter().find(|f| f.name != "<module>").unwrap();
    prop_assert_eq!(
        function.max_nesting,
        reference_depth(nodes, 0).max(1),
        "{}",
        source
    );
    Ok(())
}

macro_rules! language_properties {
    ($module:ident, $feature:literal, $lang:ty) => {
        #[cfg(feature = $feature)]
        mod $module {
            use super::*;

            proptest! {
                #[test]
                fn req_10_the_engine_matches_the_reference_on_random_programs(nodes in arb_nodes()) {
                    matches_the_reference::<$lang>(&nodes)?;
                }

                #[test]
                fn req_10_an_extra_top_level_if_adds_exactly_one(nodes in arb_nodes()) {
                    extra_if_adds_one::<$lang>(&nodes)?;
                }

                #[test]
                fn req_10_wrapping_in_a_structure_never_lowers_the_value(nodes in arb_nodes()) {
                    wrapping_never_lowers::<$lang>(&nodes)?;
                }

                #[test]
                fn req_12_the_maximum_nesting_matches_the_reference(nodes in arb_nodes()) {
                    max_nesting_matches_the_reference::<$lang>(&nodes)?;
                }

                #[test]
                fn req_10_the_order_of_the_functions_does_not_change_the_file_value(
                    first in arb_nodes(), second in arb_nodes(),
                ) {
                    function_order_is_irrelevant::<$lang>(&first, &second)?;
                }
            }
        }
    };
}

language_properties!(rust_programs, "rust", RustLang);
language_properties!(python_programs, "python", PythonLang);
language_properties!(typescript_programs, "typescript", TypeScriptLang);
language_properties!(tsx_programs, "typescript", TsxLang);
language_properties!(javascript_programs, "javascript", JavaScriptLang);
language_properties!(java_programs, "java", JavaLang);
language_properties!(kotlin_programs, "kotlin", KotlinLang);
language_properties!(swift_programs, "swift", SwiftLang);
