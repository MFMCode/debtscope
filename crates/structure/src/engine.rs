//! Cálculo de la complejidad cognitiva de un archivo.
//!
//! El recorrido es iterativo, con una pila explícita: el código hostil con
//! miles de niveles de anidamiento no puede desbordar la pila del hilo. Qué es
//! una función o una estructura lo dice la tabla compilada del lenguaje.

use std::sync::OnceLock;

use debtscope_core::{
    ApproxReason, FileStructure, FunctionComplexity, MODULE_NAME, Structure, Unit, UnitKind,
};
use tree_sitter::{Language, Node, Parser};

use crate::Grammar;
use crate::compile::{Compiled, NameFrom, compile};
use crate::tables::table_for;

/// Longitud máxima, en caracteres, del nombre de una función en el informe.
pub const MAX_NAME_CHARS: usize = 100;

const ANONYMOUS: &str = "<anonymous>";

/// Índice de la unidad que agrupa el código fuera de las funciones.
const MODULE: usize = 0;

/// Tabla compilada de cada gramática, calculada la primera vez que se pide.
fn compiled(grammar: Grammar) -> Option<&'static Compiled> {
    static CACHE: [OnceLock<Option<Compiled>>; Grammar::ALL.len()] =
        [const { OnceLock::new() }; Grammar::ALL.len()];
    CACHE[grammar.slot()]
        .get_or_init(|| {
            let language = grammar.language()?;
            // Un fallo aquí es un error de la tabla: la prueba que compila
            // todas las tablas lo detecta antes de publicar.
            compile(&language, table_for(grammar)?).ok()
        })
        .as_ref()
}

/// Complejidad cognitiva de `source` según `grammar`.
pub fn analyze_grammar(grammar: Grammar, source: &str) -> Structure {
    let Some(language) = grammar.language() else {
        return Structure::Unavailable(ApproxReason::FeatureDisabled);
    };
    let Some(compiled) = compiled(grammar) else {
        return Structure::Unavailable(ApproxReason::NoGrammar);
    };
    analyze_with(&language, compiled, source)
}

struct Frame<'t> {
    node: Node<'t>,
    level: u64,
    unit: usize,
}

struct Accumulator {
    kind: UnitKind,
    function: FunctionComplexity,
}

fn line_of(node: Node<'_>) -> u32 {
    u32::try_from(node.start_position().row.saturating_add(1)).unwrap_or(u32::MAX)
}

fn text_of(node: Option<Node<'_>>, source: &str) -> Option<String> {
    let text = node?.utf8_text(source.as_bytes()).ok()?;
    Some(text.chars().take(MAX_NAME_CHARS).collect())
}

fn name_of(node: Node<'_>, names: &[NameFrom], source: &str) -> String {
    for name in names {
        let found = match name {
            NameFrom::Field(field) => node.child_by_field_id(field.get()),
            NameFrom::ParentField { parent, field } => node
                .parent()
                .filter(|p| parent.contains(&p.kind_id()))
                .and_then(|p| p.child_by_field_id(field.get())),
        };
        if let Some(text) = text_of(found, source) {
            return text;
        }
    }
    ANONYMOUS.to_string()
}

fn analyze_with(language: &Language, compiled: &Compiled, source: &str) -> Structure {
    let mut parser = Parser::new();
    if parser.set_language(language).is_err() {
        return Structure::Unavailable(ApproxReason::NoGrammar);
    }
    let Some(tree) = parser.parse(source, None) else {
        return Structure::Unavailable(ApproxReason::Timeout);
    };
    let root = tree.root_node();

    let mut units = vec![Accumulator {
        kind: UnitKind::Module,
        function: FunctionComplexity {
            name: MODULE_NAME.to_string(),
            line: 1,
            value: 0,
        },
    }];
    let mut stack = vec![Frame {
        node: root,
        level: 0,
        unit: MODULE,
    }];
    let mut cursor = root.walk();

    while let Some(Frame { node, level, unit }) = stack.pop() {
        let role = compiled.role(node.kind_id());
        if role.opaque {
            continue;
        }
        let mut child_level = level;
        let mut child_unit = unit;
        if let Some(function) = &role.function {
            if unit == MODULE {
                units.push(Accumulator {
                    kind: UnitKind::Function,
                    function: FunctionComplexity {
                        name: name_of(node, &function.names, source),
                        line: line_of(node),
                        value: 0,
                    },
                });
                child_unit = units.len() - 1;
                child_level = 0;
            } else {
                child_level = level.saturating_add(1);
            }
        } else if let Some(structural) = &role.structural {
            let applies = structural
                .requires_field
                .is_none_or(|field| node.child_by_field_id(field.get()).is_some());
            if applies {
                let value = &mut units[unit].function.value;
                *value = value.saturating_add(level.saturating_add(1));
                child_level = level.saturating_add(1);
            }
        }

        // Los hijos se apilan al revés para desapilarlos en orden de código.
        let first = stack.len();
        cursor.reset(node);
        if cursor.goto_first_child() {
            loop {
                stack.push(Frame {
                    node: cursor.node(),
                    level: child_level,
                    unit: child_unit,
                });
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }
        stack[first..].reverse();
    }

    Structure::Parsed(FileStructure::from_units(
        units.into_iter().map(|u| Unit {
            kind: u.kind,
            function: u.function,
        }),
        root.has_error(),
    ))
}

#[cfg(all(test, feature = "rust"))]
mod tests {
    use super::*;
    use crate::table::{FnRule, NameSource, StructRule, Table};
    use debtscope_core::{FileStructure, MODULE_NAME};

    fn parsed(structure: Structure) -> FileStructure {
        match structure {
            Structure::Parsed(s) => s,
            other => panic!("{other:?}"),
        }
    }

    fn rust(source: &str) -> FileStructure {
        parsed(analyze_grammar(Grammar::Rust, source))
    }

    /// Descripción de las unidades: (nombre, línea, valor).
    fn units(s: &FileStructure) -> Vec<(String, u32, u64)> {
        s.top
            .iter()
            .map(|f| (f.name.clone(), f.line, f.value))
            .collect()
    }

    #[test]
    fn req_10_units_report_their_name_and_first_line() {
        let s = rust("fn first() {}\n\nfn second(c: bool) {\n    if c { }\n}\n");
        assert_eq!(s.functions, 2);
        assert_eq!(units(&s), [("second".to_string(), 3, 1)]);
    }

    #[test]
    fn req_10_the_module_unit_starts_on_line_one() {
        let s = rust("\n\nconst _: () = if true { };\n");
        assert_eq!(s.functions, 0);
        assert_eq!(units(&s), [(MODULE_NAME.to_string(), 1, 1)]);
    }

    #[test]
    fn req_10_an_empty_file_is_parsed_with_no_units() {
        let s = rust("");
        assert_eq!((s.value, s.functions, s.partial), (0, 0, false));
        assert_eq!(s.worst, None);
    }

    #[test]
    fn req_18_function_names_are_cut_at_a_character_boundary() {
        let long = "ñ".repeat(MAX_NAME_CHARS * 3);
        let s = rust(&format!("fn {long}(c: bool) {{ if c {{ }} }}"));
        let name = &s.top[0].name;
        assert_eq!(name.chars().count(), MAX_NAME_CHARS);
        assert!(name.chars().all(|c| c == 'ñ'));
        let exact = "a".repeat(MAX_NAME_CHARS);
        let s = rust(&format!("fn {exact}(c: bool) {{ if c {{ }} }}"));
        assert_eq!(s.top[0].name, exact);
    }

    #[test]
    fn req_10_all_grammars_without_a_table_or_a_feature_are_reported_as_unavailable() {
        for grammar in Grammar::ALL {
            let result = analyze_grammar(grammar, "");
            let expected = if grammar.language().is_none() {
                Some(ApproxReason::FeatureDisabled)
            } else if crate::tables::table_for(grammar).is_none() {
                Some(ApproxReason::NoGrammar)
            } else {
                None
            };
            match expected {
                Some(reason) => assert_eq!(result, Structure::Unavailable(reason), "{grammar:?}"),
                None => assert!(matches!(result, Structure::Parsed(_)), "{grammar:?}"),
            }
        }
    }

    #[test]
    fn req_10_every_table_compiles_against_its_grammar() {
        for grammar in Grammar::ALL {
            if let (Some(language), Some(table)) =
                (grammar.language(), crate::tables::table_for(grammar))
            {
                crate::compile::compile(&language, table)
                    .unwrap_or_else(|e| panic!("{grammar:?}: {e}"));
                assert!(compiled(grammar).is_some(), "{grammar:?}");
            }
        }
    }

    // Tabla de prueba: solo los cierres son funciones, así que uno dentro de
    // una función normal es una unidad de nivel superior y se prueba el nombre
    // tomado del padre.
    const CLOSURES_ONLY: Table = Table {
        functions: &[FnRule {
            kind: "closure_expression",
            name: &[NameSource::ParentField {
                parent: "let_declaration",
                field: "pattern",
            }],
        }],
        structural: &[StructRule {
            kind: "if_expression",
            requires_field: None,
        }],
        if_like: &[],
        hybrid: &[],
        jumps: &[],
        logical: &[],
        logical_ops: &[],
        transparent: &[],
        opaque: &[],
    };

    fn with_table(table: &Table, source: &str) -> FileStructure {
        let language = Grammar::Rust.language().unwrap();
        let compiled = crate::compile::compile(&language, table).unwrap();
        parsed(analyze_with(&language, &compiled, source))
    }

    #[test]
    fn req_10_a_unit_takes_its_name_from_the_parent_field_when_the_parent_matches() {
        let s = with_table(
            &CLOSURES_ONLY,
            "fn f() {\n    let g = |x: bool| if x { };\n    call(|y: bool| if y { });\n}\n",
        );
        assert_eq!(
            units(&s),
            [("g".to_string(), 2, 1), ("<anonymous>".to_string(), 3, 1)]
        );
        assert_eq!(s.functions, 2);
    }
}
