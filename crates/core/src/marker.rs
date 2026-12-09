//! Marcadores `TODO`, `FIXME` y `HACK` dentro de comentarios.

use serde::Serialize;

/// Longitud máxima, en caracteres, del texto guardado de un marcador.
pub const MAX_MARKER_TEXT_CHARS: usize = 120;

/// Tipo de marcador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerKind {
    Todo,
    Fixme,
    Hack,
}

/// Marcador encontrado en un comentario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marker {
    /// Número de línea, desde 1.
    pub line: u32,
    pub kind: MarkerKind,
    /// Texto del comentario, recortado.
    pub text: String,
}

/// Tipos de marcador presentes en el texto de un comentario, en orden de aparición.
pub(crate) fn marker_kinds(comment: &str) -> Vec<MarkerKind> {
    comment
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter_map(|word| {
            if word.eq_ignore_ascii_case("TODO") {
                Some(MarkerKind::Todo)
            } else if word.eq_ignore_ascii_case("FIXME") {
                Some(MarkerKind::Fixme)
            } else if word.eq_ignore_ascii_case("HACK") {
                Some(MarkerKind::Hack)
            } else {
                None
            }
        })
        .collect()
}

/// Texto de un comentario listo para guardar: sin espacios sobrantes y recortado.
pub(crate) fn marker_text(comment: &str) -> String {
    comment.trim().chars().take(MAX_MARKER_TEXT_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_03_finds_whole_word_markers_ignoring_case() {
        assert_eq!(marker_kinds(" TODO: revisar"), vec![MarkerKind::Todo]);
        assert_eq!(marker_kinds("todo fix"), vec![MarkerKind::Todo]);
        assert_eq!(marker_kinds("FixMe(miguel): x"), vec![MarkerKind::Fixme]);
        assert_eq!(marker_kinds("HACK!"), vec![MarkerKind::Hack]);
        assert_eq!(
            marker_kinds("TODO y FIXME y HACK"),
            vec![MarkerKind::Todo, MarkerKind::Fixme, MarkerKind::Hack]
        );
    }

    #[test]
    fn req_03_ignores_markers_that_are_part_of_another_word() {
        for text in [
            "TODOS",
            "todolist",
            "mastodon",
            "TODO_LATER",
            "hacker",
            "unfixme",
            "",
        ] {
            assert!(marker_kinds(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn req_03_marker_text_is_trimmed_and_limited() {
        assert_eq!(marker_text("   TODO: a   "), "TODO: a");
        let long = format!("TODO {}", "x".repeat(500));
        assert_eq!(marker_text(&long).chars().count(), MAX_MARKER_TEXT_CHARS);
        assert_eq!(
            marker_text(&"é".repeat(500)).chars().count(),
            MAX_MARKER_TEXT_CHARS
        );
    }
}
