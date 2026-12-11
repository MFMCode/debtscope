//! Las reglas de alta confianza, como datos.
//!
//! Cada regla es un formato exacto (prefijo y longitud) para no dar falsos positivos. El
//! motor `regex` no tiene *lookaround* y `\b` falla junto a `-` y `_`, así que el límite
//! de palabra se comprueba en código (véase `engine`).

use std::sync::OnceLock;

use debtscope_core::Confidence;
use regex::Regex;

/// Una regla de formato fijo: un prefijo, un cuerpo de caracteres de una clase y una
/// longitud.
#[derive(Debug)]
pub struct Rule {
    pub id: &'static str,
    pub confidence: Confidence,
    /// Prefijos admitidos; todos de la misma longitud, que es la que se muestra enmascarada.
    pub prefixes: &'static [&'static str],
    /// Clase de caracteres del cuerpo, en sintaxis de `regex` (por ejemplo `[A-Z2-7]`).
    pub class: &'static str,
    /// Caracteres de la clase con los que las pruebas fabrican un cuerpo.
    pub sample: &'static str,
    /// Longitud del cuerpo: exacta o, con `at_least`, mínima.
    pub length: usize,
    pub at_least: bool,
    /// Si un byte continúa la clave: pegado antes o después, la convierte en parte de una
    /// palabra más larga.
    pub continues: fn(u8) -> bool,
}

fn alphanumeric(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

fn alphanumeric_or_underscore(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn alphanumeric_or_hyphen(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

fn url_safe(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')
}

/// La regla de la clave privada, que no es de formato fijo y la lleva el motor.
pub const PRIVATE_KEY_RULE: &str = "private_key";

pub const RULES: &[Rule] = &[
    Rule {
        id: "aws_access_key_id",
        confidence: Confidence::High,
        prefixes: &["AKIA", "ASIA", "ABIA", "ACCA"],
        class: "[A-Z2-7]",
        sample: "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567",
        length: 16,
        at_least: false,
        continues: alphanumeric,
    },
    Rule {
        id: "github_token",
        confidence: Confidence::High,
        prefixes: &["ghp_", "gho_", "ghu_", "ghs_", "ghr_"],
        class: "[A-Za-z0-9]",
        sample: "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS",
        length: 36,
        at_least: false,
        continues: alphanumeric,
    },
    Rule {
        id: "github_fine_grained_token",
        confidence: Confidence::High,
        prefixes: &["github_pat_"],
        class: "[A-Za-z0-9_]",
        sample: "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS_",
        length: 82,
        at_least: false,
        continues: alphanumeric_or_underscore,
    },
    Rule {
        id: "slack_token",
        confidence: Confidence::High,
        prefixes: &["xoxb-", "xoxa-", "xoxp-", "xoxr-", "xoxs-"],
        class: "[A-Za-z0-9-]",
        sample: "1234567890aB3dE5gH7jK9-mN1pQ3sT5vW7yZ2",
        length: 24,
        at_least: true,
        continues: alphanumeric_or_hyphen,
    },
    Rule {
        id: "stripe_live_key",
        confidence: Confidence::High,
        prefixes: &["sk_live_", "rk_live_"],
        class: "[A-Za-z0-9]",
        sample: "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS",
        length: 24,
        at_least: true,
        continues: alphanumeric,
    },
    Rule {
        id: "google_api_key",
        confidence: Confidence::High,
        prefixes: &["AIza"],
        class: "[A-Za-z0-9_-]",
        sample: "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS-_",
        length: 35,
        at_least: false,
        continues: url_safe,
    },
    Rule {
        id: "npm_token",
        confidence: Confidence::High,
        prefixes: &["npm_"],
        class: "[A-Za-z0-9]",
        sample: "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS",
        length: 36,
        at_least: false,
        continues: alphanumeric,
    },
    Rule {
        id: "pypi_token",
        confidence: Confidence::High,
        prefixes: &["pypi-"],
        class: "[A-Za-z0-9_-]",
        sample: "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS-_",
        length: 70,
        at_least: true,
        continues: url_safe,
    },
];

impl Rule {
    /// La longitud de los prefijos, en bytes.
    pub fn prefix_len(&self) -> usize {
        self.prefixes[0].len()
    }

    fn pattern(&self) -> String {
        let alternatives = self.prefixes.join("|");
        let quantifier = if self.at_least {
            format!("{{{},}}", self.length)
        } else {
            format!("{{{}}}", self.length)
        };
        format!("(?:{alternatives}){}{quantifier}", self.class)
    }
}

/// Las expresiones regulares de [`RULES`], compiladas una vez y en el mismo orden.
pub(crate) fn compiled() -> &'static [Regex] {
    static COMPILED: OnceLock<Vec<Regex>> = OnceLock::new();
    COMPILED.get_or_init(|| {
        RULES
            .iter()
            .map(|rule| Regex::new(&rule.pattern()).expect("una regla de la tabla no compila"))
            .collect()
    })
}

/// La cabecera de una clave privada: `-----BEGIN [TIPO ]PRIVATE KEY[ BLOCK]-----`.
pub(crate) fn private_key_header() -> &'static Regex {
    static HEADER: OnceLock<Regex> = OnceLock::new();
    HEADER.get_or_init(|| {
        Regex::new(
            r"-----BEGIN ((?:RSA |EC |DSA |OPENSSH |PGP |ENCRYPTED )?)PRIVATE KEY(?: BLOCK)?-----",
        )
        .expect("la cabecera de clave privada no compila")
    })
}
