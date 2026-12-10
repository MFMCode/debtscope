//! Una tabla por lenguaje.

pub mod python;
pub mod rust;

use crate::Grammar;
use crate::table::Table;

/// La tabla de una gramática, o `None` si todavía no tiene.
pub fn table_for(grammar: Grammar) -> Option<&'static Table> {
    match grammar {
        Grammar::Rust => Some(&rust::TABLE),
        Grammar::Python => Some(&python::TABLE),
        _ => None,
    }
}
