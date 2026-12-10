//! Tabla de la gramática de Swift.
//!
//! Particularidades de esta gramática:
//! - `break`, `continue` y `return` comparten el nodo `control_transfer_statement`;
//!   la etiqueta está en el campo `result`, así que la regla exige que el nodo
//!   empiece por `break` o `continue` para no tomar `return x` por un salto.
//! - El `else` es un nodo con nombre, hijo del `if` y también del `guard`; solo
//!   cuenta en el primero porque `guard` no es un condicional con `else if`.
//! - `&&` y `||` forman nodos distintos (`conjunction_expression` y
//!   `disjunction_expression`) y los paréntesis son una `tuple_expression`.
//! - Las propiedades calculadas y los `subscript` son un `computed_property` (con
//!   su getter y su setter dentro, o el cuerpo directo en la forma abreviada) y
//!   los observadores un `willset_didset_block`: cada uno es una sola unidad.

use crate::table::{FnRule, JumpRule, LabelRule, NameSource, StructRule, Table};

const fn structural(kind: &'static str) -> StructRule {
    StructRule {
        kind,
        requires_field: None,
    }
}

const fn anonymous(kind: &'static str) -> FnRule {
    FnRule { kind, name: &[] }
}

/// Nombre de una unidad que se asigna a una propiedad (`var x: Int { … }`, `let f = { … }`).
const PROPERTY_NAME: &[NameSource] = &[NameSource::ParentField {
    parent: "property_declaration",
    field: "name",
}];

pub static TABLE: Table = Table {
    functions: &[
        FnRule {
            kind: "function_declaration",
            name: &[NameSource::Field("name")],
        },
        anonymous("init_declaration"),
        anonymous("deinit_declaration"),
        FnRule {
            kind: "computed_property",
            name: PROPERTY_NAME,
        },
        FnRule {
            kind: "willset_didset_block",
            name: PROPERTY_NAME,
        },
        FnRule {
            kind: "lambda_literal",
            name: PROPERTY_NAME,
        },
    ],
    structural: &[
        structural("if_statement"),
        structural("guard_statement"),
        structural("switch_statement"),
        structural("for_statement"),
        structural("while_statement"),
        structural("repeat_while_statement"),
        structural("catch_block"),
        structural("ternary_expression"),
    ],
    if_like: &["if_statement"],
    hybrid: &["else"],
    jumps: &[JumpRule {
        kind: "control_transfer_statement",
        keywords: &["break", "continue"],
        label: LabelRule::Field("result"),
    }],
    logical: &["conjunction_expression", "disjunction_expression"],
    logical_ops: &["&&", "||"],
    transparent: &["tuple_expression"],
    opaque: &[],
};
