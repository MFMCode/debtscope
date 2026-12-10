//! Una tabla por lenguaje.

pub mod java;
pub mod javascript;
pub mod kotlin;
pub mod python;
pub mod rust;
pub mod typescript;

use crate::Grammar;
use crate::table::Table;

/// La tabla de una gramática, o `None` si todavía no tiene.
pub fn table_for(grammar: Grammar) -> Option<&'static Table> {
    match grammar {
        Grammar::Rust => Some(&rust::TABLE),
        Grammar::Python => Some(&python::TABLE),
        Grammar::TypeScript | Grammar::Tsx => Some(&typescript::TABLE),
        Grammar::JavaScript => Some(&javascript::TABLE),
        Grammar::Java => Some(&java::TABLE),
        Grammar::Kotlin => Some(&kotlin::TABLE),
        _ => None,
    }
}
