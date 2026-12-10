//! Cobertura de extensiones (diseño, sección 5): todo lenguaje de código de
//! `core` tiene gramática o figura aquí, de forma explícita, como sin gramática.
//! Añadir un lenguaje a `core` sin decidirlo hace fallar esta prueba.

use std::collections::BTreeSet;

use debtscope_core::{LANGUAGES, LanguageKind};
use debtscope_structure::Grammar;

/// Lenguajes de código de `core` a los que no se les calcula complejidad.
const WITHOUT_GRAMMAR: &[&str] = &["Shell", "Dockerfile", "Makefile", "HTML", "CSS"];

/// Extensiones con gramática que `core` aún no reconoce como lenguaje. Se
/// retiran de la lista al darlas de alta (hitos 3.2: Kotlin y Swift).
const PENDING_IN_CORE: &[&str] = &[];

/// Todas las extensiones con gramática.
const GRAMMAR_EXTENSIONS: &[&str] = &[
    "rs", "py", "pyi", "ts", "mts", "cts", "tsx", "js", "mjs", "cjs", "jsx", "java", "kt", "kts",
    "swift",
];

#[test]
fn req_10_every_code_language_has_a_grammar_or_is_listed_as_without_one() {
    for spec in LANGUAGES.iter().filter(|s| s.kind == LanguageKind::Code) {
        if WITHOUT_GRAMMAR.contains(&spec.name) {
            for extension in spec.extensions {
                assert_eq!(
                    Grammar::for_path(&format!("f.{extension}")),
                    None,
                    "{} figura sin gramática pero .{extension} tiene una",
                    spec.name
                );
            }
        } else {
            assert!(!spec.extensions.is_empty(), "{}", spec.name);
            for extension in spec.extensions {
                assert!(
                    Grammar::for_path(&format!("f.{extension}")).is_some(),
                    "{}: .{extension} no tiene gramática; añádela o lista el lenguaje en WITHOUT_GRAMMAR",
                    spec.name
                );
            }
        }
    }
}

#[test]
fn req_10_the_list_of_languages_without_grammar_has_no_stale_entries() {
    for name in WITHOUT_GRAMMAR {
        let spec = LANGUAGES.iter().find(|s| s.name == *name);
        assert_eq!(spec.map(|s| s.kind), Some(LanguageKind::Code), "{name}");
    }
}

#[test]
fn req_10_every_extension_with_a_grammar_is_known_to_core_or_pending() {
    let known: BTreeSet<&str> = LANGUAGES
        .iter()
        .filter(|s| s.kind == LanguageKind::Code)
        .flat_map(|s| s.extensions.iter().copied())
        .collect();
    for extension in GRAMMAR_EXTENSIONS {
        assert!(
            Grammar::for_path(&format!("f.{extension}")).is_some(),
            ".{extension}"
        );
        let in_core = known.contains(extension);
        let pending = PENDING_IN_CORE.contains(extension);
        assert!(
            in_core != pending,
            ".{extension}: {}",
            if in_core {
                "ya está en core: retírala de PENDING_IN_CORE"
            } else {
                "core no la reconoce: dala de alta o ponla en PENDING_IN_CORE"
            }
        );
    }
}

/// Familia de gramática de cada lenguaje de `core` que tiene alguna: una extensión
/// mal asignada puntuaría un archivo con las reglas de otro lenguaje.
#[test]
fn req_10_each_code_language_maps_to_the_grammar_family_of_its_own_language() {
    let families: &[(&str, &[Grammar])] = &[
        ("Rust", &[Grammar::Rust]),
        ("Python", &[Grammar::Python]),
        ("TypeScript", &[Grammar::TypeScript, Grammar::Tsx]),
        ("JavaScript", &[Grammar::JavaScript]),
        ("Java", &[Grammar::Java]),
        ("Kotlin", &[Grammar::Kotlin]),
        ("Swift", &[Grammar::Swift]),
    ];
    for spec in LANGUAGES.iter().filter(|s| s.kind == LanguageKind::Code) {
        let Some((_, allowed)) = families.iter().find(|(name, _)| *name == spec.name) else {
            continue;
        };
        for extension in spec.extensions {
            let grammar = Grammar::for_path(&format!("f.{extension}")).unwrap();
            assert!(
                allowed.contains(&grammar),
                "{}: .{extension} usa {grammar:?}",
                spec.name
            );
        }
    }
    // Todo lenguaje de código con gramática está en la lista de familias.
    for spec in LANGUAGES.iter().filter(|s| s.kind == LanguageKind::Code) {
        let has_grammar = spec
            .extensions
            .iter()
            .any(|e| Grammar::for_path(&format!("f.{e}")).is_some());
        let listed = families.iter().any(|(name, _)| *name == spec.name);
        assert_eq!(has_grammar, listed, "{}", spec.name);
    }
}
