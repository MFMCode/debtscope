//! Complejidad cognitiva por función, calculada sobre el árbol sintáctico de
//! `tree-sitter`.
//!
//! El motor no conoce ningún lenguaje: lo que cuenta cada nodo se describe en
//! una tabla de datos por gramática (`table`), que `compile` valida contra la
//! gramática y convierte en un vector indexado por identificador de nodo.

pub mod compile;
pub mod engine;
pub mod grammar;
pub mod table;
pub mod tables;

pub use engine::{Limits, analyze};
pub use grammar::Grammar;
