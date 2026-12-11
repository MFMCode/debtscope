//! Valores de relleno: un valor que se ve a simple vista que no es un secreto real.

/// Texto que, en cualquier combinación de mayúsculas y minúsculas, delata un relleno.
const MARKERS: &[&str] = &[
    "changeme",
    "change_me",
    "example",
    "dummy",
    "placeholder",
    "your_",
    "xxxx",
    "****",
    "...",
];

/// Si `value` es un valor evidente de relleno: contiene `changeme`, `change_me`,
/// `example`, `dummy`, `placeholder`, `your_`, `xxxx`, `****`, `...` o `<…>`, o es un solo
/// carácter repetido.
pub fn is_placeholder(value: &str) -> bool {
    let lowercase = value.to_lowercase();
    if MARKERS.iter().any(|marker| lowercase.contains(marker)) {
        return true;
    }
    if let (Some(open), Some(close)) = (value.find('<'), value.rfind('>'))
        && open < close
    {
        return true;
    }
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|first| value.chars().count() > 1 && chars.all(|c| c == first))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_15_the_markers_of_the_spec_are_placeholders_in_any_case() {
        for value in [
            "changeme",
            "CHANGEME123",
            "please_change_me_now",
            "AKIAIOSFODNN7EXAMPLE",
            "Example",
            "dummy-token",
            "PLACEHOLDER",
            "your_api_key",
            "abcxxxxdef",
            "ab****cd",
            "token...",
            "<token>",
            "a<b>c",
        ] {
            assert!(is_placeholder(value), "{value}");
        }
    }

    #[test]
    fn req_15_a_single_repeated_character_is_a_placeholder() {
        for value in ["aaaaaaaa", "00", "ZZZZZZZZZZZZ", "éé"] {
            assert!(is_placeholder(value), "{value}");
        }
    }

    #[test]
    fn req_15_ordinary_values_are_not_placeholders() {
        for value in [
            "",
            "a",
            "aB3dE5gH7jK9",
            "xxy",
            "your-key",
            "yourkey",
            "ab**cd",
            "a.b.c",
            ".,",
            "a>b<c",
            "<only open",
            "only close>",
            "exampl",
            "chang_me",
            "aab",
        ] {
            assert!(!is_placeholder(value), "{value:?}");
        }
    }
}
