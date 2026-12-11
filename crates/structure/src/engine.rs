//! Cálculo de la complejidad cognitiva de un archivo.
//!
//! El recorrido es iterativo, con una pila explícita: el código hostil con
//! miles de niveles de anidamiento no puede desbordar la pila del hilo. Qué es
//! una función o una estructura lo dice la tabla compilada del lenguaje.

use std::ops::ControlFlow;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use debtscope_core::{
    ApproxReason, FileStructure, FunctionComplexity, MODULE_NAME, Structure, Unit, UnitKind,
};
use tree_sitter::{Language, Node, ParseOptions, ParseState, Parser, TreeCursor};

use crate::Grammar;
use crate::compile::{Compiled, Jump, Label, NameFrom, compile};
use crate::tables::table_for;

/// Longitud máxima, en caracteres, del nombre de una función en el informe.
pub const MAX_NAME_CHARS: usize = 100;

/// Plazo por defecto para analizar un archivo.
pub const DEFAULT_FILE_TIMEOUT: Duration = Duration::from_secs(5);

/// Cada cuántos nodos recorridos se mira el reloj.
const CHECK_EVERY: usize = 4096;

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

/// Límites del análisis de un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Tiempo máximo para analizar y recorrer un archivo. Al agotarse, el
    /// archivo se descarta entero (un valor a medias engañaría).
    pub per_file: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            per_file: DEFAULT_FILE_TIMEOUT,
        }
    }
}

/// Complejidad cognitiva de `source`, con la gramática que corresponde a `path`.
pub fn analyze(path: &str, source: &str, limits: &Limits) -> Structure {
    match Grammar::for_path(path) {
        Some(grammar) => analyze_grammar(grammar, source, limits),
        None => Structure::Unavailable(ApproxReason::NoGrammar),
    }
}

/// Complejidad cognitiva de `source` según `grammar`.
pub fn analyze_grammar(grammar: Grammar, source: &str, limits: &Limits) -> Structure {
    let Some(language) = grammar.language() else {
        return Structure::Unavailable(ApproxReason::FeatureDisabled);
    };
    let Some(compiled) = compiled(grammar) else {
        return Structure::Unavailable(ApproxReason::NoGrammar);
    };
    // Un plazo tan grande que no cabe en un `Instant` equivale a no tenerlo.
    let deadline = Instant::now().checked_add(limits.per_file);
    let mut expired = |_: Phase| deadline.is_some_and(|deadline| Instant::now() >= deadline);
    analyze_with(&language, compiled, source, &mut expired)
}

struct Frame<'t> {
    node: Node<'t>,
    level: u64,
    unit: usize,
    /// El padre admite `else` (es un condicional).
    in_if: bool,
    /// El nodo es directamente la rama de un `else`: un condicional aquí es
    /// un `else if` y no suma ni sube el nivel por su cuenta.
    after_else: bool,
}

struct Accumulator {
    kind: UnitKind,
    function: FunctionComplexity,
}

fn line_of(node: Node<'_>) -> u32 {
    u32::try_from(node.start_position().row.saturating_add(1)).unwrap_or(u32::MAX)
}

/// Líneas que ocupa el nodo, de la primera a la última, ambas incluidas.
fn lines_of(node: Node<'_>) -> u32 {
    let (start, end) = (node.start_position().row, node.end_position().row);
    u32::try_from(end.saturating_sub(start).saturating_add(1)).unwrap_or(u32::MAX)
}

/// El texto del nodo, acotado. Un nodo vacío (la recuperación de errores deja nodos
/// ausentes, sin texto) no es un nombre: el esquema del informe exige al menos un carácter.
fn text_of(node: Option<Node<'_>>, source: &str) -> Option<String> {
    let text = node?.utf8_text(source.as_bytes()).ok()?;
    Some(text.chars().take(MAX_NAME_CHARS).collect()).filter(|name: &String| !name.is_empty())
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

/// Si el salto lleva etiqueta (y, si la tabla lo pide, empieza por una de sus palabras).
fn has_label<'t>(node: Node<'t>, jump: &Jump, cursor: &mut TreeCursor<'t>) -> bool {
    if !jump.keywords.is_empty()
        && !node
            .child(0)
            .is_some_and(|first| jump.keywords.contains(&first.kind_id()))
    {
        return false;
    }
    match &jump.label {
        Label::Field(field) => node.child_by_field_id(field.get()).is_some(),
        Label::Child(kinds) => node
            .children(cursor)
            .any(|child| kinds.contains(&child.kind_id())),
    }
}

/// Si el nodo es una operación binaria con un operador lógico.
fn is_logical<'t>(node: Node<'t>, compiled: &Compiled, cursor: &mut TreeCursor<'t>) -> bool {
    compiled.role(node.kind_id()).logical
        && node
            .children(cursor)
            .any(|child| !child.is_named() && compiled.role(child.kind_id()).logical_op)
}

/// Recorre en orden de código la cadena de operadores lógicos que empieza en
/// `start`, atravesando los paréntesis. Devuelve cuántas secuencias hay (una
/// por el primer operador y otra por cada cambio) y deja en `operands` lo que
/// la cadena no consume: llamadas, negaciones y demás cortan la secuencia.
fn sequences<'t>(
    start: Node<'t>,
    compiled: &Compiled,
    cursor: &mut TreeCursor<'t>,
    pending: &mut Vec<Node<'t>>,
    operands: &mut Vec<Node<'t>>,
) -> u64 {
    pending.clear();
    operands.clear();
    pending.push(start);
    let mut count = 0u64;
    let mut last = None;
    while let Some(node) = pending.pop() {
        if !node.is_named() {
            if compiled.role(node.kind_id()).logical_op && last != Some(node.kind_id()) {
                count = count.saturating_add(1);
                last = Some(node.kind_id());
            }
            continue;
        }
        if compiled.role(node.kind_id()).transparent || is_logical(node, compiled, cursor) {
            let first = pending.len();
            pending.extend(node.children(cursor));
            pending[first..].reverse();
        } else {
            operands.push(node);
        }
    }
    count
}

fn add(unit: &mut Accumulator, amount: u64) {
    unit.function.value = unit.function.value.saturating_add(amount);
}

/// Momento en el que se consulta el reloj.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Durante el análisis sintáctico.
    Parsing,
    /// Justo al terminar el análisis.
    Parsed,
    /// Cada [`CHECK_EVERY`] nodos del recorrido.
    Walking,
}

/// `expired` dice si se agotó el tiempo.
fn analyze_with(
    language: &Language,
    compiled: &Compiled,
    source: &str,
    expired: &mut dyn FnMut(Phase) -> bool,
) -> Structure {
    let timeout = Structure::Unavailable(ApproxReason::Timeout);
    let mut parser = Parser::new();
    if parser.set_language(language).is_err() {
        return Structure::Unavailable(ApproxReason::NoGrammar);
    }
    let bytes = source.as_bytes();
    let mut progress = |_: &ParseState| {
        if expired(Phase::Parsing) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let tree = parser.parse_with_options(
        &mut |offset, _| bytes.get(offset..).unwrap_or_default(),
        None,
        Some(ParseOptions::new().progress_callback(&mut progress)),
    );
    let Some(tree) = tree else {
        return timeout;
    };
    if expired(Phase::Parsed) {
        return timeout;
    }
    let root = tree.root_node();

    let mut units = vec![Accumulator {
        kind: UnitKind::Module,
        function: FunctionComplexity {
            name: MODULE_NAME.to_string(),
            line: 1,
            value: 0,
            lines: None,
            max_nesting: 0,
        },
    }];
    let mut stack = vec![Frame {
        node: root,
        level: 0,
        unit: MODULE,
        in_if: false,
        after_else: false,
    }];
    let mut cursor = root.walk();
    let (mut pending, mut operands) = (Vec::new(), Vec::new());
    let mut visited = 0usize;

    while let Some(Frame {
        node,
        level,
        unit,
        in_if,
        after_else,
    }) = stack.pop()
    {
        visited += 1;
        if visited.is_multiple_of(CHECK_EVERY) && expired(Phase::Walking) {
            return timeout;
        }
        let role = compiled.role(node.kind_id());
        if role.opaque {
            continue;
        }
        let mut child_level = level;
        let mut child_unit = unit;
        let mut counted_else = false;
        if let Some(function) = &role.function {
            if unit == MODULE {
                units.push(Accumulator {
                    kind: UnitKind::Function,
                    function: FunctionComplexity {
                        name: name_of(node, &function.names, source),
                        line: line_of(node),
                        value: 0,
                        lines: Some(lines_of(node)),
                        max_nesting: 0,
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
            if applies && role.if_like && after_else {
                // `else if`: ya lo cuenta el `else`, y el nivel es el del `if` inicial.
                child_level = level;
            } else if applies {
                add(&mut units[unit], level.saturating_add(1));
                child_level = level.saturating_add(1);
            }
        } else if role.hybrid && in_if {
            add(&mut units[unit], 1);
            counted_else = true;
        } else if let Some(jump) = &role.jump {
            if has_label(node, jump, &mut cursor) {
                add(&mut units[unit], 1);
            }
        } else if role.logical && is_logical(node, compiled, &mut cursor) {
            let count = sequences(node, compiled, &mut cursor, &mut pending, &mut operands);
            add(&mut units[unit], count);
            stack.extend(operands.iter().rev().map(|operand| Frame {
                node: *operand,
                level,
                unit,
                in_if: false,
                after_else: false,
            }));
            continue;
        }

        let deepest = &mut units[child_unit].function.max_nesting;
        *deepest = (*deepest).max(child_level);

        // Los hijos se apilan al revés para desapilarlos en orden de código.
        let first = stack.len();
        cursor.reset(node);
        if cursor.goto_first_child() {
            let mut previous_else = false;
            loop {
                let child = cursor.node();
                stack.push(Frame {
                    node: child,
                    level: child_level,
                    unit: child_unit,
                    in_if: role.if_like,
                    after_else: counted_else || previous_else,
                });
                // Un comentario entre `else` y `if` no rompe el `else if`.
                if !child.is_extra() {
                    previous_else = role.if_like && compiled.role(child.kind_id()).hybrid;
                }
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
    use crate::table::{FnRule, JumpRule, LabelRule, NameSource, StructRule, Table};
    use debtscope_core::{FileStructure, MODULE_NAME};

    fn parsed(structure: Structure) -> FileStructure {
        match structure {
            Structure::Parsed(s) => s,
            other => panic!("{other:?}"),
        }
    }

    fn rust(source: &str) -> FileStructure {
        parsed(analyze_grammar(Grammar::Rust, source, &Limits::default()))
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
            let result = analyze_grammar(grammar, "", &Limits::default());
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
        parsed(analyze_with(&language, &compiled, source, &mut |_| false))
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

    const NOTHING: Table = Table {
        functions: &[],
        structural: &[],
        if_like: &[],
        hybrid: &[],
        jumps: &[],
        logical: &[],
        logical_ops: &[],
        transparent: &[],
        opaque: &[],
    };

    #[test]
    fn req_10_a_jump_with_a_label_field_counts_only_when_the_field_is_present() {
        // `if_expression` hace de salto y su `alternative` de etiqueta.
        let table = Table {
            jumps: &[JumpRule {
                kind: "if_expression",
                keywords: &[],
                label: LabelRule::Field("alternative"),
            }],
            ..NOTHING
        };
        let s = with_table(&table, "fn f(c: bool) { if c { } else { } if c { } }");
        assert_eq!(s.value, 1);
    }

    macro_rules! break_table {
        ($keywords:expr) => {
            Table {
                jumps: &[JumpRule {
                    kind: "break_expression",
                    keywords: $keywords,
                    label: LabelRule::ChildKind("label"),
                }],
                ..NOTHING
            }
        };
    }

    #[test]
    fn req_10_a_jump_only_counts_when_it_starts_with_one_of_its_keywords() {
        const ANY: Table = break_table!(&[]);
        const BREAK: Table = break_table!(&["break"]);
        const CONTINUE: Table = break_table!(&["continue"]);
        let source = "fn f() { 'a: loop { break 'a; } }";
        assert_eq!(with_table(&ANY, source).value, 1);
        assert_eq!(with_table(&BREAK, source).value, 1);
        assert_eq!(with_table(&CONTINUE, source).value, 0);
    }

    #[test]
    fn req_10_a_jump_without_a_label_does_not_count() {
        let table = Table {
            jumps: &[JumpRule {
                kind: "break_expression",
                keywords: &[],
                label: LabelRule::ChildKind("label"),
            }],
            ..NOTHING
        };
        assert_eq!(with_table(&table, "fn f() { loop { break; } }").value, 0);
    }

    #[test]
    fn req_10_operators_that_are_not_logical_do_not_form_a_sequence() {
        let s = rust("fn f(a: i32, b: i32, c: i32) -> i32 { a + b * c }");
        assert_eq!(s.value, 0);
        let s = rust("fn f(a: i32, b: i32) -> bool { a < b }");
        assert_eq!(s.value, 0);
    }

    #[test]
    fn req_18_a_very_long_logical_chain_is_walked_without_recursion() {
        const TERMS: usize = 20_000;
        let source = format!(
            "fn f(a: bool) -> bool {{ {} }}",
            vec!["a"; TERMS].join(" && ")
        );
        let s = std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || rust(&source))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(s.value, 1);
    }

    /// Reloj de prueba: cuenta las consultas de cada fase y vence en la
    /// consulta `expire_at` de la fase indicada.
    #[derive(Default)]
    struct Calls {
        parsing: usize,
        parsed: usize,
        walking: usize,
    }

    fn clock(
        expire_in: Option<(Phase, usize)>,
    ) -> (
        impl FnMut(Phase) -> bool,
        std::rc::Rc<std::cell::RefCell<Calls>>,
    ) {
        let calls = std::rc::Rc::new(std::cell::RefCell::new(Calls::default()));
        let seen = calls.clone();
        (
            move |phase| {
                let mut calls = seen.borrow_mut();
                let count = match phase {
                    Phase::Parsing => &mut calls.parsing,
                    Phase::Parsed => &mut calls.parsed,
                    Phase::Walking => &mut calls.walking,
                };
                *count += 1;
                expire_in == Some((phase, *count))
            },
            calls,
        )
    }

    fn run_with(source: &str, expired: &mut dyn FnMut(Phase) -> bool) -> Structure {
        let language = Grammar::Rust.language().unwrap();
        let compiled = compiled(Grammar::Rust).unwrap();
        analyze_with(&language, compiled, source, expired)
    }

    fn node_count(source: &str) -> usize {
        let language = Grammar::Rust.language().unwrap();
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&language).unwrap();
        let tree = parser.parse(source, None).unwrap();
        let mut cursor = tree.walk();
        let mut stack = vec![tree.root_node()];
        let mut count = 0;
        while let Some(node) = stack.pop() {
            count += 1;
            stack.extend(node.children(&mut cursor));
        }
        count
    }

    #[test]
    fn req_18_an_expired_limit_after_parsing_gives_timeout_even_for_a_tiny_file() {
        let (mut expiring, calls) = clock(Some((Phase::Parsed, 1)));
        assert_eq!(
            run_with("fn f() {}", &mut expiring),
            Structure::Unavailable(ApproxReason::Timeout)
        );
        assert_eq!(calls.borrow().walking, 0);
    }

    #[test]
    fn req_18_an_expired_limit_while_parsing_gives_timeout() {
        let source = "fn f(c: bool) { if c { } }\n".repeat(2_000);
        let (mut expiring, calls) = clock(Some((Phase::Parsing, 1)));
        assert_eq!(
            run_with(&source, &mut expiring),
            Structure::Unavailable(ApproxReason::Timeout)
        );
        assert_eq!(calls.borrow().parsed, 0);
    }

    #[test]
    fn req_18_the_clock_is_read_after_parsing_and_then_every_4096_nodes() {
        let (mut never, calls) = clock(None);
        let small = "fn f(c: bool) { if c { } }";
        assert!(node_count(small) < CHECK_EVERY);
        assert!(matches!(run_with(small, &mut never), Structure::Parsed(_)));
        assert_eq!((calls.borrow().parsed, calls.borrow().walking), (1, 0));

        let source = "fn f(c: bool) { if c { } }\n".repeat(2_000);
        let nodes = node_count(&source);
        assert!(nodes > 3 * CHECK_EVERY, "{nodes}");
        let (mut never, calls) = clock(None);
        assert!(matches!(
            run_with(&source, &mut never),
            Structure::Parsed(_)
        ));
        assert_eq!(calls.borrow().parsed, 1);
        assert_eq!(calls.borrow().walking, nodes / CHECK_EVERY);
    }

    #[test]
    fn req_18_the_traversal_gives_timeout_when_the_clock_expires_midway() {
        let source = "fn f(c: bool) { if c { } }\n".repeat(2_000);
        let (mut expiring, calls) = clock(Some((Phase::Walking, 2)));
        assert_eq!(
            run_with(&source, &mut expiring),
            Structure::Unavailable(ApproxReason::Timeout)
        );
        assert_eq!(calls.borrow().walking, 2);
    }

    #[test]
    fn req_10_a_file_with_syntax_errors_is_partial_and_keeps_what_it_understood() {
        let s = rust("fn good(c: bool) { if c { } }\n\nfn bad(c: bool) {\n    if c {\n");
        assert!(s.partial);
        assert!(s.value >= 1);
        assert_eq!(
            s.top.iter().find(|f| f.name == "good").map(|f| f.value),
            Some(1)
        );
        assert!(!rust("fn ok(c: bool) { if c { } }").partial);
    }

    #[test]
    fn req_10_prose_and_control_characters_with_a_code_extension_do_not_panic() {
        for text in [
            "This is not code. It was a dark and stormy night; the rain fell.",
            "\u{0}\u{1}\u{2}\u{7f}\u{feff}\u{0}",
            "\u{1f600}\u{1f600} fn \u{202e}",
            "))))))]]]]}}}}",
        ] {
            let s = rust(text);
            assert!(s.partial, "{text:?}");
        }
    }

    #[test]
    fn req_10_analyze_chooses_the_grammar_by_path_and_reports_unknown_ones() {
        let limits = Limits::default();
        let rust_file = analyze("src/lib.rs", "fn f(c: bool) { if c { } }", &limits);
        assert_eq!(parsed(rust_file).value, 1);
        assert_eq!(
            analyze("script.sh", "if true; then :; fi", &limits),
            Structure::Unavailable(ApproxReason::NoGrammar)
        );
        assert_eq!(
            analyze("Makefile", "all:", &limits),
            Structure::Unavailable(ApproxReason::NoGrammar)
        );
    }

    #[test]
    fn req_18_the_default_limit_is_five_seconds() {
        assert_eq!(
            Limits::default().per_file,
            std::time::Duration::from_secs(5)
        );
    }
}
