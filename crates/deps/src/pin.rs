//! Qué admite el requisito de una dependencia (`Pin`), ecosistema a ecosistema.
//!
//! Cada ecosistema tiene su gramática de requisitos: Cargo lee `1.2.3` como
//! `^1.2.3`, npm no, y PEP 440 tiene `~=`. Por eso no hay una sola función.

use debtscope_core::Pin;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
