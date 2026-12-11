//! Tabla de la gramática de Rust.

use crate::table::{FnRule, JumpRule, LabelRule, NameSource, StructRule, Table};

pub static TABLE: Table = Table {
    functions: &[
        FnRule {
            kind: "function_item",
            name: &[NameSource::Field("name")],
        },
        FnRule {
            kind: "closure_expression",
            name: &[NameSource::ParentField {
                parent: "let_declaration",
                field: "pattern",
            }],
        },
    ],
    structural: &[
        StructRule {
            kind: "if_expression",
            requires_field: None,
        },
        StructRule {
            kind: "match_expression",
            requires_field: None,
        },
        StructRule {
            kind: "for_expression",
            requires_field: None,
        },
        StructRule {
            kind: "while_expression",
            requires_field: None,
        },
        StructRule {
            kind: "loop_expression",
            requires_field: None,
        },
        StructRule {
            kind: "let_declaration",
            requires_field: Some("alternative"),
        },
    ],
    if_like: &["if_expression"],
    hybrid: &["else_clause"],
    jumps: &[
        JumpRule {
            kind: "break_expression",
            keywords: &[],
            label: LabelRule::ChildKind("label"),
        },
        JumpRule {
            kind: "continue_expression",
            keywords: &[],
            label: LabelRule::ChildKind("label"),
        },
    ],
    logical: &["binary_expression", "let_chain"],
    logical_ops: &["&&", "||"],
    transparent: &["parenthesized_expression"],
    opaque: &["token_tree"],
};
