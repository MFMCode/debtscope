//! El escape de todo texto que llega al documento (SC-04).
//!
//! Es la **única** vía por la que un dato del JSON (que viene del repositorio analizado)
//! se escribe en el HTML: ni `sections` ni `svg` añaden un `&str` sin pasar por aquí.

use std::borrow::Cow;
use std::fmt::Write;

/// `text` listo para ir en el contenido de un elemento o en un atributo entre comillas:
/// `& < > " '` como entidades, y los caracteres de control y de inversión de texto como
/// `\xNN` o `\u{…}` (igual que la terminal), para que ni un salto de línea ni una
/// secuencia de escape cambien lo que se ve o se copia.
pub fn escape(text: &str) -> Cow<'_, str> {
    if !text.chars().any(needs_escape) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if is_unsafe(c) => {
                let _ = match u8::try_from(c) {
                    Ok(byte) => write!(out, "\\x{byte:02x}"),
                    Err(_) => write!(out, "\\u{{{:x}}}", c as u32),
                };
            }
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

fn needs_escape(c: char) -> bool {
    matches!(c, '&' | '<' | '>' | '"' | '\'') || is_unsafe(c)
}

fn is_unsafe(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn req_17_the_five_special_characters_become_entities() {
        assert_eq!(escape("&<>\"'"), "&amp;&lt;&gt;&quot;&#39;");
        assert_eq!(
            escape("<script>alert(1)</script>.js"),
            "&lt;script&gt;alert(1)&lt;/script&gt;.js"
        );
        assert_eq!(
            escape("\"><img src=x onerror=alert(1)>"),
            "&quot;&gt;&lt;img src=x onerror=alert(1)&gt;"
        );
    }

    #[test]
    fn req_17_control_and_direction_characters_are_shown_not_written() {
        assert_eq!(escape("a\u{1b}[31mb"), "a\\x1b[31mb");
        assert_eq!(escape("line\nbreak\ttab\r"), "line\\x0abreak\\x09tab\\x0d");
        assert_eq!(escape("\u{202e}txt.exe"), "\\u{202e}txt.exe");
        assert_eq!(escape("\u{0}"), "\\x00");
        assert_eq!(escape("\u{85}"), "\\x85");
    }

    #[test]
    fn req_17_plain_text_is_returned_without_copying() {
        for text in ["", "plain text", "ñandú ü 日本語", "src/main.rs"] {
            assert!(matches!(escape(text), Cow::Borrowed(_)), "{text}");
            assert_eq!(escape(text), text);
        }
    }

    #[test]
    fn req_17_an_ampersand_is_escaped_first_so_entities_are_not_doubled_wrongly() {
        assert_eq!(escape("&lt;"), "&amp;lt;");
        assert_eq!(escape("&amp;"), "&amp;amp;");
    }

    proptest! {
        #[test]
        fn req_17_the_escaped_text_never_contains_a_markup_or_control_character(text in "\\PC{0,80}|[<>&\"'\\x00-\\x1f]{0,40}") {
            let escaped = escape(&text);
            prop_assert!(!escaped.contains(['<', '>', '"', '\'']));
            prop_assert!(!escaped.chars().any(is_unsafe));
            // Todo `&` que queda empieza una de nuestras entidades.
            for (at, _) in escaped.match_indices('&') {
                let rest = &escaped[at..];
                prop_assert!(["&amp;", "&lt;", "&gt;", "&quot;", "&#39;"].iter().any(|e| rest.starts_with(e)));
            }
        }
    }
}
