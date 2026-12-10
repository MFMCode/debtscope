//! Tabla de la gramática de Python.

use crate::table::{FnRule, NameSource, StructRule, Table};

const fn structural(kind: &'static str) -> StructRule {
    StructRule {
        kind,
        requires_field: None,
    }
}

pub static TABLE: Table = Table {
    functions: &[
        FnRule {
            kind: "function_definition",
            name: &[NameSource::Field("name")],
        },
        FnRule {
            kind: "lambda",
            name: &[NameSource::ParentField {
                parent: "assignment",
                field: "left",
            }],
        },
    ],
    structural: &[
        structural("if_statement"),
        structural("conditional_expression"),
        structural("match_statement"),
        structural("for_statement"),
        structural("while_statement"),
        structural("except_clause"),
    ],
    if_like: &["if_statement"],
    hybrid: &["elif_clause", "else_clause"],
    jumps: &[],
    logical: &["boolean_operator"],
    logical_ops: &["and", "or"],
    transparent: &["parenthesized_expression"],
    opaque: &[],
};
