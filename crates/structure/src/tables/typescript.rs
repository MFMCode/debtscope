//! Tabla de las gramáticas de TypeScript y TSX (la misma para las dos).

use crate::table::{FnRule, JumpRule, LabelRule, NameSource, StructRule, Table};

const fn structural(kind: &'static str) -> StructRule {
    StructRule {
        kind,
        requires_field: None,
    }
}

/// Nombre de una función anónima según dónde se asigna.
const ASSIGNED: &[NameSource] = &[
    NameSource::Field("name"),
    NameSource::ParentField {
        parent: "variable_declarator",
        field: "name",
    },
    NameSource::ParentField {
        parent: "pair",
        field: "key",
    },
    NameSource::ParentField {
        parent: "public_field_definition",
        field: "name",
    },
    NameSource::ParentField {
        parent: "assignment_expression",
        field: "left",
    },
];

pub static TABLE: Table = Table {
    functions: &[
        FnRule {
            kind: "function_declaration",
            name: &[NameSource::Field("name")],
        },
        FnRule {
            kind: "generator_function_declaration",
            name: &[NameSource::Field("name")],
        },
        FnRule {
            kind: "method_definition",
            name: &[NameSource::Field("name")],
        },
        FnRule {
            kind: "function_expression",
            name: ASSIGNED,
        },
        FnRule {
            kind: "generator_function",
            name: ASSIGNED,
        },
        FnRule {
            kind: "arrow_function",
            name: ASSIGNED,
        },
    ],
    structural: &[
        structural("if_statement"),
        structural("ternary_expression"),
        structural("switch_statement"),
        structural("for_statement"),
        structural("for_in_statement"),
        structural("while_statement"),
        structural("do_statement"),
        structural("catch_clause"),
    ],
    if_like: &["if_statement"],
    hybrid: &["else_clause"],
    jumps: &[
        JumpRule {
            kind: "break_statement",
            keywords: &[],
            label: LabelRule::Field("label"),
        },
        JumpRule {
            kind: "continue_statement",
            keywords: &[],
            label: LabelRule::Field("label"),
        },
    ],
    logical: &["binary_expression"],
    logical_ops: &["&&", "||"],
    transparent: &["parenthesized_expression"],
    opaque: &[],
};
