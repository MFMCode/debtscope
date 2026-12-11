//! Qué admite el requisito de una dependencia (`Pin`), ecosistema a ecosistema.
//!
//! Cada ecosistema tiene su gramática de requisitos: Cargo lee `1.2.3` como
//! `^1.2.3`, npm no, y PEP 440 tiene `~=`. Por eso no hay una sola función.

use debtscope_core::{DepSource, Pin};

/// Requisito de una dependencia de Cargo (`version = "…"`).
///
/// Solo es `Exact` un único comparador `=` con versión completa (`=1.2.3`); `*` y
/// el texto vacío son `Any`; todo lo demás (`1.2.3`, `^`, `~`, `>=`, `1.*`, listas
/// con comas) admite varias versiones.
pub fn cargo_requirement(requirement: &str) -> Pin {
    let requirement = requirement.trim();
    if requirement.is_empty() || requirement == "*" {
        return Pin::Any;
    }
    match requirement.strip_prefix('=') {
        Some(version) if !version.contains(',') && is_full_version(version.trim()) => Pin::Exact,
        _ => Pin::Range,
    }
}

/// `x.y.z` con números, y opcionalmente `-pre` y `+build`.
fn is_full_version(version: &str) -> bool {
    let core = version.split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.');
    let numeric = |part: Option<&str>| {
        part.is_some_and(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
    };
    numeric(parts.next())
        && numeric(parts.next())
        && numeric(parts.next())
        && parts.next().is_none()
}

/// Clasificación de un requisito de npm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeSpec {
    pub source: DepSource,
    /// El texto que se muestra: nunca una URL, que puede llevar credenciales.
    pub requirement: Option<String>,
    pub pin: Option<Pin>,
}

/// Qué es el requisito `spec` de una dependencia de `package.json`: una versión del
/// registro, una ruta local, un repositorio de Git o una URL.
pub fn node_spec(spec: &str) -> NodeSpec {
    let spec = spec.trim();
    let local_prefixes = [
        "file:",
        "link:",
        "workspace:",
        "portal:",
        "./",
        "../",
        "/",
        "~/",
    ];
    if local_prefixes.iter().any(|prefix| spec.starts_with(prefix)) {
        return NodeSpec {
            source: DepSource::Path,
            requirement: None,
            pin: None,
        };
    }
    if let Some(alias) = spec.strip_prefix("npm:") {
        // `npm:paquete@requisito`: manda el requisito; sin él, la última versión.
        let pin = match alias.rfind('@').filter(|at| *at > 0) {
            Some(at) => node_registry(&alias[at + 1..]),
            None => Pin::Any,
        };
        return NodeSpec {
            source: DepSource::Registry,
            requirement: Some(spec.to_string()),
            pin: Some(pin),
        };
    }
    if is_git(spec) {
        // Solo se conserva a qué punto apunta, no la URL.
        let committish = spec.split_once('#').map(|(_, committish)| committish);
        let pin = match committish {
            Some(c) if c.starts_with("semver:") => Pin::Range,
            Some(c) if c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit()) => Pin::Exact,
            _ => Pin::Any,
        };
        return NodeSpec {
            source: DepSource::Git,
            requirement: committish.map(|c| format!("ref:{c}")),
            pin: Some(pin),
        };
    }
    // Cualquier otra URL (`https://`, `ftp://`, `ssh://`...) puede llevar credenciales.
    if spec.contains("://") {
        return NodeSpec {
            source: DepSource::Registry,
            requirement: None,
            pin: Some(Pin::Exact),
        };
    }
    NodeSpec {
        source: DepSource::Registry,
        requirement: (!spec.is_empty()).then(|| spec.to_string()),
        pin: Some(node_registry(spec)),
    }
}

fn is_git(spec: &str) -> bool {
    let prefixes = [
        "git+",
        "git://",
        "git@",
        "github:",
        "gitlab:",
        "bitbucket:",
        "gist:",
    ];
    if prefixes.iter().any(|prefix| spec.starts_with(prefix)) {
        return true;
    }
    // Abreviatura `usuario/repositorio`, con una referencia opcional tras `#`.
    let name = spec.split('#').next().unwrap_or("");
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
    };
    matches!(name.split_once('/'), Some((user, repo)) if valid(user) && valid(repo))
}

/// Requisito de una versión del registro de npm.
///
/// Es `Exact` una versión completa (`1.2.3`, `=1.2.3`, `v1.2.3`, con `-pre` y
/// `+build`); `*`, `x`, `latest` y el texto vacío son `Any`; lo demás, incluidas las
/// etiquetas como `next`, admite varias versiones.
pub fn node_registry(spec: &str) -> Pin {
    let spec = spec.trim();
    if spec.is_empty()
        || spec == "*"
        || spec.eq_ignore_ascii_case("x")
        || spec.eq_ignore_ascii_case("latest")
    {
        return Pin::Any;
    }
    let version = spec.strip_prefix('=').unwrap_or(spec);
    let version = version.strip_prefix('v').unwrap_or(version);
    if is_semver(version) {
        Pin::Exact
    } else {
        Pin::Range
    }
}

/// `x.y.z` con `-prerelease` y `+build` opcionales, ambos no vacíos.
fn is_semver(version: &str) -> bool {
    let (rest, build) = match version.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (version, None),
    };
    let (core, pre) = match rest.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (rest, None),
    };
    let identifiers = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    };
    is_full_version(core) && pre.is_none_or(identifiers) && build.is_none_or(identifiers)
}

/// Versión de una dependencia de Gradle (`1.2.3`, `1.+`, `[1.0,2.0)`, `latest.release`).
///
/// Es `Exact` una versión sin comodines ni intervalos (también `[1.0]` y `1.0!!`,
/// que Gradle lee como una sola versión); `+`, los intervalos y los prefijos con `+`
/// admiten varias; el texto vacío y `latest.*` son `Any`.
pub fn gradle_version(version: &str) -> Pin {
    let version = version.trim();
    if version.is_empty() || version.starts_with("latest.") {
        return Pin::Any;
    }
    let version = version.strip_suffix("!!").unwrap_or(version);
    if let Some(inner) = version
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return if inner.contains(',') {
            Pin::Range
        } else {
            Pin::Exact
        };
    }
    if version.starts_with(['[', '(', ']']) || version.ends_with('+') || version.contains(',') {
        Pin::Range
    } else {
        Pin::Exact
    }
}

/// Clasificación de un requisito de Python.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PythonSpec {
    pub pin: Pin,
    /// La versión fijada, si es `Exact`.
    pub exact: Option<String>,
}

fn exact(version: &str) -> PythonSpec {
    PythonSpec {
        pin: Pin::Exact,
        exact: Some(version.to_string()),
    }
}

fn spec(pin: Pin) -> PythonSpec {
    PythonSpec { pin, exact: None }
}

/// Un conjunto de especificadores PEP 440 (`==1.2.3`, `>=1,<2`, `~=1.2`).
///
/// Es `Exact` si alguno es `==` o `===` con una versión sin comodín ni texto extraño; sin
/// especificadores es `Any`; todo lo demás es `Range`.
pub fn python_specifier(specifier: &str) -> PythonSpec {
    let specifier = specifier.trim();
    let specifier = specifier
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(specifier)
        .trim();
    if specifier.is_empty() {
        return spec(Pin::Any);
    }
    for clause in specifier.split(',') {
        let clause = clause.trim();
        let version = clause
            .strip_prefix("===")
            .or_else(|| clause.strip_prefix("=="))
            .map(str::trim);
        if let Some(version) = version
            && is_plain_version(version)
        {
            return exact(version);
        }
    }
    spec(Pin::Range)
}

/// Una restricción de versión de Poetry. A diferencia de PEP 440 y de Cargo, una
/// versión sin operador (`1.2.3`) es exacta.
pub fn poetry_constraint(constraint: &str) -> PythonSpec {
    let constraint = constraint.trim();
    if constraint.is_empty() || constraint == "*" {
        return spec(Pin::Any);
    }
    let version = constraint.strip_prefix("==").map_or(constraint, str::trim);
    // `1.2.x` y `1.x` son comodines para Poetry, como `1.2.*`.
    let wildcard = version
        .split('.')
        .any(|part| part.eq_ignore_ascii_case("x"));
    if is_plain_version(version) && !wildcard {
        exact(version)
    } else {
        spec(Pin::Range)
    }
}

/// Empieza por un dígito y no lleva operadores ni comodines.
fn is_plain_version(version: &str) -> bool {
    version.starts_with(|c: char| c.is_ascii_digit())
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-' | b'_' | b'!'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_13_node_aliases_and_git_references_are_classified_by_what_they_point_to() {
        let pin = |spec: &str| node_spec(spec).pin;
        assert_eq!(pin("npm:other@1.0.0"), Some(Pin::Exact));
        assert_eq!(pin("npm:@scope/pkg@1.0.0"), Some(Pin::Exact));
        assert_eq!(pin("npm:other@^1.0.0"), Some(Pin::Range));
        assert_eq!(pin("npm:other"), Some(Pin::Any));
        // El arroba de un nombre con ámbito no separa un requisito.
        assert_eq!(pin("npm:@scope/pkg"), Some(Pin::Any));
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(pin(&format!("github:u/r#{sha}")), Some(Pin::Exact));
        // Ni una referencia corta ni una de 40 caracteres que no sea hexadecimal fijan nada.
        assert_eq!(pin("github:u/r#abc1234"), Some(Pin::Any));
        assert_eq!(
            pin(&format!("github:u/r#{}", "z".repeat(40))),
            Some(Pin::Any)
        );
        assert_eq!(
            pin(&format!("github:u/r#{}", "a".repeat(41))),
            Some(Pin::Any)
        );
        assert_eq!(pin("github:u/r"), Some(Pin::Any));
        assert_eq!(node_spec("  ").requirement, None);
        assert_eq!(node_spec("^1").requirement.as_deref(), Some("^1"));
    }

    #[test]
    fn req_13_python_specifiers_are_exact_only_with_a_plain_equals() {
        for exact in [
            "==1.2.3",
            "== 1.2.3",
            "===1.2.3",
            "==1.2.3,!=1.0",
            "!=1.0,==1.2.3",
            "==1.0+local",
            " ==1.2.3 ",
        ] {
            assert_eq!(python_specifier(exact).pin, Pin::Exact, "{exact}");
        }
        assert_eq!(python_specifier("==1.2.3").exact.as_deref(), Some("1.2.3"));
        assert_eq!(python_specifier("== 1.2.3").exact.as_deref(), Some("1.2.3"));
        assert_eq!(python_specifier("===1.2.3").exact.as_deref(), Some("1.2.3"));
        assert_eq!(
            python_specifier("!=1.0,==1.2.3").exact.as_deref(),
            Some("1.2.3")
        );
    }

    #[test]
    fn req_13_python_specifiers_that_admit_several_versions_are_a_range() {
        for range in [
            "==1.*", "==1.2.*", "~=1.2", ">=1", ">=1,<2", "<3", ">1", "<=2", "!=1", "(>=1)", "==",
            "==",
        ] {
            let spec = python_specifier(range);
            assert_eq!(spec.pin, Pin::Range, "{range}");
            assert_eq!(spec.exact, None, "{range}");
        }
    }

    #[test]
    fn req_13_a_python_requirement_without_specifier_is_any() {
        for any in ["", "  ", "()"] {
            assert_eq!(python_specifier(any).pin, Pin::Any, "{any:?}");
        }
    }

    #[test]
    fn req_13_poetry_constraints_are_classified() {
        for exact in ["1.2.3", "==1.2.3", "1.2", "2", "1.2.3-beta.1", " 1.2.3 "] {
            assert_eq!(poetry_constraint(exact).pin, Pin::Exact, "{exact}");
        }
        assert_eq!(poetry_constraint("1.2.3").exact.as_deref(), Some("1.2.3"));
        assert_eq!(poetry_constraint("==1.2.3").exact.as_deref(), Some("1.2.3"));
        for range in [
            "^1.2", "~1.2", ">=1,<2", "1.*", "1.2.*", ">1", "<2", "!=1", "^1 || ^2", "==1.*",
        ] {
            assert_eq!(poetry_constraint(range).pin, Pin::Range, "{range}");
        }
        for any in ["*", "", "  "] {
            assert_eq!(poetry_constraint(any).pin, Pin::Any, "{any:?}");
        }
    }

    #[test]
    fn req_13_node_registry_requirements_are_classified() {
        for exact in [
            "1.2.3",
            "=1.2.3",
            "v1.2.3",
            "1.2.3-beta.1",
            "1.2.3+build.5",
            "10.20.30",
            " 1.2.3 ",
        ] {
            assert_eq!(node_registry(exact), Pin::Exact, "{exact}");
        }
        for range in [
            "^1.2.3",
            "~1.2",
            ">=1 <2",
            "1.x",
            "1.2.x",
            "1",
            "1.2",
            "1.2.3 - 2.0.0",
            "1 || 2",
            "next",
            "beta",
            ">1.0.0",
            "<=2",
            "1.2.3.4",
            "^1.2.3-beta",
            "1.2.3-",
            "v1.2",
        ] {
            assert_eq!(node_registry(range), Pin::Range, "{range}");
        }
        for any in ["*", "x", "X", "latest", "", "  ", "LATEST"] {
            assert_eq!(node_registry(any), Pin::Any, "{any:?}");
        }
    }

    #[test]
    fn req_13_cargo_requirements_are_exact_only_with_a_single_full_equals() {
        for exact in [
            "=1.2.3",
            "= 1.2.3",
            "=0.8.5",
            "=1.0.0-beta.1",
            "=1.2.3+build.5",
            " =1.2.3 ",
        ] {
            assert_eq!(cargo_requirement(exact), Pin::Exact, "{exact}");
        }
    }

    #[test]
    fn req_13_cargo_requirements_that_admit_several_versions_are_a_range() {
        // `1.2.3` sin operador es `^1.2.3` para Cargo.
        for range in [
            "1.2.3",
            "1",
            "1.2",
            "^1.2.3",
            "~1.2",
            ">=1.0",
            ">1, <2",
            "1.*",
            "1.2.*",
            "<=2",
            "=1",
            "=1.2",
            "=1.2.3, <2",
            "=1.2.3.4",
            "=a.b.c",
        ] {
            assert_eq!(cargo_requirement(range), Pin::Range, "{range}");
        }
    }

    #[test]
    fn req_13_a_wildcard_or_an_empty_cargo_requirement_is_any() {
        for any in ["*", " * ", "", "   "] {
            assert_eq!(cargo_requirement(any), Pin::Any, "{any:?}");
        }
    }

    #[test]
    fn req_13_gradle_plain_versions_are_exact() {
        for exact in [
            "1.2.3",
            " 1.2.3 ",
            "1.0-SNAPSHOT",
            "2.0.0-rc.1",
            "1.0.0+build",
            "[1.0]",
            "1.0!!",
            "33.0.0-jre",
        ] {
            assert_eq!(gradle_version(exact), Pin::Exact, "{exact}");
        }
    }

    #[test]
    fn req_13_gradle_wildcards_and_intervals_are_a_range() {
        for range in [
            "1.+",
            "1.2.+",
            "+",
            "[1.0,2.0)",
            "(1.0,2.0]",
            "]1.0,2.0[",
            "[1.0,)",
            "(,2.0]",
            "1.0,2.0",
        ] {
            assert_eq!(gradle_version(range), Pin::Range, "{range}");
        }
    }

    #[test]
    fn req_13_gradle_dynamic_labels_and_empty_versions_are_any() {
        for any in [
            "",
            "  ",
            "latest.release",
            "latest.integration",
            "latest.milestone",
        ] {
            assert_eq!(gradle_version(any), Pin::Any, "{any:?}");
        }
    }

    #[test]
    fn req_13_a_url_of_any_scheme_never_reaches_a_node_requirement() {
        for url in [
            "ftp://user:secret@host/x.tgz",
            "ssh://user:secret@host/x",
            "HTTPS://user:secret@host/x.tgz",
            "https://user:secret@host/x.tgz",
        ] {
            let parsed = node_spec(url);
            assert_eq!(parsed.requirement, None, "{url}");
            assert_eq!(parsed.pin, Some(Pin::Exact), "{url}");
        }
    }

    #[test]
    fn req_13_a_python_pin_with_text_after_the_version_is_not_exact_and_keeps_no_text() {
        for odd in [
            "==1.0 https://u:p@h/x",
            "==1.0 --hash=sha256:aa",
            "===not a version",
        ] {
            let parsed = python_specifier(odd);
            assert_eq!((parsed.pin, parsed.exact), (Pin::Range, None), "{odd}");
        }
        assert_eq!(
            python_specifier("==1.0.post1").exact.as_deref(),
            Some("1.0.post1")
        );
    }

    #[test]
    fn req_13_a_poetry_x_segment_is_a_wildcard() {
        for range in ["1.2.x", "1.x", "1.X.0"] {
            assert_eq!(poetry_constraint(range).pin, Pin::Range, "{range}");
        }
        assert_eq!(poetry_constraint("1.2.0-x86").pin, Pin::Exact);
    }
}
