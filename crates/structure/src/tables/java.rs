//! Tabla de la gramática de Java.
//!
//! Esta gramática no distingue la sentencia `switch` de la expresión: las dos son
//! `switch_expression`. El `else` es un *token* hijo del `if` y las etiquetas de
//! `break` y `continue` son un hijo `identifier`, no un campo.

use crate::table::{FnRule, JumpRule, LabelRule, NameSource, StructRule, Table};

const fn structural(kind: &'static str) -> StructRule {
    StructRule {
        kind,
        requires_field: None,
    }
}

pub static TABLE: Table = Table {
    functions: &[
        FnRule {
            kind: "method_declaration",
            name: &[NameSource::Field("name")],
        },
        FnRule {
            kind: "constructor_declaration",
            name: &[NameSource::Field("name")],
        },
        FnRule {
            kind: "lambda_expression",
            name: &[NameSource::ParentField {
                parent: "variable_declarator",
                field: "name",
            }],
        },
    ],
    structural: &[
        structural("if_statement"),
        structural("ternary_expression"),
        structural("switch_expression"),
        structural("for_statement"),
        structural("enhanced_for_statement"),
        structural("while_statement"),
        structural("do_statement"),
        structural("catch_clause"),
    ],
    if_like: &["if_statement"],
    hybrid: &["else"],
    jumps: &[
        JumpRule {
            kind: "break_statement",
            keywords: &[],
            label: LabelRule::ChildKind("identifier"),
        },
        JumpRule {
            kind: "continue_statement",
            keywords: &[],
            label: LabelRule::ChildKind("identifier"),
        },
    ],
    logical: &["binary_expression"],
    logical_ops: &["&&", "||"],
    transparent: &["parenthesized_expression"],
    opaque: &[],
};
