//! Contador de líneas dirigido por la tabla de lenguajes.
//!
//! Clasifica cada línea como código, comentario o en blanco. Es una función
//! total: no entra en pánico con ninguna entrada.

use crate::counts::LineCounts;
use crate::language::LanguageSpec;
use crate::marker::{Marker, marker_kinds, marker_text};

/// Resultado de analizar un texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextAnalysis {
    pub counts: LineCounts,
    /// Marcadores encontrados en comentarios, en orden de línea.
    pub markers: Vec<Marker>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Blank,
    Comment,
    Code,
}

/// Estado que se conserva de una línea a la siguiente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Normal,
    /// Dentro de un comentario de bloque; `index` es su posición en la tabla.
    Block {
        index: usize,
        depth: u32,
    },
    /// Dentro de una cadena; `index` es su posición en la tabla.
    Str {
        index: usize,
    },
    /// Dentro de una cadena raw con `hashes` almohadillas.
    RawStr {
        hashes: usize,
    },
    /// Dentro de la etiqueta de apertura de un elemento de texto sin formato
    /// (`<script ...`); `index` es su posición en `raw_text_elements`.
    Tag {
        index: usize,
    },
    /// Dentro del contenido de ese elemento: todo es código.
    RawText {
        index: usize,
    },
}

/// Analiza `text` según la sintaxis de `spec`.
///
/// Las líneas se separan por `\n`; un `\r` final se descarta, un BOM inicial se
/// ignora y un último salto de línea no genera una línea extra.
pub fn analyze_text(text: &str, spec: &LanguageSpec) -> TextAnalysis {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut counts = LineCounts::default();
    let mut markers = Vec::new();
    let mut state = State::Normal;
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for (index, raw_line) in body.split_terminator('\n').enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        spans.clear();
        let (kind, next) = classify_line(line, spec, state, &mut spans);
        state = next;
        match kind {
            LineKind::Blank => counts.blank += 1,
            LineKind::Comment => counts.comments += 1,
            LineKind::Code => counts.code += 1,
        }
        for &(from, to) in &spans {
            let comment = line.get(from..to).unwrap_or("");
            for marker_kind in marker_kinds(comment) {
                markers.push(Marker {
                    line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                    kind: marker_kind,
                    text: marker_text(comment),
                });
            }
        }
    }
    TextAnalysis { counts, markers }
}

/// Clasifica una línea y devuelve el estado con el que empieza la siguiente.
/// Añade a `spans` los tramos de la línea (bytes) que son texto de comentario.
fn classify_line(
    line: &str,
    spec: &LanguageSpec,
    start: State,
    spans: &mut Vec<(usize, usize)>,
) -> (LineKind, State) {
    if line.trim().is_empty() {
        let kind = match start {
            State::Normal | State::Tag { .. } | State::RawText { .. } => LineKind::Blank,
            State::Block { .. } => LineKind::Comment,
            State::Str { .. } | State::RawStr { .. } => LineKind::Code,
        };
        return (kind, start);
    }
    if spec.text_is_comment {
        spans.push((0, line.len()));
        return (LineKind::Comment, State::Normal);
    }

    let mut state = start;
    let mut has_code = false;
    let mut comment_from = matches!(start, State::Block { .. }).then_some(0);
    let mut i = 0;
    while let Some(rest) = line.get(i..).filter(|rest| !rest.is_empty()) {
        let Some(ch) = rest.chars().next() else { break };
        match state {
            State::Normal => {
                if ch.is_whitespace() {
                    i += ch.len_utf8();
                } else if let Some((hashes, consumed)) = raw_string_open(spec, line, i) {
                    has_code = true;
                    state = State::RawStr { hashes };
                    i += consumed;
                } else if spec.char_literals && ch == '\'' {
                    has_code = true;
                    i += char_literal_len(rest);
                } else if let Some(prefix) =
                    spec.line_comments.iter().find(|p| rest.starts_with(**p))
                {
                    spans.push((i + prefix.len(), line.len()));
                    return (end_of_line_kind(has_code), State::Normal);
                } else if let Some((index, block)) = block_comment_open(spec, rest) {
                    state = State::Block { index, depth: 1 };
                    i += block.start.len();
                    comment_from = Some(i);
                } else if let Some(index) = raw_text_open(spec, rest) {
                    has_code = true;
                    state = State::Tag { index };
                } else if let Some((index, delimiter)) = string_open(spec, rest) {
                    has_code = true;
                    state = State::Str { index };
                    i += delimiter.open.len();
                } else {
                    has_code = true;
                    i += ch.len_utf8();
                }
            }
            State::Block { index, depth } => {
                let Some(block) = spec.block_comments.get(index) else {
                    state = State::Normal;
                    continue;
                };
                if rest.starts_with(block.end) {
                    if depth <= 1 {
                        spans.push((comment_from.take().unwrap_or(0), i));
                        state = State::Normal;
                    } else {
                        state = State::Block {
                            index,
                            depth: depth - 1,
                        };
                    }
                    i += block.end.len();
                } else if block.nested && rest.starts_with(block.start) {
                    i += block.start.len();
                    state = State::Block {
                        index,
                        depth: depth + 1,
                    };
                } else {
                    i += ch.len_utf8();
                }
            }
            State::Str { index } => {
                has_code = true;
                let Some(delimiter) = spec.strings.get(index) else {
                    state = State::Normal;
                    continue;
                };
                if delimiter.escapes && ch == '\\' {
                    i += 1 + rest.chars().nth(1).map_or(0, char::len_utf8);
                } else if rest.starts_with(delimiter.close) {
                    i += delimiter.close.len();
                    state = State::Normal;
                } else {
                    i += ch.len_utf8();
                }
            }
            State::Tag { index } => {
                if ch == '>' {
                    let self_closing = line.get(..i).is_some_and(|before| before.ends_with('/'));
                    state = if self_closing {
                        State::Normal
                    } else {
                        State::RawText { index }
                    };
                    has_code = true;
                } else {
                    has_code |= !ch.is_whitespace();
                }
                i += ch.len_utf8();
            }
            State::RawText { index } => {
                let name = spec.raw_text_elements.get(index).copied().unwrap_or("");
                if raw_text_closes(rest, name) {
                    state = State::Normal;
                } else {
                    has_code |= !ch.is_whitespace();
                    i += ch.len_utf8();
                }
            }
            State::RawStr { hashes } => {
                has_code = true;
                if raw_string_closes(rest, hashes) {
                    i += 1 + hashes;
                    state = State::Normal;
                } else {
                    i += ch.len_utf8();
                }
            }
        }
    }

    if let Some(from) = comment_from.filter(|_| matches!(state, State::Block { .. })) {
        spans.push((from, line.len()));
    }
    if let State::Str { index } = state
        && spec.strings.get(index).is_some_and(|d| !d.multiline)
    {
        state = State::Normal;
    }
    (end_of_line_kind(has_code), state)
}

/// Si `rest` empieza con la etiqueta de apertura de un elemento de texto sin
/// formato (`<script`, `<STYLE`...), devuelve su índice. El nombre debe terminar
/// en espacio, `>`, `/` o fin de línea.
fn raw_text_open(spec: &LanguageSpec, rest: &str) -> Option<usize> {
    let after_lt = rest.strip_prefix('<')?;
    spec.raw_text_elements
        .iter()
        .enumerate()
        .find_map(|(index, name)| {
            if !after_lt.get(..name.len())?.eq_ignore_ascii_case(name) {
                return None;
            }
            let boundary = after_lt
                .get(name.len()..)?
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace() || c == '>' || c == '/');
            boundary.then_some(index)
        })
}

/// Si `rest` empieza con la etiqueta de cierre `</name`, sin distinguir mayúsculas.
fn raw_text_closes(rest: &str, name: &str) -> bool {
    rest.strip_prefix("</")
        .and_then(|after| after.get(..name.len()))
        .is_some_and(|tag| tag.eq_ignore_ascii_case(name))
}

fn end_of_line_kind(has_code: bool) -> LineKind {
    if has_code {
        LineKind::Code
    } else {
        LineKind::Comment
    }
}

fn block_comment_open<'a>(
    spec: &'a LanguageSpec,
    rest: &str,
) -> Option<(usize, &'a crate::language::BlockComment)> {
    spec.block_comments
        .iter()
        .enumerate()
        .find(|(_, block)| rest.starts_with(block.start))
}

/// Delimitador de cadena que empieza en `rest`; gana el más largo (`"""` sobre `"`).
fn string_open<'a>(
    spec: &'a LanguageSpec,
    rest: &str,
) -> Option<(usize, &'a crate::language::StringDelimiter)> {
    spec.strings
        .iter()
        .enumerate()
        .filter(|(_, delimiter)| rest.starts_with(delimiter.open))
        .max_by_key(|(_, delimiter)| delimiter.open.len())
}

/// Si en `line[i..]` empieza una cadena raw de Rust (`r#"`, `br"`...), devuelve
/// el número de almohadillas y los bytes que ocupa la apertura.
fn raw_string_open(spec: &LanguageSpec, line: &str, i: usize) -> Option<(usize, usize)> {
    if !spec.raw_hash_strings {
        return None;
    }
    let rest = line.get(i..)?;
    let after_prefix = rest.strip_prefix("br").or_else(|| rest.strip_prefix('r'))?;
    let prefix_len = rest.len() - after_prefix.len();
    let previous = line.get(..i).and_then(|before| before.chars().next_back());
    if previous.is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let hashes = after_prefix.bytes().take_while(|b| *b == b'#').count();
    (after_prefix.as_bytes().get(hashes) == Some(&b'"'))
        .then_some((hashes, prefix_len + hashes + 1))
}

fn raw_string_closes(rest: &str, hashes: usize) -> bool {
    rest.strip_prefix('"')
        .is_some_and(|after| after.bytes().take(hashes).filter(|b| *b == b'#').count() == hashes)
}

/// Bytes de un literal de carácter (`'a'`, `'\n'`, `'"'`) que empieza en `rest`.
/// Un lifetime (`'a`) solo consume la comilla.
fn char_literal_len(rest: &str) -> usize {
    let mut chars = rest.chars();
    chars.next();
    match chars.next() {
        Some('\\') => {
            let after = rest.get(2..).unwrap_or("");
            let mut escaped = after.char_indices();
            escaped.next();
            escaped
                .take(10)
                .find(|(_, c)| *c == '\'')
                .map_or(1, |(offset, _)| 2 + offset + 1)
        }
        Some(c) if chars.next() == Some('\'') => 1 + c.len_utf8() + 1,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{LANGUAGES, detect_language};
    use crate::marker::MarkerKind;
    use proptest::prelude::*;

    fn spec(file_name: &str) -> &'static LanguageSpec {
        detect_language(file_name).unwrap()
    }

    fn counts(file_name: &str, text: &str) -> (u64, u64, u64) {
        let c = analyze_text(text, spec(file_name)).counts;
        (c.code, c.comments, c.blank)
    }

    #[test]
    fn req_02_classifies_blank_comment_and_code_lines() {
        let text = "\n// nota\nlet x = 1; // nota\nfn main() {}\n";
        assert_eq!(counts("a.rs", text), (2, 1, 1));
    }

    #[test]
    fn req_02_uses_the_comment_prefix_of_each_language() {
        assert_eq!(counts("a.py", "# c\nx = 1\n"), (1, 1, 0));
        assert_eq!(counts("a.sh", "#!/bin/sh\necho hi # t\n"), (1, 1, 0));
        assert_eq!(counts("a.yaml", "# c\nkey: v\n"), (1, 1, 0));
        assert_eq!(counts("a.json", "// no es comentario en JSON\n"), (1, 0, 0));
    }

    #[test]
    fn req_02_whitespace_only_lines_are_blank() {
        assert_eq!(counts("a.rs", "   \n\t\nfn a() {}\n \t \n"), (1, 0, 3));
    }

    #[test]
    fn req_02_handles_crlf_missing_final_newline_empty_input_and_bom() {
        let lf = counts("a.rs", "fn a() {}\n// c\n\n");
        assert_eq!(lf, (1, 1, 1));
        assert_eq!(counts("a.rs", "fn a() {}\r\n// c\r\n\r\n"), lf);
        assert_eq!(counts("a.rs", "fn a() {}\n// c\n\n").0, 1);
        assert_eq!(counts("a.rs", "no newline at end"), (1, 0, 0));
        assert_eq!(counts("a.rs", ""), (0, 0, 0));
        assert_eq!(counts("a.rs", "\n"), (0, 0, 1));
        assert_eq!(counts("a.rs", "\u{feff}fn a() {}\n"), (1, 0, 0));
    }

    #[test]
    fn req_02_markdown_counts_text_as_comments() {
        assert_eq!(counts("a.md", "# Title\n\ntext\n\n"), (0, 2, 2));
    }

    const NESTED_SAMPLE: &str = "/* a\n/* b */\nc\n*/\n";

    #[test]
    fn req_02_nested_block_comments_only_where_the_language_allows_them() {
        assert_eq!(counts("a.rs", NESTED_SAMPLE), (0, 4, 0));
        assert_eq!(counts("a.js", NESTED_SAMPLE), (2, 2, 0));
    }

    #[test]
    fn req_02_kotlin_has_nested_block_comments_and_raw_strings() {
        // Los comentarios de bloque se anidan, como en Rust.
        assert_eq!(counts("a.kt", NESTED_SAMPLE), (0, 4, 0));
        // Una cadena cruda ocupa varias líneas y su contenido es código.
        assert_eq!(
            counts(
                "a.kt",
                "val s = \"\"\"\n// no es comentario\n/* ni este\n\"\"\"\nval t = 1\n"
            ),
            (5, 0, 0)
        );
        // Las comillas de un literal de carácter no abren una cadena.
        assert_eq!(counts("a.kt", "val c = '\"'\nval t = 1 // x\n"), (2, 0, 0));
        // Una cadena normal termina con la línea y sus marcadores son código.
        assert_eq!(counts("a.kt", "val s = \"// no\"\n// si\n"), (1, 1, 0));
        // Documentación KDoc, anotaciones y el script de Gradle `.kts`.
        assert_eq!(
            counts(
                "build.gradle.kts",
                "/**\n * Doc\n */\n@Suppress(\"x\")\nplugins { }\n"
            ),
            (2, 3, 0)
        );
    }

    #[test]
    fn req_02_swift_has_nested_block_comments_and_multiline_strings() {
        // Los comentarios de bloque se anidan, como en Rust.
        assert_eq!(counts("a.swift", NESTED_SAMPLE), (0, 4, 0));
        // Una cadena multilínea ocupa varias líneas y su contenido es código.
        assert_eq!(
            counts(
                "a.swift",
                "let s = \"\"\"\n// no es comentario\n/* ni este\n\"\"\"\nlet t = 1\n"
            ),
            (5, 0, 0)
        );
        // Una cadena normal termina con la línea y sus marcadores son código.
        assert_eq!(counts("a.swift", "let s = \"// no\"\n// si\n"), (1, 1, 0));
        // Una interpolación con comillas dentro no deja la cadena abierta entre líneas.
        assert_eq!(
            counts("a.swift", "let s = \"a \\(b(\"x\")) c\"\n// si\n"),
            (1, 1, 0)
        );
        // Documentación, atributos y `#if`.
        assert_eq!(
            counts(
                "a.swift",
                "/// Doc\n@available(iOS 15, *)\n#if DEBUG\nlet a = 1\n#endif\n"
            ),
            (4, 1, 0)
        );
    }

    #[test]
    fn req_02_block_comments_mixed_with_code() {
        assert_eq!(
            counts("a.rs", "/* a */\nlet u = 2; /* t */\n/* a */ let v = 3;\n"),
            (2, 1, 0)
        );
        assert_eq!(
            counts("a.rs", "code /* start\nstill */ more\n/* c */\n"),
            (2, 1, 0)
        );
        assert_eq!(counts("a.rs", "/* open\n   inside\n*/ code\n"), (1, 2, 0));
        assert_eq!(
            counts("a.html", "<!-- c -->\n<div>\n<!-- a\n b -->\n"),
            (1, 3, 0)
        );
        assert_eq!(
            counts("a.css", "/* c */\n.a { color: red; } /* t */\n"),
            (1, 1, 0)
        );
    }

    #[test]
    fn req_02_comment_markers_inside_strings_are_code() {
        let text = "let s = \"// no es comentario\";\nlet r = r#\"/* abierto\"#;\nlet t = 1;\n";
        assert_eq!(counts("a.rs", text), (3, 0, 0));
        assert_eq!(counts("a.py", "x = \"# no\"\n# si\n"), (1, 1, 0));
        assert_eq!(counts("a.sh", "echo \"# no\"\n# si\n"), (1, 1, 0));
        assert_eq!(
            counts(
                "a.js",
                "const a = `x // y`;\n// c\nconsole.log(a); /* t */\n"
            ),
            (2, 1, 0)
        );
        assert_eq!(counts("a.rs", "/* c */ \"str // x\"\n"), (1, 0, 0));
    }

    #[test]
    fn req_02_string_escapes_do_not_close_the_string() {
        assert_eq!(
            counts("a.rs", "let s = \"a\\\"//b\";\n// real\n"),
            (1, 1, 0)
        );
        assert_eq!(
            counts("a.rs", "let s = \"a\\\\\"; // c\n// real\n"),
            (1, 1, 0)
        );
    }

    #[test]
    fn req_02_multiline_strings_are_code_and_single_line_strings_end_at_the_newline() {
        assert_eq!(
            counts("a.rs", "let s = \"abc\n// no\ndef\";\n// real\n"),
            (3, 1, 0)
        );
        assert_eq!(
            counts("a.py", "\"\"\"doc\n\nmore\n\"\"\"\nx = 1\n"),
            (5, 0, 0)
        );
        assert_eq!(counts("a.py", "x = 'abc\n# comment\n"), (1, 1, 0));
        assert_eq!(
            counts("a.js", "const t = `a\n// dentro\nb`;\n// fuera\n"),
            (3, 1, 0)
        );
    }

    #[test]
    fn req_02_blank_lines_inside_comments_and_strings_are_not_blank() {
        assert_eq!(counts("a.rs", "/* a\n\n   b */\nfn x() {}\n"), (1, 3, 0));
        assert_eq!(counts("a.rs", "let s = \"a\n\nb\";\n\n"), (3, 0, 1));
    }

    #[test]
    fn req_02_rust_raw_strings_and_char_literals() {
        assert_eq!(
            counts("a.rs", "let s = r##\"a \"# /* b\"##;\nlet t = 1;\n"),
            (2, 0, 0)
        );
        assert_eq!(
            counts("a.rs", "let s = r#\"\n// x\n\"#;\n// c\n"),
            (3, 1, 0)
        );
        assert_eq!(counts("a.rs", "let b = br#\"/*\"#;\n"), (1, 0, 0));
        assert_eq!(counts("a.rs", "let c = '\"';\n// x\n"), (1, 1, 0));
        assert_eq!(counts("a.rs", "let c = '\\'';\n// x\n"), (1, 1, 0));
        assert_eq!(counts("a.rs", "fn a<'a>(x: &'a str) {}\n// c\n"), (1, 1, 0));
    }

    #[test]
    fn req_02_nesting_depth_is_tracked_across_several_levels() {
        assert_eq!(
            counts("a.rs", "/* a /* b /* c */ d */ e */ code\n// x\n"),
            (1, 1, 0)
        );
        assert_eq!(
            counts("a.rs", "/* a\n/* b\n/* c */\nd */\ne */\nfn f() {}\n"),
            (1, 5, 0)
        );
    }

    #[test]
    fn req_02_an_escaped_quote_at_the_end_of_a_line_keeps_the_string_open() {
        assert_eq!(
            counts("a.rs", "let s = \"a\\\"\n// dentro\n\";\n// fuera\n"),
            (3, 1, 0)
        );
    }

    #[test]
    fn req_02_raw_strings_close_where_they_should_wherever_they_start() {
        assert_eq!(counts("a.rs", "let s = r#\"\"#; // c\n// d\n"), (1, 1, 0));
        assert_eq!(counts("a.rs", "let s = r#\"a\"#;\n// c\n"), (1, 1, 0));
        assert_eq!(counts("a.rs", "let p = r\"C:\\\"; // c\n// d\n"), (1, 1, 0));
    }

    fn raw_open(file_name: &str, text: &str, at: usize) -> Option<(usize, usize)> {
        raw_string_open(spec(file_name), text, at)
    }

    #[test]
    fn req_02_raw_string_openings_are_recognised_only_at_a_word_boundary() {
        assert_eq!(raw_open("a.rs", "r#\"x\"#", 0), Some((1, 3)));
        assert_eq!(raw_open("a.rs", "br##\"x\"##", 0), Some((2, 5)));
        assert_eq!(raw_open("a.rs", "r\"x\"", 0), Some((0, 2)));
        assert_eq!(raw_open("a.rs", " r\"x\"", 1), Some((0, 2)));
        assert_eq!(raw_open("a.rs", "xr\"x\"", 1), None);
        assert_eq!(raw_open("a.rs", "x_r\"x\"", 2), None);
        assert_eq!(raw_open("a.rs", "r#x", 0), None);
        assert_eq!(raw_open("a.rs", "ruby", 0), None);
        assert_eq!(raw_open("a.py", "r\"x\"", 0), None);
    }

    #[test]
    fn req_02_char_literals_are_measured_and_lifetimes_only_consume_the_quote() {
        assert_eq!(char_literal_len("'a' x"), 3);
        assert_eq!(char_literal_len("'é'"), 4);
        assert_eq!(char_literal_len("'\"'"), 3);
        assert_eq!(char_literal_len("'\\n' x"), 4);
        assert_eq!(char_literal_len("'\\'' x"), 4);
        assert_eq!(char_literal_len("'\\u{1F600}' x"), 11);
        assert_eq!(char_literal_len("'a>"), 1);
        assert_eq!(char_literal_len("'\\n"), 1);
        assert_eq!(char_literal_len("'"), 1);
    }

    /// Una muestra por lenguaje: quitar cualquier elemento de su fila en la tabla
    /// cambia el resultado. Añadir un lenguaje exige añadir su muestra.
    const SAMPLES: &[(&str, &str, (u64, u64, u64))] = &[
        ("a.rs", "// c\nlet a = 1; /* t */\n/* b */\n", (1, 2, 0)),
        (
            "a.ts",
            "// c\nconst a = `x // y\n/* z */`;\n/* b */\nconst s = \"/*\";\nconst t = '/*';\nconst u = 1;\n",
            (5, 2, 0),
        ),
        (
            "a.js",
            "// c\nconst a = `x // y\n/* z */`;\n/* b */\nconst s = \"/*\";\nconst t = '/*';\nconst u = 1;\n",
            (5, 2, 0),
        ),
        (
            "A.java",
            "// c\nString a = \"\"\"\n/* z */\n\"\"\";\n/* b */\nString s = \"/*\";\nchar t = '/*';\nint u = 1;\n",
            (6, 2, 0),
        ),
        (
            "a.py",
            "# c\nx = \"\"\"a\n# b\n\"\"\"\ny = '''a\n# b\n'''\n# d\nz = 'abc\n# e\n",
            (7, 3, 0),
        ),
        (
            "a.sh",
            "# c\necho \"a\n# b\"\necho 'a\n# b'\n# d\n",
            (4, 2, 0),
        ),
        (
            "Dockerfile",
            "# c\necho \"a\n# b\"\necho 'a\n# b'\n# d\n",
            (4, 2, 0),
        ),
        (
            "Makefile",
            "# c\necho \"a\n# b\"\necho 'a\n# b'\n# d\n",
            (4, 2, 0),
        ),
        ("a.yaml", "# c\nkey: v # t\n", (1, 1, 0)),
        (
            "a.toml",
            "# c\nkey = 1 # t\nm = \"\"\"a\n# in\n\"\"\"\nn = '''b\n# in\n'''\na = \"'''\"\nb = '\"\"\"'\nc = '''C:\\'''\n# d\n",
            (10, 2, 0),
        ),
        ("a.json", "{\n  \"a\": \"// no\"\n}\n", (3, 0, 0)),
        (
            "a.html",
            "<!-- c -->\n<div>\n<!-- a\n b -->\n<p>hi</p> <!-- t -->\n<script>\nx = \"<!--\";\ny = 1;\n</script>\n",
            (6, 3, 0),
        ),
        (
            "a.css",
            "/* c */\n.a { content: \"/*\"; }\n.b { content: '/*'; }\n.c { color: red; }\n",
            (3, 1, 0),
        ),
        ("a.md", "# T\n\ntext\n", (0, 2, 1)),
        ("a.kt", "// c\n/* b */\nfun a() {}\n\n", (1, 2, 1)),
        ("a.swift", "// c\n/* b */\nfunc a() {}\n\n", (1, 2, 1)),
    ];

    #[test]
    fn req_02_every_language_in_the_table_has_a_sample_that_exercises_its_syntax() {
        for (file_name, text, expected) in SAMPLES {
            assert_eq!(counts(file_name, text), *expected, "{file_name}");
        }
        let sampled: std::collections::BTreeSet<_> = SAMPLES
            .iter()
            .map(|(file_name, _, _)| spec(file_name).name)
            .collect();
        let all: std::collections::BTreeSet<_> = LANGUAGES.iter().map(|spec| spec.name).collect();
        assert_eq!(
            sampled, all,
            "falta una muestra para algún lenguaje de la tabla"
        );
    }

    #[test]
    fn req_02_html_script_and_style_content_is_code_even_with_comment_lookalikes() {
        let script = "<html>\n<script>\n  // no es comentario aquí\n  const s = \"<!--\";\n\n  /* x */\n</script>\n<!-- comentario real -->\n<p>hi</p>\n";
        assert_eq!(counts("a.html", script), (7, 1, 1));
        let style = "<style\n  media=\"all\">\na { color: red; }\n</style>\n<!-- c -->\n";
        assert_eq!(counts("a.html", style), (4, 1, 0));
    }

    #[test]
    fn req_02_html_raw_text_elements_ignore_case_and_close_on_the_same_line() {
        assert_eq!(
            counts("a.html", "<SCRIPT>x</SCRIPT>\n<!-- c -->\n"),
            (1, 1, 0)
        );
        assert_eq!(
            counts("a.html", "<script src=\"a.js\"></script>\n<!-- c -->\n"),
            (1, 1, 0)
        );
        assert_eq!(counts("a.html", "<script/>\n<!-- c -->\n"), (1, 1, 0));
    }

    #[test]
    fn req_02_html_only_exact_script_and_style_tags_open_raw_text() {
        assert_eq!(counts("a.html", "<scripture>\n<!-- c -->\n"), (1, 1, 0));
        assert_eq!(counts("a.html", "<styles>\n<!-- c -->\n"), (1, 1, 0));
        assert_eq!(
            counts("a.html", "<!-- <script> -->\n<!-- c -->\n"),
            (0, 2, 0)
        );
        assert_eq!(counts("a.md", "<script>\ntext\n"), (0, 2, 0));
    }

    #[test]
    fn req_02_html_raw_text_lines_without_any_whitespace_are_still_code() {
        let text = "<style\nmedia=\"all\"\nx>\na{color:red}\n</style>\n<!-- c -->\n";
        assert_eq!(counts("a.html", text), (5, 1, 0));
    }

    #[test]
    fn req_02_html_raw_text_can_open_in_the_middle_of_a_line() {
        let text = "<p>a</p> <script>\nvar x = 1;\n</script>\n<!-- c -->\n";
        assert_eq!(counts("a.html", text), (3, 1, 0));
    }

    #[test]
    fn req_02_html_unclosed_script_and_unclosed_comment_inside_it_do_not_swallow_the_file() {
        assert_eq!(
            counts(
                "a.html",
                "<script>\nconst a = \"<!--\";\nconst b = 1;\n</script>\n"
            ),
            (4, 0, 0)
        );
        assert_eq!(counts("a.html", "<script>\nconst a = 1;\n"), (2, 0, 0));
        assert_eq!(counts("a.html", "<script"), (1, 0, 0));
    }

    #[test]
    fn req_02_unclosed_delimiters_at_end_of_file_and_very_long_lines_do_not_panic() {
        assert_eq!(counts("a.rs", "/* never closed"), (0, 1, 0));
        assert_eq!(counts("a.rs", "\"never closed"), (1, 0, 0));
        assert_eq!(counts("a.rs", "r#\"never closed"), (1, 0, 0));
        assert_eq!(counts("a.rs", "'"), (1, 0, 0));
        let long = format!("{}/*{}", "a".repeat(1_000_000), "b".repeat(1_000_000));
        assert_eq!(counts("a.rs", &long), (1, 0, 0));
    }

    fn markers(file_name: &str, text: &str) -> Vec<(u32, MarkerKind, String)> {
        analyze_text(text, spec(file_name))
            .markers
            .into_iter()
            .map(|m| (m.line, m.kind, m.text))
            .collect()
    }

    #[test]
    fn req_03_markers_are_only_taken_from_comments() {
        let text = "// TODO: revisar\nlet s = \"TODO\";\ntodo!();\n";
        assert_eq!(
            markers("a.rs", text),
            vec![(1, MarkerKind::Todo, "TODO: revisar".to_string())]
        );
        assert_eq!(
            markers("a.py", "x = 1\n# FIXME arreglar\n"),
            vec![(2, MarkerKind::Fixme, "FIXME arreglar".to_string())]
        );
    }

    #[test]
    fn req_03_finds_markers_after_code_and_inside_block_comments() {
        assert_eq!(
            markers("a.rs", "let x = 1; // HACK: y\n"),
            vec![(1, MarkerKind::Hack, "HACK: y".to_string())]
        );
        let block = "/* a\n   FIXME: b\n*/\nfn f() {} /* TODO c */\n";
        assert_eq!(
            markers("a.rs", block),
            vec![
                (2, MarkerKind::Fixme, "FIXME: b".to_string()),
                (4, MarkerKind::Todo, "TODO c".to_string()),
            ]
        );
        assert_eq!(
            markers("a.md", "texto\nmás TODO aquí\n"),
            vec![(2, MarkerKind::Todo, "más TODO aquí".to_string())]
        );
    }

    #[test]
    fn req_03_reports_every_marker_and_numbers_lines_the_same_with_crlf() {
        let text = "// TODO y FIXME\n\n// HACK\n";
        let expected = vec![
            (1, MarkerKind::Todo, "TODO y FIXME".to_string()),
            (1, MarkerKind::Fixme, "TODO y FIXME".to_string()),
            (3, MarkerKind::Hack, "HACK".to_string()),
        ];
        assert_eq!(markers("a.rs", text), expected);
        assert_eq!(markers("a.rs", &text.replace('\n', "\r\n")), expected);
    }

    #[test]
    fn req_03_ignores_words_that_only_contain_a_marker() {
        assert!(markers("a.rs", "// TODOS mastodon todolist TODO_LATER\n").is_empty());
    }

    fn language_and_text() -> impl Strategy<Value = (usize, String)> {
        (0..LANGUAGES.len(), "[ a-z/*#\"'\\\\\n\r<!>-]{0,200}")
    }

    proptest! {
        #[test]
        fn req_02_never_panics_and_accounts_for_every_line((index, text) in language_and_text()) {
            let analysis = analyze_text(&text, &LANGUAGES[index]);
            let body = text.strip_prefix('\u{feff}').unwrap_or(&text);
            prop_assert_eq!(analysis.counts.total(), body.split_terminator('\n').count() as u64);
        }

        #[test]
        fn req_02_crlf_and_lf_give_the_same_counts((index, text) in language_and_text()) {
            let lf = text.replace('\r', "");
            let crlf = lf.replace('\n', "\r\n");
            prop_assert_eq!(
                analyze_text(&lf, &LANGUAGES[index]),
                analyze_text(&crlf, &LANGUAGES[index])
            );
        }
    }
}
