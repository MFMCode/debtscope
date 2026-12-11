//! Secretos por entropía: una asignación a un nombre que suena a secreto de un literal de
//! cadena que parece aleatorio. Es la regla de menor confianza (media o baja).

use std::collections::HashMap;
use std::sync::OnceLock;

use debtscope_core::Confidence;
use regex::Regex;

/// Longitud máxima, en bytes, de una línea que se evalúa: una enorme (un archivo minificado,
/// datos en una línea) no es una asignación y costaría tiempo para nada.
pub const MAX_LINE: usize = 16 * 1024;

/// Segmentos de un nombre que lo hacen sonar a secreto.
const SECRET_SEGMENTS: &[&str] = &[
    "key",
    "token",
    "secret",
    "password",
    "passwd",
    "credential",
    "credentials",
    "apikey",
];

/// Segmentos que dicen que el valor describe un secreto sin serlo (`public_key`, `key_path`,
/// `token_url`, `secret_name`).
const NOT_THE_SECRET: &[&str] = &[
    "public", "path", "file", "url", "uri", "name", "type", "id", "length", "size", "format",
    "label", "field", "prefix", "suffix", "header", "env", "var", "dir", "cache", "provider",
];

/// Bits por carácter y longitud mínima de cada confianza.
const MEDIUM: (f64, usize) = (3.5, 16);
const LOW: (f64, usize) = (3.0, 8);

/// Una asignación `nombre = "valor"`, `nombre: "valor"`, `"nombre": "valor"` o `nombre := 'valor'`.
fn assignment() -> &'static Regex {
    static ASSIGNMENT: OnceLock<Regex> = OnceLock::new();
    ASSIGNMENT.get_or_init(|| {
        Regex::new(r#"([A-Za-z_][A-Za-z0-9_.\-]*)["']?\s*(?::=|=>|=|:)\s*(?:"([^"]*)"|'([^']*)')"#)
            .expect("la expresión de asignación no compila")
    })
}

/// Parte un nombre en segmentos en minúsculas: por cualquier carácter que no sea una letra o
/// un dígito y en cada cambio de minúscula a mayúscula (`dbPassword` → `db`, `password`).
fn segments(name: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                parts.push(std::mem::take(&mut current));
            }
            previous_lower = false;
            continue;
        }
        if c.is_uppercase() && previous_lower && !current.is_empty() {
            parts.push(std::mem::take(&mut current));
        }
        previous_lower = c.is_lowercase() || c.is_ascii_digit();
        current.extend(c.to_lowercase());
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Si el nombre suena a secreto: algún segmento lo es y ninguno dice que el valor no lo sea.
pub(crate) fn is_secret_name(name: &str) -> bool {
    let parts = segments(name);
    parts
        .iter()
        .any(|part| SECRET_SEGMENTS.contains(&part.as_str()))
        && !parts
            .iter()
            .any(|part| NOT_THE_SECRET.contains(&part.as_str()))
}

/// Entropía de Shannon, en bits por carácter.
pub(crate) fn shannon(value: &str) -> f64 {
    let mut counts: HashMap<char, usize> = HashMap::new();
    let mut total = 0usize;
    for c in value.chars() {
        *counts.entry(c).or_default() += 1;
        total += 1;
    }
    let total = total as f64;
    -counts
        .values()
        .map(|count| {
            let p = *count as f64 / total;
            p * p.log2()
        })
        .sum::<f64>()
}

/// Si el valor es una referencia a un secreto en vez del secreto: `${VAR}`, `$VAR`,
/// `{{ var }}`, una llamada (que cubre también `%(var)s`) o una URL.
fn is_reference(value: &str) -> bool {
    value.starts_with('$')
        || value.contains("${")
        || value.contains("{{")
        || value.contains('(')
        || value.contains("://")
}

/// Si el valor es un identificador: palabras de letras separadas por `_`, `:`, `.` o `-`, sin
/// ningún dígito (`CARGO_CACHE_RUSTC_INFO`, `cargo:token`). Un secreto casi siempre lleva dígitos.
fn is_identifier(value: &str) -> bool {
    value.chars().any(|c| matches!(c, '_' | ':' | '.' | '-'))
        && value
            .split(['_', ':', '.', '-'])
            .all(|word| !word.is_empty() && word.chars().all(char::is_alphabetic))
}

/// La confianza de un valor, si parece un secreto: sin espacios, que no sea una referencia ni
/// un valor de relleno, y con la entropía y la longitud de la spec.
pub(crate) fn confidence_of(value: &str) -> Option<Confidence> {
    let length = value.chars().count();
    if length < LOW.1
        || value.chars().any(char::is_whitespace)
        || is_reference(value)
        || is_identifier(value)
        || crate::placeholder::is_placeholder(value)
    {
        return None;
    }
    let bits = shannon(value);
    if bits >= MEDIUM.0 && length >= MEDIUM.1 {
        Some(Confidence::Medium)
    } else if bits >= LOW.0 {
        Some(Confidence::Low)
    } else {
        None
    }
}

/// Los hallazgos de una línea: la confianza y la longitud, en caracteres, de cada valor.
pub(crate) fn scan_line(line: &str) -> Vec<(Confidence, usize)> {
    if line.len() > MAX_LINE || !(line.contains('"') || line.contains('\'')) {
        return Vec::new();
    }
    assignment()
        .captures_iter(line)
        .filter_map(|captures| {
            let name = captures.get(1)?.as_str();
            let value = captures.get(2).or_else(|| captures.get(3))?.as_str();
            if !is_secret_name(name) {
                return None;
            }
            confidence_of(value).map(|confidence| (confidence, value.chars().count()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random(length: usize, seed: usize) -> String {
        let alphabet: Vec<char> = "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4fH6kM8nP0rS"
            .chars()
            .collect();
        (0..length)
            .map(|i| alphabet[(i * 7 + 3 + seed) % alphabet.len()])
            .collect()
    }

    #[test]
    fn req_15_names_are_split_by_separators_and_case_changes() {
        assert_eq!(segments("db_password"), ["db", "password"]);
        assert_eq!(segments("apiKey"), ["api", "key"]);
        assert_eq!(segments("API_KEY"), ["api", "key"]);
        assert_eq!(segments("config.auth-token"), ["config", "auth", "token"]);
        assert_eq!(segments("monkey"), ["monkey"]);
        assert_eq!(segments("__x__"), ["x"]);
        assert!(segments("").is_empty());
    }

    #[test]
    fn req_15_a_name_sounds_like_a_secret_by_a_whole_segment() {
        for yes in [
            "key",
            "api_key",
            "apiKey",
            "db_password",
            "DB_PASSWORD",
            "token",
            "authToken",
            "client_secret",
            "passwd",
            "credential",
            "credentials",
            "apikey",
            "config.secret",
        ] {
            assert!(is_secret_name(yes), "{yes}");
        }
        for no in [
            "monkey",
            "keyboard",
            "tokenizer",
            "secretary",
            "username",
            "public_key",
            "key_path",
            "token_url",
            "secret_name",
            "keyId",
            "password_length",
            "name",
            "",
        ] {
            assert!(!is_secret_name(no), "{no}");
        }
    }

    #[test]
    fn req_15_shannon_entropy_is_zero_for_one_symbol_and_grows_with_variety() {
        assert!(shannon("aaaaaaaa").abs() < 1e-12);
        assert!((shannon("abab") - 1.0).abs() < 1e-12);
        assert!((shannon("abcd") - 2.0).abs() < 1e-12);
        assert!(shannon(&random(32, 0)) > 3.5);
        assert!(shannon("é") == 0.0);
    }

    #[test]
    fn req_15_the_confidence_depends_on_entropy_and_length() {
        assert_eq!(confidence_of(&random(32, 0)), Some(Confidence::Medium));
        assert_eq!(confidence_of(&random(16, 1)), Some(Confidence::Medium));
        assert_eq!(confidence_of(&random(12, 2)), Some(Confidence::Low));
        assert_eq!(confidence_of(&random(8, 3)), Some(Confidence::Low));
        assert_eq!(confidence_of(&random(7, 4)), None);
        // Entropía justo bajo cada umbral: 3 bits y 8 caracteres es el mínimo de la baja.
        // Con un dígito ya no es un identificador.
        assert_eq!(confidence_of("some_token_1x"), Some(Confidence::Low));
        assert_eq!(confidence_of("abcdefgh"), Some(Confidence::Low));
        assert_eq!(confidence_of("abcdefg1"), Some(Confidence::Low));
        assert_eq!(confidence_of("aabbccdd"), None);
        assert_eq!(confidence_of("abcdabcdabcdabcd"), None);
    }

    #[test]
    fn req_15_references_placeholders_and_prose_are_not_secrets() {
        let value = random(24, 5);
        for reference in [
            format!("${{{value}}}"),
            format!("${value}"),
            format!("{{{{ {value} }}}}"),
            format!("%({value})s"),
            format!("{value}()"),
            format!("https://u:{value}@host"),
            format!("has some {value} spaces"),
            "changeme_please_now_ok".to_string(),
            "a".repeat(24),
            format!("<{value}>"),
            "CARGO_CACHE_RUSTC_INFO".to_string(),
            "cargo:token".to_string(),
            "some.dotted.identifier".to_string(),
            "kebab-case-identifier".to_string(),
        ] {
            assert_eq!(confidence_of(&reference), None, "{reference}");
        }
    }

    #[test]
    fn req_15_lines_are_read_as_assignments_in_the_common_syntaxes() {
        let value = random(32, 6);
        for line in [
            format!("api_key = \"{value}\""),
            format!("apiKey: '{value}'"),
            format!("\"db_password\": \"{value}\","),
            format!("const token := \"{value}\""),
            format!("secret => \"{value}\""),
            format!("config.authToken=\"{value}\";"),
        ] {
            let found = scan_line(&line);
            assert_eq!(found, [(Confidence::Medium, 32)], "{line}");
        }
        for line in [
            format!("username = \"{value}\""),
            format!("api_key = {value}"),
            format!("monkey = \"{value}\""),
            "api_key = os.environ[\"TOKEN\"]".to_string(),
            "password = \"${DB_PASSWORD}\"".to_string(),
            "secret = \"changeme\"".to_string(),
            "key = \"aaaaaaaaaaaaaaaa\"".to_string(),
            String::new(),
        ] {
            assert!(scan_line(&line).is_empty(), "{line}");
        }
    }

    #[test]
    fn req_15_a_line_over_the_limit_is_not_evaluated() {
        let value = random(32, 7);
        let fits = format!("api_key = \"{value}\"{}", " ".repeat(MAX_LINE - 50));
        assert!(fits.len() <= MAX_LINE);
        assert_eq!(scan_line(&fits).len(), 1);
        let too_long = format!("{fits}{}", " ".repeat(100));
        assert!(too_long.len() > MAX_LINE);
        assert!(scan_line(&too_long).is_empty());
    }

    #[test]
    fn req_15_each_kind_of_reference_is_rejected_on_its_own() {
        let value = random(24, 8);
        for reference in [
            format!("${value}"),
            format!("{value}${{x}}"),
            format!("{value}{{{{x}}}}"),
            format!("{value}(x"),
            format!("{value}://x"),
        ] {
            assert_eq!(confidence_of(&reference), None, "{reference}");
        }
        assert!(confidence_of(&value).is_some());
    }

    #[test]
    fn req_15_the_line_limit_is_sixteen_kibibytes_and_a_line_of_exactly_that_size_is_read() {
        assert_eq!(MAX_LINE, 16_384);
        let value = random(32, 9);
        let base = format!("api_key = \"{value}\"");
        let exact = format!("{base}{}", " ".repeat(MAX_LINE - base.len()));
        assert_eq!(exact.len(), MAX_LINE);
        assert_eq!(scan_line(&exact).len(), 1);
        assert!(scan_line(&format!("{exact} ")).is_empty());
    }
}
