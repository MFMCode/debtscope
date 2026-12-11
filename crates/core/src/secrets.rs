//! Hallazgos de secretos y su enmascarado (REQ-15).
//!
//! [`Masked`] es la frontera de REQ-15.4: ninguno de sus constructores admite el valor
//! completo de un secreto, solo el prefijo fijo de la regla y una longitud. Como `core`
//! no tiene ninguna función que convierta un secreto en texto, el informe no puede
//! contener uno.

use std::fmt;

use serde::Serialize;

/// Longitud máxima, en caracteres, del prefijo fijo que muestra [`Masked::with_prefix`].
pub const MAX_MASK_PREFIX: usize = 12;

/// Con qué seguridad un hallazgo es un secreto real.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

/// Un valor ya enmascarado. No hay forma de construirlo desde un valor completo:
///
/// ```compile_fail
/// use debtscope_core::Masked;
/// let _ = Masked(String::from("el valor completo"));
/// ```
///
/// ```compile_fail
/// use debtscope_core::Masked;
/// let _ = Masked::from("el valor completo");
/// ```
///
/// ```compile_fail
/// use debtscope_core::Masked;
/// let _: Masked = String::from("el valor completo").into();
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Masked(String);

impl Masked {
    /// El prefijo fijo de la regla y la longitud del valor: `ghp_…[40]`. `None` si el
    /// prefijo pasa de [`MAX_MASK_PREFIX`] caracteres: un prefijo largo podría ser parte
    /// del valor.
    pub fn with_prefix(prefix: &str, len: usize) -> Option<Self> {
        (prefix.chars().count() <= MAX_MASK_PREFIX).then(|| Self(format!("{prefix}…[{len}]")))
    }

    /// Solo la longitud: `…[24]`.
    pub fn length_only(len: usize) -> Self {
        Self(format!("…[{len}]"))
    }

    /// El tipo y el número de líneas de un bloque: `RSA PRIVATE KEY block…[26 lines]`.
    /// El tipo es el texto de la cabecera (`RSA`, `OPENSSH`…), de una lista cerrada de la
    /// regla, nunca contenido del bloque.
    pub fn block(kind: &str, lines: usize) -> Option<Self> {
        let valid = kind.bytes().all(|b| b.is_ascii_uppercase() || b == b' ')
            && kind.len() <= MAX_MASK_PREFIX;
        valid.then(|| {
            let kind = if kind.is_empty() {
                String::new()
            } else {
                format!("{kind} ")
            };
            Self(format!("{kind}PRIVATE KEY block…[{lines} lines]"))
        })
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Masked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Un posible secreto en un archivo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecretFinding {
    pub rule: &'static str,
    pub confidence: Confidence,
    pub path: String,
    /// Desde 1.
    pub line: u32,
    pub masked: Masked,
}

/// Totales del bloque de secretos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SecretSummary {
    pub total: u64,
    pub high: u64,
    pub medium: u64,
    pub low: u64,
    /// Hallazgos que una supresión ocultó.
    pub suppressed: u64,
    /// Archivos que se examinaron (los excluidos y los binarios no cuentan).
    pub files_scanned: u64,
}

/// Secretos de todo el repositorio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecretReport {
    pub summary: SecretSummary,
    /// Ordenados por ruta, línea y regla.
    pub findings: Vec<SecretFinding>,
}

impl SecretReport {
    /// Ordena y resume. El resultado no depende del orden de entrada.
    pub fn new(mut findings: Vec<SecretFinding>, suppressed: u64, files_scanned: u64) -> Self {
        findings.sort_by(|a, b| {
            a.path
                .cmp(&b.path)
                .then(a.line.cmp(&b.line))
                .then(a.rule.cmp(b.rule))
        });
        let count = |confidence| {
            findings
                .iter()
                .filter(|finding| finding.confidence == confidence)
                .count() as u64
        };
        let summary = SecretSummary {
            total: findings.len() as u64,
            high: count(Confidence::High),
            medium: count(Confidence::Medium),
            low: count(Confidence::Low),
            suppressed,
            files_scanned,
        };
        Self { summary, findings }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn finding(path: &str, line: u32, rule: &'static str, confidence: Confidence) -> SecretFinding {
        SecretFinding {
            rule,
            confidence,
            path: path.to_string(),
            line,
            masked: Masked::length_only(8),
        }
    }

    #[test]
    fn req_15_the_masks_have_the_exact_formats_of_the_spec() {
        assert_eq!(
            Masked::with_prefix("ghp_", 40).unwrap().as_str(),
            "ghp_…[40]"
        );
        assert_eq!(Masked::length_only(24).as_str(), "…[24]");
        assert_eq!(
            Masked::block("RSA", 26).unwrap().as_str(),
            "RSA PRIVATE KEY block…[26 lines]"
        );
        assert_eq!(
            Masked::block("", 3).unwrap().as_str(),
            "PRIVATE KEY block…[3 lines]"
        );
        assert_eq!(Masked::length_only(0).to_string(), "…[0]");
    }

    #[test]
    fn req_15_a_prefix_of_more_than_twelve_characters_is_rejected() {
        assert!(Masked::with_prefix("github_pat_", 93).is_some());
        assert!(Masked::with_prefix(&"a".repeat(12), 1).is_some());
        assert!(Masked::with_prefix(&"a".repeat(13), 1).is_none());
        // Cuenta caracteres, no bytes.
        assert!(Masked::with_prefix(&"é".repeat(12), 1).is_some());
        assert!(Masked::with_prefix(&"é".repeat(13), 1).is_none());
        assert!(Masked::with_prefix("", 5).is_some());
    }

    #[test]
    fn req_15_a_block_kind_is_only_uppercase_letters_and_spaces() {
        for kind in ["RSA", "EC", "OPENSSH", "ENCRYPTED", "PGP"] {
            assert!(Masked::block(kind, 1).is_some(), "{kind}");
        }
        for kind in ["rsa", "RSA1", "RSA\\n", "SECRET=abcdef", &"A".repeat(13)] {
            assert!(Masked::block(kind, 1).is_none(), "{kind:?}");
        }
    }

    #[test]
    fn req_15_the_findings_serialize_with_a_plain_masked_string() {
        let value =
            serde_json::to_value(finding("a.env", 3, "github_token", Confidence::High)).unwrap();
        assert_eq!(
            value,
            json!({"rule": "github_token", "confidence": "high", "path": "a.env",
                   "line": 3, "masked": "…[8]"})
        );
        for (confidence, name) in [(Confidence::Medium, "medium"), (Confidence::Low, "low")] {
            assert_eq!(serde_json::to_value(confidence).unwrap(), json!(name));
        }
    }

    #[test]
    fn req_15_the_report_sorts_by_path_line_and_rule_and_counts_each_confidence() {
        let report = SecretReport::new(
            vec![
                finding("b.txt", 1, "z_rule", Confidence::Low),
                finding("a.txt", 9, "a_rule", Confidence::High),
                finding("a.txt", 2, "b_rule", Confidence::Medium),
                finding("a.txt", 2, "a_rule", Confidence::High),
            ],
            3,
            10,
        );
        let order: Vec<_> = report
            .findings
            .iter()
            .map(|f| (f.path.as_str(), f.line, f.rule))
            .collect();
        assert_eq!(
            order,
            [
                ("a.txt", 2, "a_rule"),
                ("a.txt", 2, "b_rule"),
                ("a.txt", 9, "a_rule"),
                ("b.txt", 1, "z_rule")
            ]
        );
        assert_eq!(
            report.summary,
            SecretSummary {
                total: 4,
                high: 2,
                medium: 1,
                low: 1,
                suppressed: 3,
                files_scanned: 10
            }
        );
    }

    #[test]
    fn req_15_an_empty_report_has_zero_counts_and_keeps_its_scanned_files() {
        let report = SecretReport::new(Vec::new(), 0, 7);
        assert_eq!(report.summary.total, 0);
        assert_eq!(report.summary.files_scanned, 7);
        assert!(report.findings.is_empty());
    }
}
