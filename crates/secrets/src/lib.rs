//! Detección de secretos en texto.
//!
//! El valor completo de un secreto no sale de este crate: los hallazgos llevan
//! solo el valor enmascarado (REQ-15.4). El crate recibe texto y devuelve hallazgos; no
//! abre archivos.

mod engine;
mod placeholder;
mod rules;

pub use engine::{ScanResult, redact, scan_text};
pub use placeholder::is_placeholder;
pub use rules::{PRIVATE_KEY_RULE, RULES, Rule};
