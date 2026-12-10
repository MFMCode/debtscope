//! Tabla de lenguajes: datos que describen la sintaxis de comentarios y cadenas
//! de cada lenguaje. Añadir un lenguaje es añadir una fila; el contador no
//! contiene condiciones por lenguaje.

/// Comentario de bloque, por ejemplo `/* ... */`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockComment {
    pub start: &'static str,
    pub end: &'static str,
    /// Si el lenguaje admite bloques anidados (Rust).
    pub nested: bool,
}

/// Delimitador de cadena de texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringDelimiter {
    pub open: &'static str,
    pub close: &'static str,
    /// Si `\` escapa el carácter siguiente.
    pub escapes: bool,
    /// Si la cadena puede continuar en la línea siguiente. Si es `false`, un
    /// salto de línea la termina.
    pub multiline: bool,
}

/// Si el lenguaje describe lógica (`Code`) o datos y prosa (`Data`). Los datos no
/// entran en el ranking de hotspots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageKind {
    Code,
    Data,
}

/// Descripción de un lenguaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageSpec {
    pub name: &'static str,
    pub kind: LanguageKind,
    pub extensions: &'static [&'static str],
    pub file_names: &'static [&'static str],
    pub line_comments: &'static [&'static str],
    pub block_comments: &'static [BlockComment],
    pub strings: &'static [StringDelimiter],
    /// Cadenas raw con almohadillas, como `r#"..."#` en Rust.
    pub raw_hash_strings: bool,
    /// Literales de carácter con comillas simples (`'"'`) que no deben
    /// confundirse con lifetimes, como en Rust.
    pub char_literals: bool,
    /// Si todo el texto no vacío es documentación (Markdown).
    pub text_is_comment: bool,
    /// Elementos cuyo contenido es código y no se analiza como marcado
    /// (`script` y `style` en HTML). Se comparan sin distinguir mayúsculas.
    pub raw_text_elements: &'static [&'static str],
}

const SLASH_COMMENTS: &[&str] = &["//"];
const HASH_COMMENT: &[&str] = &["#"];
const C_BLOCK: BlockComment = BlockComment {
    start: "/*",
    end: "*/",
    nested: false,
};

const fn quote(delimiter: &'static str, multiline: bool) -> StringDelimiter {
    StringDelimiter {
        open: delimiter,
        close: delimiter,
        escapes: true,
        multiline,
    }
}

/// Cadena literal: la barra invertida no escapa.
const fn literal(delimiter: &'static str, multiline: bool) -> StringDelimiter {
    StringDelimiter {
        escapes: false,
        ..quote(delimiter, multiline)
    }
}

const fn base(name: &'static str) -> LanguageSpec {
    LanguageSpec {
        name,
        kind: LanguageKind::Code,
        extensions: &[],
        file_names: &[],
        line_comments: &[],
        block_comments: &[],
        strings: &[],
        raw_hash_strings: false,
        char_literals: false,
        text_is_comment: false,
        raw_text_elements: &[],
    }
}

/// Lenguajes soportados.
pub static LANGUAGES: &[LanguageSpec] = &[
    LanguageSpec {
        extensions: &["rs"],
        line_comments: SLASH_COMMENTS,
        block_comments: &[BlockComment {
            nested: true,
            ..C_BLOCK
        }],
        strings: &[quote("\"", true)],
        raw_hash_strings: true,
        char_literals: true,
        ..base("Rust")
    },
    LanguageSpec {
        extensions: &["ts", "tsx", "mts", "cts"],
        line_comments: SLASH_COMMENTS,
        block_comments: &[C_BLOCK],
        strings: &[quote("`", true), quote("\"", false), quote("'", false)],
        ..base("TypeScript")
    },
    LanguageSpec {
        extensions: &["js", "jsx", "mjs", "cjs"],
        line_comments: SLASH_COMMENTS,
        block_comments: &[C_BLOCK],
        strings: &[quote("`", true), quote("\"", false), quote("'", false)],
        ..base("JavaScript")
    },
    LanguageSpec {
        extensions: &["java"],
        line_comments: SLASH_COMMENTS,
        block_comments: &[C_BLOCK],
        strings: &[quote("\"\"\"", true), quote("\"", false), quote("'", false)],
        ..base("Java")
    },
    LanguageSpec {
        extensions: &["kt", "kts"],
        line_comments: SLASH_COMMENTS,
        // Kotlin anida los comentarios de bloque.
        block_comments: &[BlockComment {
            nested: true,
            ..C_BLOCK
        }],
        strings: &[quote("\"\"\"", true), quote("\"", false), quote("'", false)],
        ..base("Kotlin")
    },
    LanguageSpec {
        extensions: &["swift"],
        line_comments: SLASH_COMMENTS,
        // Swift anida los comentarios de bloque.
        block_comments: &[BlockComment {
            nested: true,
            ..C_BLOCK
        }],
        strings: &[quote("\"\"\"", true), quote("\"", false)],
        ..base("Swift")
    },
    LanguageSpec {
        extensions: &["py", "pyi"],
        line_comments: HASH_COMMENT,
        strings: &[
            quote("\"\"\"", true),
            quote("'''", true),
            quote("\"", false),
            quote("'", false),
        ],
        ..base("Python")
    },
    LanguageSpec {
        extensions: &["sh", "bash", "zsh"],
        line_comments: HASH_COMMENT,
        strings: &[quote("\"", true), quote("'", true)],
        ..base("Shell")
    },
    LanguageSpec {
        file_names: &["Dockerfile"],
        line_comments: HASH_COMMENT,
        strings: &[quote("\"", true), quote("'", true)],
        ..base("Dockerfile")
    },
    LanguageSpec {
        extensions: &["mk"],
        file_names: &["Makefile", "makefile", "GNUmakefile"],
        line_comments: HASH_COMMENT,
        strings: &[quote("\"", true), quote("'", true)],
        ..base("Makefile")
    },
    LanguageSpec {
        extensions: &["yml", "yaml"],
        line_comments: HASH_COMMENT,
        kind: LanguageKind::Data,
        ..base("YAML")
    },
    LanguageSpec {
        extensions: &["toml"],
        line_comments: HASH_COMMENT,
        strings: &[
            quote("\"\"\"", true),
            literal("'''", true),
            quote("\"", false),
            literal("'", false),
        ],
        kind: LanguageKind::Data,
        ..base("TOML")
    },
    LanguageSpec {
        extensions: &["json"],
        kind: LanguageKind::Data,
        ..base("JSON")
    },
    LanguageSpec {
        extensions: &["html", "htm"],
        block_comments: &[BlockComment {
            start: "<!--",
            end: "-->",
            nested: false,
        }],
        raw_text_elements: &["script", "style"],
        ..base("HTML")
    },
    LanguageSpec {
        extensions: &["css"],
        block_comments: &[C_BLOCK],
        strings: &[quote("\"", false), quote("'", false)],
        ..base("CSS")
    },
    LanguageSpec {
        extensions: &["md", "markdown"],
        text_is_comment: true,
        kind: LanguageKind::Data,
        ..base("Markdown")
    },
];

/// Devuelve el lenguaje de un archivo según su nombre o su extensión.
///
/// `relative_path` puede incluir carpetas separadas por `/` o `\`. El nombre
/// de archivo se compara tal cual; la extensión, sin distinguir mayúsculas.
pub fn detect_language(relative_path: &str) -> Option<&'static LanguageSpec> {
    let file_name = relative_path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(relative_path);
    if let Some(spec) = LANGUAGES
        .iter()
        .find(|spec| spec.file_names.contains(&file_name))
    {
        return Some(spec);
    }
    let (stem, extension) = file_name.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    LANGUAGES.iter().find(|spec| {
        spec.extensions
            .iter()
            .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

/// Tipo del lenguaje con ese nombre, si existe en la tabla.
pub fn language_kind(name: &str) -> Option<LanguageKind> {
    LANGUAGES
        .iter()
        .find(|spec| spec.name == name)
        .map(|spec| spec.kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn name_of(path: &str) -> Option<&'static str> {
        detect_language(path).map(|spec| spec.name)
    }

    #[test]
    fn req_02_detects_language_by_extension_and_file_name() {
        assert_eq!(name_of("a.rs"), Some("Rust"));
        assert_eq!(name_of("src/lib.rs"), Some("Rust"));
        assert_eq!(name_of("x/y/main.ts"), Some("TypeScript"));
        assert_eq!(name_of("app.jsx"), Some("JavaScript"));
        assert_eq!(name_of("Main.java"), Some("Java"));
        assert_eq!(name_of("Main.kt"), Some("Kotlin"));
        assert_eq!(name_of("App.swift"), Some("Swift"));
        assert_eq!(name_of("build.gradle.kts"), Some("Kotlin"));
        assert_eq!(name_of("script.py"), Some("Python"));
        assert_eq!(name_of("build.sh"), Some("Shell"));
        assert_eq!(name_of("README.md"), Some("Markdown"));
        assert_eq!(name_of("ci.yml"), Some("YAML"));
        assert_eq!(name_of("Cargo.toml"), Some("TOML"));
        assert_eq!(name_of("package.json"), Some("JSON"));
        assert_eq!(name_of("index.html"), Some("HTML"));
        assert_eq!(name_of("style.css"), Some("CSS"));
        assert_eq!(name_of("Dockerfile"), Some("Dockerfile"));
        assert_eq!(name_of("docker/Dockerfile"), Some("Dockerfile"));
        assert_eq!(name_of("Makefile"), Some("Makefile"));
        assert_eq!(name_of("rules.mk"), Some("Makefile"));
    }

    #[test]
    fn req_02_extension_matching_ignores_case_but_unknown_files_have_no_language() {
        assert_eq!(name_of("A.RS"), Some("Rust"));
        assert_eq!(name_of("datos.xyz"), None);
        assert_eq!(name_of("LICENSE"), None);
        assert_eq!(name_of("archivo."), None);
        assert_eq!(name_of(".gitignore"), None);
        assert_eq!(name_of(""), None);
    }

    #[test]
    fn req_02_file_name_wins_over_extension_and_windows_separators_work() {
        assert_eq!(name_of("dir\\Dockerfile"), Some("Dockerfile"));
        assert_eq!(name_of("dir\\main.rs"), Some("Rust"));
        assert_eq!(name_of("dir.rs/Makefile"), Some("Makefile"));
    }

    #[test]
    fn language_table_has_unique_names_extensions_and_file_names() {
        let mut names = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for spec in LANGUAGES {
            assert!(names.insert(spec.name), "nombre repetido: {}", spec.name);
            for ext in spec.extensions {
                assert_eq!(*ext, ext.to_ascii_lowercase(), "extensión en minúsculas");
                assert!(
                    keys.insert(format!("ext:{ext}")),
                    "extensión repetida: {ext}"
                );
            }
            for file_name in spec.file_names {
                assert!(
                    keys.insert(format!("name:{file_name}")),
                    "nombre repetido: {file_name}"
                );
            }
        }
    }

    #[test]
    fn language_table_only_declares_consistent_syntax() {
        for spec in LANGUAGES {
            for block in spec.block_comments {
                assert!(
                    !block.start.is_empty() && !block.end.is_empty(),
                    "{}",
                    spec.name
                );
            }
            for delimiter in spec.strings {
                assert!(
                    !delimiter.open.is_empty() && !delimiter.close.is_empty(),
                    "{}",
                    spec.name
                );
            }
            if spec.text_is_comment {
                assert!(spec.line_comments.is_empty() && spec.block_comments.is_empty());
            }
        }
    }

    #[test]
    fn req_11_only_markdown_json_yaml_and_toml_are_data() {
        let data: BTreeSet<&str> = LANGUAGES
            .iter()
            .filter(|spec| spec.kind == LanguageKind::Data)
            .map(|spec| spec.name)
            .collect();
        assert_eq!(data, BTreeSet::from(["JSON", "Markdown", "TOML", "YAML"]));
        assert_eq!(language_kind("Shell"), Some(LanguageKind::Code));
        assert_eq!(language_kind("HTML"), Some(LanguageKind::Code));
        assert_eq!(language_kind("Markdown"), Some(LanguageKind::Data));
        assert_eq!(language_kind("Klingon"), None);
    }
}
