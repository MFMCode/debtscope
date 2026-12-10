//! Propiedades del motor con un oráculo independiente: se generan programas
//! aleatorios a partir de un pequeño AST, se calcula su complejidad con una
//! referencia recursiva sobre ese AST (la definición de la spec, sin
//! `tree-sitter`) y el motor debe coincidir.

#![cfg(feature = "rust")]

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

fn function(body: &str) -> String {
    format!("fn f(c: bool, a: bool, xs: &[i32]) {{ {body} }}\n")
}

fn value_of(source: &str) -> u64 {
    match analyze_grammar(Grammar::Rust, source, &Limits::default()) {
        Structure::Parsed(s) => {
            assert!(!s.partial, "el programa generado no es válido:\n{source}");
            s.value
        }
        other => panic!("{other:?}"),
    }
}

proptest! {
    #[test]
    fn req_10_the_engine_matches_the_reference_on_random_programs(nodes in arb_nodes()) {
        let mut body = String::new();
        render(&nodes, &mut body);
        prop_assert_eq!(value_of(&function(&body)), reference(&nodes, 0));
    }

    #[test]
    fn req_10_an_extra_top_level_if_adds_exactly_one(nodes in arb_nodes()) {
        let mut body = String::new();
        render(&nodes, &mut body);
        let base = value_of(&function(&body));
        prop_assert_eq!(value_of(&function(&format!("{body} if c {{ }}"))), base + 1);
    }

    #[test]
    fn req_10_wrapping_in_a_structure_never_lowers_the_value(nodes in arb_nodes()) {
        let mut body = String::new();
        render(&nodes, &mut body);
        let base = value_of(&function(&body));
        let in_if = function(&format!("if c {{ {body} }}"));
        let in_closure = function(&format!("let _c = || {{ {body} }};"));
        prop_assert!(value_of(&in_if) > base);
        prop_assert!(value_of(&in_closure) >= base);
    }

    #[test]
    fn req_10_the_order_of_the_functions_does_not_change_the_file_value(
        first in arb_nodes(), second in arb_nodes(),
    ) {
        let (mut a, mut b) = (String::new(), String::new());
        render(&first, &mut a);
        render(&second, &mut b);
        let one = format!("fn one(c: bool, a: bool, xs: &[i32]) {{ {a} }}\nfn two(c: bool, a: bool, xs: &[i32]) {{ {b} }}\n");
        let other = format!("fn two(c: bool, a: bool, xs: &[i32]) {{ {b} }}\nfn one(c: bool, a: bool, xs: &[i32]) {{ {a} }}\n");
        prop_assert_eq!(value_of(&one), value_of(&other));
    }
}
