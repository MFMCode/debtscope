//! Contador de líneas dirigido por la tabla de lenguajes.
//!
//! Clasifica cada línea como código, comentario o en blanco. Es una función
//! total: no entra en pánico con ninguna entrada.

use crate::counts::LineCounts;
use crate::language::LanguageSpec;

/// Resultado de analizar un texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextAnalysis {
    pub counts: LineCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Blank,
    Comment,
    Code,
}

/// Analiza `text` según la sintaxis de `spec`.
///
/// Las líneas se separan por `\n`; un `\r` final se descarta, un BOM inicial se
/// ignora y un último salto de línea no genera una línea extra.
pub fn analyze_text(text: &str, spec: &LanguageSpec) -> TextAnalysis {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut counts = LineCounts::default();
    for raw_line in body.split_terminator('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        match classify_line(line, spec) {
            LineKind::Blank => counts.blank += 1,
            LineKind::Comment => counts.comments += 1,
            LineKind::Code => counts.code += 1,
        }
    }
    TextAnalysis { counts }
}

fn classify_line(line: &str, spec: &LanguageSpec) -> LineKind {
    let content = line.trim_start();
    if content.is_empty() {
        return LineKind::Blank;
    }
    if spec.text_is_comment {
        return LineKind::Comment;
    }
    if spec
        .line_comments
        .iter()
        .any(|prefix| content.starts_with(prefix))
    {
        return LineKind::Comment;
    }
    LineKind::Code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{LANGUAGES, detect_language};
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
