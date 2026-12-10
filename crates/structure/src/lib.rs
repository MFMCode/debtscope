//! Complejidad cognitiva por función, calculada sobre el árbol sintáctico de
//! `tree-sitter`.

use tree_sitter::Language;

/// Gramáticas que reconoce el motor. El tipo existe siempre; solo
/// [`Grammar::language`] depende de que su *feature* esté activa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grammar {
    Rust,
    Python,
    TypeScript,
    Tsx,
    JavaScript,
    Java,
    Kotlin,
    Swift,
}

impl Grammar {
    pub const ALL: [Grammar; 8] = [
        Grammar::Rust,
        Grammar::Python,
        Grammar::TypeScript,
        Grammar::Tsx,
        Grammar::JavaScript,
        Grammar::Java,
        Grammar::Kotlin,
        Grammar::Swift,
    ];

    /// La gramática de `tree-sitter`, o `None` si no se compiló.
    pub fn language(self) -> Option<Language> {
        match self {
            #[cfg(feature = "rust")]
            Grammar::Rust => Some(tree_sitter_rust::LANGUAGE.into()),
            #[cfg(feature = "python")]
            Grammar::Python => Some(tree_sitter_python::LANGUAGE.into()),
            #[cfg(feature = "typescript")]
            Grammar::TypeScript => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
            #[cfg(feature = "typescript")]
            Grammar::Tsx => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
            #[cfg(feature = "javascript")]
            Grammar::JavaScript => Some(tree_sitter_javascript::LANGUAGE.into()),
            #[cfg(feature = "java")]
            Grammar::Java => Some(tree_sitter_java::LANGUAGE.into()),
            #[cfg(feature = "kotlin")]
            Grammar::Kotlin => Some(tree_sitter_kotlin_ng::LANGUAGE.into()),
            #[cfg(feature = "swift")]
            Grammar::Swift => Some(tree_sitter_swift::LANGUAGE.into()),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;

    fn sample(grammar: Grammar) -> &'static str {
        match grammar {
            Grammar::Rust => "fn f(x: i32) -> i32 {\n    if x > 0 { x } else { 0 }\n}\n",
            Grammar::Python => "def f(x):\n    if x > 0:\n        return x\n    return 0\n",
            Grammar::TypeScript => "function f(x: number): number {\n  return x > 0 ? x : 0;\n}\n",
            Grammar::Tsx => "function F(): JSX.Element {\n  return <div>{1}</div>;\n}\n",
            Grammar::JavaScript => "function f(x) {\n  return x > 0 ? x : 0;\n}\n",
            Grammar::Java => "class A {\n  int f(int x) {\n    return x > 0 ? x : 0;\n  }\n}\n",
            Grammar::Kotlin => "fun f(x: Int): Int {\n    return if (x > 0) x else 0\n}\n",
            Grammar::Swift => "func f(_ x: Int) -> Int {\n    return x > 0 ? x : 0\n}\n",
        }
    }

    #[test]
    fn req_10_every_enabled_grammar_parses_a_valid_sample_without_errors() {
        for grammar in Grammar::ALL {
            let Some(language) = grammar.language() else {
                continue;
            };
            let mut parser = Parser::new();
            parser
                .set_language(&language)
                .unwrap_or_else(|e| panic!("{grammar:?}: {e}"));
            let tree = parser.parse(sample(grammar), None).unwrap();
            assert!(
                !tree.root_node().has_error(),
                "{grammar:?}: {}",
                tree.root_node().to_sexp()
            );
        }
    }

    #[test]
    fn req_10_a_grammar_is_available_exactly_when_its_feature_is_enabled() {
        let expected = [
            (Grammar::Rust, cfg!(feature = "rust")),
            (Grammar::Python, cfg!(feature = "python")),
            (Grammar::TypeScript, cfg!(feature = "typescript")),
            (Grammar::Tsx, cfg!(feature = "typescript")),
            (Grammar::JavaScript, cfg!(feature = "javascript")),
            (Grammar::Java, cfg!(feature = "java")),
            (Grammar::Kotlin, cfg!(feature = "kotlin")),
            (Grammar::Swift, cfg!(feature = "swift")),
        ];
        assert_eq!(expected.len(), Grammar::ALL.len());
        for (grammar, enabled) in expected {
            assert_eq!(grammar.language().is_some(), enabled, "{grammar:?}");
        }
    }

    #[test]
    fn req_10_the_all_list_has_no_repeated_grammar() {
        for (i, a) in Grammar::ALL.iter().enumerate() {
            assert!(!Grammar::ALL[i + 1..].contains(a), "{a:?}");
        }
    }
}
