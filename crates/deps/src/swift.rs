//! Swift: `Package.swift` (por patrón) y `Package.resolved` (formatos 1, 2 y 3).
//!
//! `Package.swift` es código: solo se buscan las llamadas `.package(…)` con un recorrido
//! lineal y sin ejecutar nada (REQ-13.4). Lo que no se reconoce con certeza se omite.
//! Ninguna URL llega al resultado: pueden llevar credenciales. De ellas solo se
//! conserva la identidad de SwiftPM, el último segmento de la ruta en minúsculas.

use std::collections::{BTreeMap, HashSet};

use debtscope_core::{DepKind, DepSource, Dependency, Pin};
use serde_json::Value;

use crate::gradle::skip_string;
use crate::node::parse_json;
use crate::{
    LockedPackage, LockedProject, ParseError, ParsedLock, ParsedManifest, is_registry_version,
};

/// Bytes que se examinan, como mucho, tras un `.package(`. Una llamada normal cabe de
/// sobra; el límite acota el trabajo cuando el paréntesis no se cierra nunca.
const MAX_CALL: usize = 4096;

/// Longitud máxima de un valor (versión, rama, revisión o identidad).
const MAX_VALUE: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Str(&'a str),
    Word(&'a str),
    Colon,
    Dot,
    Open,
    Close,
    /// `..<`
    Half,
    /// `...`
    Closed,
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_identity(identity: &str) -> bool {
    !identity.is_empty()
        && identity.len() <= MAX_VALUE
        && identity
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// La identidad de SwiftPM de un repositorio: el último segmento de la ruta de su URL,
/// sin `.git` y en minúsculas. Sin ruta (`https://usuario:clave@host`) no hay
/// identidad, y nunca se devuelve nada que no sea un nombre de repositorio.
pub(crate) fn identity_from_url(url: &str) -> Option<String> {
    let url = url.trim();
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?.1,
        // `git@host:organización/repositorio.git`
        None => url.split_once(':').map_or(url, |(_, path)| path),
    };
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let last = path.trim_end_matches('/').rsplit('/').next()?;
    let name = last.strip_suffix(".git").unwrap_or(last);
    is_identity(name).then(|| name.to_ascii_lowercase())
}

/// Una versión, rama o revisión que se puede mostrar: sin `:` (una rama de Git no
/// puede llevarlo y una URL sí), sin escapes ni espacios.
fn clean(value: &str) -> Option<&str> {
    (!value.is_empty()
        && value.len() <= MAX_VALUE
        && !value
            .chars()
            .any(|c| c == ':' || c == '\\' || c.is_whitespace() || c.is_control()))
    .then_some(value)
}

/// Requisito y `pin` de un argumento (`from:`, `exact:`, `branch:`, `revision:`).
fn labelled(label: &str, value: Option<&str>) -> Option<(Pin, Option<String>)> {
    let pin = match label {
        "from" | "upToNextMinor" => Pin::Range,
        "exact" | "revision" => Pin::Exact,
        "branch" => Pin::Any,
        _ => return None,
    };
    let text = value
        .and_then(clean)
        .map(|value| format!("{label}:{value}"));
    Some((pin, text))
}

fn ranged(low: Option<&str>, high: Option<&str>, operator: &str) -> (Pin, Option<String>) {
    let text = match (low.map(clean), high.map(clean)) {
        (Some(Some(low)), Some(Some(high))) => Some(format!("{low}{operator}{high}")),
        (Some(Some(low)), None) => Some(format!("{low}{operator}")),
        (None, Some(Some(high))) => Some(format!("{operator}{high}")),
        _ => None,
    };
    (Pin::Range, text)
}

fn operator(token: Token) -> &'static str {
    if token == Token::Half { "..<" } else { "..." }
}

/// Qué dice la llamada `.package(…)` ya dividida en componentes.
fn interpret(tokens: &[Token]) -> Option<Dependency> {
    let (mut url, mut path, mut id) = (None, None, None);
    let mut requirement: Option<(Pin, Option<String>)> = None;
    let mut minor = false;
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i..] {
            [Token::Dot, Token::Word("upToNextMinor"), Token::Open, ..] => {
                minor = true;
                i += 3;
            }
            [Token::Dot, Token::Word("upToNextMajor"), Token::Open, ..] => i += 3,
            [
                Token::Dot,
                Token::Word(label @ ("exact" | "branch" | "revision")),
                Token::Open,
                rest @ ..,
            ] => {
                let value = match rest {
                    [Token::Str(value), ..] => Some(*value),
                    _ => None,
                };
                if requirement.is_none() {
                    requirement = labelled(label, value);
                }
                i += 3;
            }
            [Token::Word(label), Token::Colon, rest @ ..] => {
                let value = match rest {
                    [Token::Str(value), ..] => Some(*value),
                    _ => None,
                };
                i += if value.is_some() { 3 } else { 2 };
                match *label {
                    "url" => url = value,
                    "path" => path = value,
                    "id" => id = value,
                    "from" if requirement.is_none() => {
                        requirement = labelled(if minor { "upToNextMinor" } else { "from" }, value);
                    }
                    "exact" | "branch" | "revision" if requirement.is_none() => {
                        requirement = labelled(label, value);
                    }
                    _ => {}
                }
            }
            [
                Token::Str(low),
                op @ (Token::Half | Token::Closed),
                Token::Str(high),
                ..,
            ] => {
                requirement.get_or_insert_with(|| ranged(Some(*low), Some(*high), operator(*op)));
                i += 3;
            }
            [Token::Str(low), op @ Token::Closed, ..] => {
                requirement.get_or_insert_with(|| ranged(Some(*low), None, operator(*op)));
                i += 2;
            }
            [op @ (Token::Half | Token::Closed), Token::Str(high), ..] => {
                requirement.get_or_insert_with(|| ranged(None, Some(*high), operator(*op)));
                i += 2;
            }
            _ => i += 1,
        }
    }
    let (pin, requirement) = match requirement {
        Some((pin, text)) => (Some(pin), text),
        None => (None, None),
    };
    if let Some(url) = url {
        return Some(Dependency {
            name: identity_from_url(url)?,
            requirement,
            kind: DepKind::Runtime,
            source: DepSource::Git,
            pin,
            resolved: None,
        });
    }
    if let Some(id) = id {
        return Some(Dependency {
            name: Some(id.to_ascii_lowercase()).filter(|id| is_identity(id))?,
            requirement,
            kind: DepKind::Runtime,
            source: DepSource::Registry,
            pin,
            resolved: None,
        });
    }
    let name = path?.trim_end_matches('/').rsplit('/').next()?;
    let valid = !matches!(name, "" | "." | "..")
        && name.len() <= MAX_VALUE
        && !name.chars().any(|c| c.is_control());
    valid.then(|| Dependency {
        name: name.to_ascii_lowercase(),
        requirement: None,
        kind: DepKind::Runtime,
        source: DepSource::Path,
        pin: None,
        resolved: None,
    })
}

/// Lee la llamada cuyo paréntesis de apertura acaba justo antes de `start`. Devuelve la
/// dependencia y dónde sigue el texto. Si aparece otro `.package(` antes de cerrar, esta
/// llamada se descarta y la lectura sigue en el nuevo.
fn call(text: &str, start: usize) -> (Option<Dependency>, usize) {
    let bytes = text.as_bytes();
    let limit = (start + MAX_CALL).min(bytes.len());
    let mut tokens = Vec::new();
    let mut depth = 1usize;
    let mut at = start;
    while at < limit {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                at += bytes[at..limit]
                    .iter()
                    .position(|&b| b == b'\n')
                    .unwrap_or(limit - at);
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at = bytes
                    .get(at + 2..limit)
                    .unwrap_or_default()
                    .windows(2)
                    .position(|pair| pair == b"*/")
                    .map_or(limit, |end| at + 2 + end + 2);
            }
            b'"' => {
                let end = skip_string(text, at);
                let closed =
                    end >= at + 2 && bytes[end - 1] == b'"' && !text[at..].starts_with("\"\"\"");
                tokens.push(Token::Str(if closed { &text[at + 1..end - 1] } else { "" }));
                at = end;
            }
            b'(' => {
                depth += 1;
                tokens.push(Token::Open);
                at += 1;
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return (interpret(&tokens), at + 1);
                }
                tokens.push(Token::Close);
                at += 1;
            }
            b':' => {
                tokens.push(Token::Colon);
                at += 1;
            }
            b'.' => {
                let rest = &bytes[at..];
                if rest.starts_with(b".package(") {
                    return (None, at);
                } else if rest.starts_with(b"...") {
                    tokens.push(Token::Closed);
                    at += 3;
                } else if rest.starts_with(b"..<") {
                    tokens.push(Token::Half);
                    at += 3;
                } else {
                    tokens.push(Token::Dot);
                    at += 1;
                }
            }
            b if is_word(b) => {
                let start = at;
                while bytes.get(at).is_some_and(|&b| is_word(b)) {
                    at += 1;
                }
                tokens.push(Token::Word(&text[start..at]));
            }
            _ => at += 1,
        }
    }
    (None, limit)
}

/// Las dependencias de un `Package.swift`. Nunca falla.
pub fn parse_package(text: &str) -> ParsedManifest {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                at += bytes[at..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .unwrap_or(bytes.len() - at);
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at = text[at + 2..]
                    .find("*/")
                    .map_or(bytes.len(), |end| at + 2 + end + 2);
            }
            b'"' => at = skip_string(text, at),
            b'.' if bytes[at..].starts_with(b".package(") => {
                let (dependency, end) = call(text, at + ".package(".len());
                found.extend(dependency);
                at = end.max(at + 1);
            }
            _ => at += 1,
        }
    }
    let mut seen = HashSet::new();
    found.retain(|dependency: &Dependency| seen.insert(dependency.name.clone()));
    found.sort_by(|a, b| a.name.cmp(&b.name));
    ParsedManifest {
        declared: found,
        ..ParsedManifest::default()
    }
}

/// Versión de los formatos de `Package.resolved` que se leen.
const FORMATS: std::ops::RangeInclusive<i64> = 1..=3;

/// `Package.resolved`: la versión de cada paquete por su identidad.
pub fn parse_resolved(text: &str) -> Result<ParsedLock, ParseError> {
    let root = parse_json(text)?;
    let root = root.as_object().ok_or_else(ParseError::malformed)?;
    let format = root
        .get("version")
        .and_then(Value::as_i64)
        .ok_or_else(ParseError::malformed)?;
    if !FORMATS.contains(&format) {
        return Err(ParseError::unsupported_version());
    }
    let pins = if format == 1 {
        root.get("object")
            .and_then(Value::as_object)
            .and_then(|object| object.get("pins"))
    } else {
        root.get("pins")
    };
    let pins = pins
        .and_then(Value::as_array)
        .ok_or_else(ParseError::malformed)?;

    let text_of = |pin: &serde_json::Map<String, Value>, field: &str| {
        pin.get(field).and_then(Value::as_str).map(str::to_string)
    };
    let mut seen = HashSet::new();
    let mut packages = Vec::new();
    let mut resolved = BTreeMap::new();
    for pin in pins {
        let pin = pin.as_object().ok_or_else(ParseError::malformed)?;
        let identity = if format == 1 {
            text_of(pin, "repositoryURL")
                .and_then(|url| identity_from_url(&url))
                .or_else(|| {
                    text_of(pin, "package")
                        .map(|name| name.to_ascii_lowercase())
                        .filter(|name| is_identity(name))
                })
        } else {
            text_of(pin, "identity")
                .map(|identity| identity.to_ascii_lowercase())
                .filter(|identity| is_identity(identity))
                .or_else(|| text_of(pin, "location").and_then(|url| identity_from_url(&url)))
        };
        let version = pin
            .get("state")
            .and_then(Value::as_object)
            .and_then(|state| text_of(state, "version"))
            .filter(|version| is_registry_version(version));
        let (Some(identity), Some(version)) = (identity, version) else {
            continue;
        };
        if seen.insert((identity.clone(), version.clone())) {
            resolved
                .entry(identity.clone())
                .or_insert_with(|| version.clone());
            packages.push(LockedPackage {
                name: identity,
                version,
            });
        }
    }
    Ok(ParsedLock {
        packages,
        projects: vec![LockedProject {
            key: String::new(),
            resolved,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::DepErrorReason;

    fn package(text: &str) -> Vec<Dependency> {
        parse_package(text).declared
    }

    fn find<'a>(declared: &'a [Dependency], name: &str) -> &'a Dependency {
        declared
            .iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("falta {name} en {declared:?}"))
    }

    fn requirement(dependency: &Dependency) -> (Option<Pin>, Option<&str>) {
        (dependency.pin, dependency.requirement.as_deref())
    }

    const MANIFEST: &str = r#"// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "App",
    dependencies: [
        .package(url: "https://github.com/apple/swift-argument-parser.git", from: "1.0.0"),
        .package(url: "https://github.com/Alamofire/Alamofire", exact: "5.8.0"),
        .package(url: "https://github.com/vapor/vapor.git", branch: "main"),
        .package(url: "https://github.com/pointfreeco/swift-snapshot-testing", revision: "0123456789abcdef"),
        .package(url: "https://github.com/a/range-half", "1.0.0"..<"2.0.0"),
        .package(url: "https://github.com/a/range-closed", "1.0.0"..."2.0.0"),
        .package(url: "https://github.com/a/major", .upToNextMajor(from: "1.2.0")),
        .package(url: "https://github.com/a/minor", .upToNextMinor(from: "1.2.0")),
        .package(url: "https://github.com/a/legacy-exact", .exact("3.0.0")),
        .package(url: "https://github.com/a/legacy-branch", .branch("develop")),
        .package(url: "https://github.com/a/legacy-revision", .revision("fedcba98")),
        .package(name: "Named", url: "https://github.com/a/named.git", from: "2.0.0"),
        .package(path: "../LocalKit"),
    ],
    targets: [.target(name: "App")]
)
"#;

    #[test]
    fn req_13_package_swift_dependencies_are_read_with_their_pin() {
        let declared = package(MANIFEST);
        assert_eq!(declared.len(), 13);
        let from = find(&declared, "swift-argument-parser");
        assert_eq!(requirement(from), (Some(Pin::Range), Some("from:1.0.0")));
        assert_eq!((from.source, from.kind), (DepSource::Git, DepKind::Runtime));
        assert_eq!(
            requirement(find(&declared, "alamofire")),
            (Some(Pin::Exact), Some("exact:5.8.0"))
        );
        assert_eq!(
            requirement(find(&declared, "vapor")),
            (Some(Pin::Any), Some("branch:main"))
        );
        assert_eq!(
            requirement(find(&declared, "swift-snapshot-testing")),
            (Some(Pin::Exact), Some("revision:0123456789abcdef"))
        );
        assert_eq!(
            requirement(find(&declared, "range-half")),
            (Some(Pin::Range), Some("1.0.0..<2.0.0"))
        );
        assert_eq!(
            requirement(find(&declared, "range-closed")),
            (Some(Pin::Range), Some("1.0.0...2.0.0"))
        );
        assert_eq!(
            requirement(find(&declared, "major")),
            (Some(Pin::Range), Some("from:1.2.0"))
        );
        assert_eq!(
            requirement(find(&declared, "minor")),
            (Some(Pin::Range), Some("upToNextMinor:1.2.0"))
        );
        assert_eq!(
            requirement(find(&declared, "legacy-exact")),
            (Some(Pin::Exact), Some("exact:3.0.0"))
        );
        assert_eq!(
            requirement(find(&declared, "legacy-branch")),
            (Some(Pin::Any), Some("branch:develop"))
        );
        assert_eq!(
            requirement(find(&declared, "legacy-revision")),
            (Some(Pin::Exact), Some("revision:fedcba98"))
        );
        assert_eq!(
            requirement(find(&declared, "named")),
            (Some(Pin::Range), Some("from:2.0.0"))
        );
    }

    #[test]
    fn req_13_a_local_package_has_no_pin_and_no_requirement() {
        let declared = package(MANIFEST);
        let local = find(&declared, "localkit");
        assert_eq!(
            (local.source, local.pin, &local.requirement, &local.resolved),
            (DepSource::Path, None, &None, &None)
        );
    }

    #[test]
    fn req_13_a_registry_package_is_read_by_its_identity() {
        let declared = package(".package(id: \"Scope.Name\", from: \"1.0.0\")");
        let dependency = find(&declared, "scope.name");
        assert_eq!(dependency.source, DepSource::Registry);
        assert_eq!(dependency.pin, Some(Pin::Range));
    }

    #[test]
    fn req_13_swiftpm_identities_come_from_the_last_segment_of_the_url() {
        for (url, identity) in [
            ("https://github.com/Apple/Swift-Log.git", Some("swift-log")),
            ("https://github.com/apple/swift-log/", Some("swift-log")),
            ("git@github.com:apple/swift-nio.git", Some("swift-nio")),
            ("ssh://git@host:2222/team/Repo.git", Some("repo")),
            ("https://host/a/b.git?ref=x#frag", Some("b")),
            ("https://usuario:clave@host", None),
            ("https://usuario:clave@host/", None),
            ("usuario:clave@host", None),
            ("https://host/a/b c", None),
            ("", None),
            ("https://host/.git", None),
        ] {
            assert_eq!(identity_from_url(url).as_deref(), identity, "{url}");
        }
    }

    #[test]
    fn req_13_credentials_in_a_url_never_reach_the_result() {
        let declared = package(
            r#".package(url: "https://user:SENTINELTOKEN123@example.invalid/org/secret-repo.git", from: "1.0.0"),
.package(url: "https://user:SENTINELTOKEN123@example.invalid", from: "1.0.0"),
.package(url: "https://example.invalid/org/other.git", branch: "https://user:SENTINELTOKEN123@example.invalid/x"),
.package(url: "https://example.invalid/org/third.git", revision: "SENTINELTOKEN123:abc")"#,
        );
        let shown = format!("{declared:?}");
        assert!(!shown.contains("SENTINELTOKEN123"), "{shown}");
        assert!(!shown.contains("example.invalid"), "{shown}");
        let names: Vec<&str> = declared.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["other", "secret-repo", "third"]);
        // Sin un valor que se pueda mostrar queda el `pin` y no el texto.
        assert_eq!(
            requirement(find(&declared, "other")),
            (Some(Pin::Any), None)
        );
        assert_eq!(
            requirement(find(&declared, "third")),
            (Some(Pin::Exact), None)
        );
    }

    #[test]
    fn req_13_comments_and_strings_do_not_declare_packages() {
        let declared = package(
            r#"
// .package(url: "https://github.com/a/commented", from: "1.0.0"),
/* .package(url: "https://github.com/a/block", from: "1.0.0") */
let text = ".package(url: \"https://github.com/a/in-string\", from: \"1.0.0\")"
let multi = """
.package(url: "https://github.com/a/in-multiline", from: "1.0.0")
"""
.package(url: "https://github.com/a/real", from: "1.0.0") // .package(url: "https://github.com/a/trailing", from: "1.0.0")
"#,
        );
        let names: Vec<&str> = declared.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["real"]);
    }

    #[test]
    fn req_13_a_call_may_span_lines_and_carry_comments() {
        let declared = package(
            ".package(\n    url: \"https://github.com/a/wrapped.git\", // origen\n    from: \"1.0.0\" /* mínimo */\n)",
        );
        assert_eq!(
            requirement(find(&declared, "wrapped")),
            (Some(Pin::Range), Some("from:1.0.0"))
        );
    }

    #[test]
    fn req_13_interpolated_versions_keep_the_pin_and_drop_the_text() {
        let declared = package(
            ".package(url: \"https://github.com/a/interp\", from: \"\\(version)\"),\n.package(url: \"https://github.com/a/variable\", from: Version(1, 0, 0))",
        );
        assert_eq!(
            requirement(find(&declared, "interp")),
            (Some(Pin::Range), None)
        );
        assert_eq!(
            requirement(find(&declared, "variable")),
            (Some(Pin::Range), None)
        );
    }

    #[test]
    fn req_13_a_package_without_requirement_has_no_pin() {
        let declared = package(".package(url: \"https://github.com/a/bare\")");
        assert_eq!(requirement(find(&declared, "bare")), (None, None));
    }

    #[test]
    fn req_13_the_same_package_is_reported_once() {
        let declared = package(
            ".package(url: \"https://github.com/a/dup\", from: \"1.0.0\"),\n.package(url: \"https://github.com/A/Dup.git\", from: \"2.0.0\")",
        );
        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].requirement.as_deref(), Some("from:1.0.0"));
    }

    #[test]
    fn req_13_a_package_manifest_has_no_package_name_and_no_catalog() {
        let parsed = parse_package(MANIFEST);
        assert_eq!(parsed.package, None);
        assert!(parsed.catalog.is_empty() && parsed.workspace.is_empty());
        assert!(package("").is_empty());
    }

    #[test]
    fn req_13_broken_package_swift_text_is_skipped_without_failing() {
        for text in [
            ".package(",
            ".package(url: \"",
            ".package(url: \"https://github.com/a/b\", from: ",
            ".package(.package(",
            ".package(url: \"https://github.com/a/b\", \"1.0.0\"...",
            ".package(url: \"https://github.com/a/b\", ..<\"2.0.0\")",
            "\"\"\"",
            "/*",
            ".package(é: \"é\", ...",
        ] {
            let _ = package(text);
        }
        let declared = package(".package(url: \"https://github.com/a/b\", \"1.0.0\"...)");
        assert_eq!(
            requirement(find(&declared, "b")),
            (Some(Pin::Range), Some("1.0.0..."))
        );
        let declared = package(".package(url: \"https://github.com/a/b\", ..<\"2.0.0\")");
        assert_eq!(
            requirement(find(&declared, "b")),
            (Some(Pin::Range), Some("..<2.0.0"))
        );
        // Una llamada sin cerrar no impide leer la siguiente.
        let declared = package(
            ".package(url: \"https://github.com/a/open\", from: \"1.0.0\"\n.package(url: \"https://github.com/a/next\", from: \"1.0.0\")",
        );
        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].name, "next");
    }

    fn resolved(text: &str) -> ParsedLock {
        parse_resolved(text).unwrap_or_else(|e| panic!("{e:?}"))
    }

    const RESOLVED_V1: &str = r#"{
  "object": {
    "pins": [
      {
        "package": "Alamofire",
        "repositoryURL": "https://user:SENTINELTOKEN123@github.com/Alamofire/Alamofire.git",
        "state": { "branch": null, "revision": "abc", "version": "5.8.0" }
      },
      {
        "package": "Vapor",
        "repositoryURL": "https://github.com/vapor/vapor.git",
        "state": { "branch": "main", "revision": "def", "version": null }
      },
      {
        "package": "SwiftLog",
        "repositoryURL": "https://github.com/apple/swift-log.git",
        "state": { "branch": null, "revision": "ghi", "version": "1.5.3" }
      }
    ]
  },
  "version": 1
}"#;

    const RESOLVED_V2: &str = r#"{
  "originHash": "x",
  "pins": [
    {
      "identity": "Alamofire",
      "kind": "remoteSourceControl",
      "location": "https://user:SENTINELTOKEN123@github.com/Alamofire/Alamofire.git",
      "state": { "revision": "abc", "version": "5.8.0" }
    },
    {
      "identity": "vapor",
      "kind": "remoteSourceControl",
      "location": "https://github.com/vapor/vapor.git",
      "state": { "branch": "main", "revision": "def" }
    },
    {
      "identity": "swift-log",
      "kind": "remoteSourceControl",
      "location": "https://github.com/apple/swift-log.git",
      "state": { "revision": "ghi", "version": "1.5.3" }
    },
    {
      "identity": "odd",
      "location": "https://github.com/a/odd.git",
      "state": { "revision": "x", "version": "git+https://user:SENTINELTOKEN123@host/x" }
    }
  ],
  "version": 3
}"#;

    fn names_and_versions(lock: &ParsedLock) -> Vec<(&str, &str)> {
        lock.packages
            .iter()
            .map(|p| (p.name.as_str(), p.version.as_str()))
            .collect()
    }

    #[test]
    fn req_13_package_resolved_formats_1_2_and_3_give_versions_by_identity() {
        for (text, format) in [(RESOLVED_V1, 1), (RESOLVED_V2, 3)] {
            let lock = resolved(text);
            assert_eq!(
                names_and_versions(&lock),
                [("alamofire", "5.8.0"), ("swift-log", "1.5.3")],
                "formato {format}"
            );
            assert_eq!(lock.projects.len(), 1);
            assert_eq!(lock.projects[0].key, "");
            assert_eq!(
                lock.projects[0]
                    .resolved
                    .get("alamofire")
                    .map(String::as_str),
                Some("5.8.0")
            );
            // Un paquete fijado a una rama o a una revisión no tiene versión.
            assert_eq!(lock.projects[0].resolved.get("vapor"), None);
            let shown = format!("{lock:?}");
            assert!(!shown.contains("SENTINELTOKEN123"), "{shown}");
            assert!(!shown.contains("github.com"), "{shown}");
        }
        let v2 = RESOLVED_V2.replace("\"version\": 3", "\"version\": 2");
        assert_eq!(resolved(&v2).packages.len(), 2);
    }

    #[test]
    fn req_13_a_resolved_version_that_is_a_url_is_not_a_package_version() {
        let lock = resolved(RESOLVED_V2);
        assert!(lock.packages.iter().all(|p| p.name != "odd"));
    }

    #[test]
    fn req_13_an_unknown_resolved_format_is_an_unsupported_version() {
        for version in ["0", "4", "99", "-1"] {
            let error =
                parse_resolved(&format!("{{\"pins\": [], \"version\": {version}}}")).unwrap_err();
            assert_eq!(
                error.reason,
                DepErrorReason::UnsupportedVersion,
                "{version}"
            );
        }
    }

    #[test]
    fn req_13_a_resolved_file_with_the_wrong_shape_is_malformed() {
        for text in [
            "[]",
            "3",
            "{}",
            "{\"version\": \"2\", \"pins\": []}",
            "{\"version\": 2}",
            "{\"version\": 2, \"pins\": {}}",
            "{\"version\": 2, \"pins\": [5]}",
            "{\"version\": 1}",
            "{\"version\": 1, \"object\": []}",
            "{\"version\": 1, \"object\": {\"pins\": 3}}",
        ] {
            let error = parse_resolved(text).unwrap_err();
            assert_eq!(error.reason, DepErrorReason::Malformed, "{text}");
        }
    }

    #[test]
    fn req_13_a_resolved_file_that_is_not_json_is_malformed_with_position_and_no_text() {
        let secret = "ZXCVBNMASDFGHJKL";
        let error = parse_resolved(&format!("{{\"pins\": [\n \"{secret}\" oops")).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert!(error.line.is_some() && error.column.is_some());
        assert!(!format!("{error:?}").contains(secret));
        assert_eq!(
            parse_resolved("").unwrap_err().reason,
            DepErrorReason::Malformed
        );
    }

    #[test]
    fn req_13_pins_that_cannot_be_identified_or_have_odd_states_are_skipped() {
        let lock = resolved(
            "{\"version\": 2, \"pins\": [{}, {\"identity\": \"a\"}, {\"identity\": \"b\", \"state\": 3}, {\"identity\": \"c\", \"state\": {\"version\": 5}}, {\"state\": {\"version\": \"1.0.0\"}}, {\"identity\": \"d\", \"state\": {\"version\": \"1.0.0\"}}, {\"identity\": \"d\", \"state\": {\"version\": \"1.0.0\"}}]}",
        );
        assert_eq!(names_and_versions(&lock), [("d", "1.0.0")]);
        assert!(
            resolved("{\"version\": 3, \"pins\": []}")
                .packages
                .is_empty()
        );
    }

    proptest::proptest! {
        #[test]
        fn req_13_the_swift_readers_never_panic_on_arbitrary_text(text in "\\PC{0,300}") {
            let _ = parse_package(&text);
            let _ = parse_resolved(&text);
        }

        #[test]
        fn req_13_the_swift_readers_never_panic_on_text_that_looks_like_swift_or_json(
            text in "(\\.package\\(|url:|from:|exact:|branch:|\\.\\.\\.|\\.\\.<|https://|\"pins\"|\"version\"|[a-zA-Z0-9.:/@(){}\\[\\]\",\\\\ \\n-]){0,200}",
        ) {
            let _ = parse_package(&text);
            let _ = parse_resolved(&text);
        }
    }

    #[test]
    fn req_13_calls_that_open_a_comment_without_closing_are_read_in_linear_time() {
        let text = format!(".package(//{}", "x".repeat(MAX_CALL)).repeat(4_000);
        let started = std::time::Instant::now();
        assert!(parse_package(&text).declared.is_empty());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }

    fn names(text: &str) -> Vec<(String, Option<String>)> {
        package(text)
            .into_iter()
            .map(|d| (d.name, d.requirement))
            .collect()
    }

    fn pkg(name: &str, argument: &str) -> String {
        format!(".package(url: \"https://github.com/o/{name}\", {argument})")
    }

    #[test]
    fn req_13_comments_and_strings_between_packages_hide_what_they_mention() {
        let real = pkg("real", "from: \"1.0.0\"");
        let commented = pkg("commented", "from: \"9.0.0\"");
        for text in [
            format!("// {commented}\n{real}"),
            format!("/* {commented} */{real}"),
            format!("/*\n{commented}\n*/\n{real}"),
            format!(
                "let s = \"{} \\\" {}\"\n{real}",
                "x",
                commented.replace('"', "\\\"")
            ),
            format!("let a = 4 / 2 // {commented}\n{real}"),
        ] {
            let found = names(&text);
            assert_eq!(found.len(), 1, "{text}: {found:?}");
            assert_eq!(
                found[0],
                ("real".to_string(), Some("from:1.0.0".to_string()))
            );
        }
        assert!(names(&format!("// {commented}")).is_empty());
        assert!(names(&format!("/* {commented}")).is_empty());
    }

    #[test]
    fn req_13_comments_inside_a_call_do_not_change_what_it_declares() {
        for argument in [
            "// exact: \"9.9.9\"\n from: \"1.0.0\"",
            "/* exact: \"9.9.9\" */ from: \"1.0.0\"",
            "from: \"1.0.0\" // exact: \"9.9.9\"\n",
            "from: /* ) */ \"1.0.0\"",
            "from: \"1.0.0\" /* trailing",
        ] {
            let found = names(&pkg("inside", argument));
            let expected = if argument.ends_with("trailing") {
                vec![]
            } else {
                vec![("inside".to_string(), Some("from:1.0.0".to_string()))]
            };
            assert_eq!(found, expected, "{argument}");
        }
        assert!(names(&pkg("open", "/* never closed from: \"1.0.0\"")).is_empty());
        assert!(names(&pkg("open", "// no newline from: \"1.0.0\")")).is_empty());
    }

    #[test]
    fn req_13_the_first_requirement_of_a_call_wins() {
        assert_eq!(
            names(&pkg("a", "from: \"1.0.0\", exact: \"2.0.0\"")),
            [("a".to_string(), Some("from:1.0.0".to_string()))]
        );
        assert_eq!(
            names(&pkg("a", "exact: \"2.0.0\", from: \"1.0.0\"")),
            [("a".to_string(), Some("exact:2.0.0".to_string()))]
        );
        assert_eq!(
            names(&pkg("a", ".exact(\"2.0.0\"), from: \"1.0.0\"")),
            [("a".to_string(), Some("exact:2.0.0".to_string()))]
        );
        assert_eq!(
            names(&pkg("a", "\"1.0.0\"..<\"2.0.0\", from: \"5.0.0\"")),
            [("a".to_string(), Some("1.0.0..<2.0.0".to_string()))]
        );
        assert_eq!(
            names(&pkg("a", "from: \"5.0.0\", \"1.0.0\"..<\"2.0.0\"")),
            [("a".to_string(), Some("from:5.0.0".to_string()))]
        );
    }

    #[test]
    fn req_13_an_open_ended_range_keeps_its_one_bound() {
        assert_eq!(
            names(&pkg("lo", "\"1.0.0\"...")),
            [("lo".to_string(), Some("1.0.0...".to_string()))]
        );
        assert_eq!(
            names(&pkg("hi", "...\"2.0.0\"")),
            [("hi".to_string(), Some("...2.0.0".to_string()))]
        );
    }

    #[test]
    fn req_13_a_requirement_form_after_other_arguments_still_finds_the_url_that_follows() {
        let url = "url: \"https://github.com/o/after\"";
        for form in [
            ".exact(\"1.0.0\")",
            ".branch(\"main\")",
            ".upToNextMinor(from: \"1.0.0\")",
            "\"1.0.0\"..<\"2.0.0\"",
            "\"1.0.0\"...\"2.0.0\"",
            "\"1.0.0\"...",
            "...\"2.0.0\"",
            "..<\"2.0.0\"",
            "exact: \"1.0.0\"",
            "from: \"1.0.0\"",
        ] {
            let found = names(&format!(".package(name: \"n\", {form}, {url})"));
            assert_eq!(found.len(), 1, "{form}: {found:?}");
            assert_eq!(found[0].0, "after", "{form}");
            assert!(found[0].1.is_some(), "{form}");
        }
    }

    #[test]
    fn req_13_a_shown_requirement_has_no_colon_backslash_whitespace_or_control_character() {
        for value in ["1:0", "1\\0", "1 0", "1\t0", "1\u{7}0", ""] {
            let found = package(&pkg("odd", &format!("from: \"{value}\"")));
            assert_eq!(found[0].requirement, None, "{value:?}");
            assert_eq!(found[0].pin, Some(Pin::Range), "{value:?}");
        }
        let long = "1".repeat(201);
        assert_eq!(
            package(&pkg("long", &format!("from: \"{long}\"")))[0].requirement,
            None
        );
        let fits = "1".repeat(200 - "from:".len());
        assert!(
            package(&pkg("fits", &format!("from: \"{fits}\"")))[0]
                .requirement
                .is_some()
        );
    }

    #[test]
    fn req_13_a_local_package_needs_a_usable_folder_name() {
        for path in ["../..", ".", "/", "a\u{7}b", &"x".repeat(201)] {
            assert!(
                names(&format!(".package(path: \"{path}\")")).is_empty(),
                "{path:?}"
            );
        }
        assert_eq!(
            names(".package(path: \"../Lib/\")"),
            [("lib".to_string(), None)]
        );
        assert_eq!(
            names(&format!(".package(path: \"{}\")", "x".repeat(200))).len(),
            1
        );
    }
}
