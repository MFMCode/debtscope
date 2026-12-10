//! Tabla de la gramática de Kotlin.
//!
//! Particularidades de esta gramática:
//! - `break` y `continue` sin etiqueta son simples identificadores; con etiqueta
//!   (`break@a`) forman un `labeled_expression` cuyo `label` es el texto `break@`.
//!   La tabla no distingue por texto, así que cualquier expresión con etiqueta
//!   (`run@ { ... }`) suma como un salto: diferencia conocida con SonarSource.
//! - El `else` de `if` es un *token* hijo del `if`; el de `when` está en su rama.
//! - Los accesores (`get`, `set`) y los constructores secundarios no tienen
//!   campo de nombre: sus unidades son anónimas.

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

pub static TABLE: Table = Table {
    functions: &[
        FnRule {
            kind: "function_declaration",
            name: &[NameSource::Field("name")],
        },
        anonymous("secondary_constructor"),
        anonymous("getter"),
        anonymous("setter"),
        anonymous("lambda_literal"),
        anonymous("anonymous_function"),
    ],
    structural: &[
        structural("if_expression"),
        structural("when_expression"),
        structural("for_statement"),
        structural("while_statement"),
        structural("do_while_statement"),
        structural("catch_block"),
    ],
    if_like: &["if_expression"],
    hybrid: &["else"],
    jumps: &[JumpRule {
        kind: "labeled_expression",
        keywords: &[],
        label: LabelRule::ChildKind("label"),
    }],
    logical: &["binary_expression"],
    logical_ops: &["&&", "||"],
    transparent: &["parenthesized_expression"],
    opaque: &[],
};
