//! Lectura de un archivo con límites: tamaño máximo, binarios y UTF-8.
//!
//! Ningún problema con un archivo detiene el análisis: se devuelve como
//! omitido con su motivo.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use debtscope_core::{
    FileOutcome, SkipReason, SkippedFile, analyze_text, detect_language, is_generated_text,
};

/// Bytes iniciales que se examinan para decidir si un archivo es binario.
pub const BINARY_SNIFF_BYTES: usize = 8192;

/// Procesa el archivo `relative` (con `/` como separador) dentro de `root`.
///
/// Los archivos de un lenguaje no reconocido no se abren.
pub fn process_file(root: &Path, relative: &str, max_file_size: u64) -> FileOutcome {
    let Some(spec) = detect_language(relative) else {
        return FileOutcome::Unrecognized;
    };
    let skip = |reason| {
        FileOutcome::Skipped(SkippedFile {
            path: relative.to_string(),
            reason,
        })
    };

    let Ok(file) = File::open(root.join(relative)) else {
        return skip(SkipReason::Unreadable);
    };
    // Se lee un byte más que el límite para distinguir un archivo justo en el
    // límite de uno demasiado grande, sin cargar nunca más de lo permitido.
    let mut bytes = Vec::new();
    if file
        .take(max_file_size.saturating_add(1))
        .read_to_end(&mut bytes)
        .is_err()
    {
        return skip(SkipReason::Unreadable);
    }
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_file_size {
        return skip(SkipReason::TooLarge);
    }
    if bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0) {
        return skip(SkipReason::Binary);
    }
    let Ok(text) = String::from_utf8(bytes) else {
        return skip(SkipReason::NotUtf8);
    };

    FileOutcome::Analyzed {
        path: relative.to_string(),
        language: spec.name.to_string(),
        analysis: analyze_text(&text, spec),
        generated: is_generated_text(&text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::{LineCounts, SkipReason, SkippedFile};
    use std::fs;
    use tempfile::TempDir;

    const LIMIT: u64 = 1024;

    fn process(dir: &TempDir, relative: &str, content: &[u8]) -> FileOutcome {
        let path = dir.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
        process_file(dir.path(), relative, LIMIT)
    }

    fn skipped(path: &str, reason: SkipReason) -> FileOutcome {
        FileOutcome::Skipped(SkippedFile {
            path: path.to_string(),
            reason,
        })
    }

    fn counts_of(outcome: &FileOutcome) -> (u64, u64, u64) {
        match outcome {
            FileOutcome::Analyzed { analysis, .. } => {
                let LineCounts {
                    code,
                    comments,
                    blank,
                } = analysis.counts;
                (code, comments, blank)
            }
            other => panic!("se esperaba un archivo analizado: {other:?}"),
        }
    }

    #[test]
    fn req_02_analyzes_a_recognized_file_and_keeps_its_relative_path() {
        let dir = TempDir::new().unwrap();
        let outcome = process(&dir, "src/lib.rs", b"fn a() {}\n// c\n");
        let FileOutcome::Analyzed { path, language, .. } = &outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!((path.as_str(), language.as_str()), ("src/lib.rs", "Rust"));
        assert_eq!(counts_of(&outcome), (1, 1, 0));
    }

    #[test]
    fn req_01_unrecognized_files_are_not_read() {
        let dir = TempDir::new().unwrap();
        assert_eq!(process(&dir, "datos.xyz", b"x"), FileOutcome::Unrecognized);
        assert_eq!(
            process_file(dir.path(), "no-existe.xyz", LIMIT),
            FileOutcome::Unrecognized
        );
    }

    #[test]
    fn req_01_files_at_the_limit_are_analyzed_and_larger_ones_are_skipped() {
        let dir = TempDir::new().unwrap();
        let at_limit = "a".repeat(LIMIT as usize);
        assert_eq!(
            counts_of(&process(&dir, "justo.rs", at_limit.as_bytes())),
            (1, 0, 0)
        );
        let over = "a".repeat(LIMIT as usize + 1);
        assert_eq!(
            process(&dir, "grande.rs", over.as_bytes()),
            skipped("grande.rs", SkipReason::TooLarge)
        );
    }

    #[test]
    fn req_18_binary_files_are_skipped_but_only_the_first_bytes_are_inspected() {
        let dir = TempDir::new().unwrap();
        assert_eq!(
            process(&dir, "bin.rs", b"fn a() {}\0\0"),
            skipped("bin.rs", SkipReason::Binary)
        );

        let mut late_nul = vec![b'a'; BINARY_SNIFF_BYTES];
        late_nul.push(0);
        let outcome = process_file_with_limit(&dir, "tarde.rs", &late_nul, 1 << 20);
        assert_eq!(counts_of(&outcome), (1, 0, 0));
    }

    fn process_file_with_limit(
        dir: &TempDir,
        relative: &str,
        content: &[u8],
        limit: u64,
    ) -> FileOutcome {
        fs::write(dir.path().join(relative), content).unwrap();
        process_file(dir.path(), relative, limit)
    }

    #[test]
    fn req_18_files_that_are_not_utf8_are_skipped_and_a_bom_is_accepted() {
        let dir = TempDir::new().unwrap();
        assert_eq!(
            process(&dir, "latin1.rs", &[b'a', 0xff, 0xfe]),
            skipped("latin1.rs", SkipReason::NotUtf8)
        );
        assert_eq!(
            counts_of(&process(&dir, "bom.rs", "\u{feff}fn a() {}\n".as_bytes())),
            (1, 0, 0)
        );
    }

    #[test]
    fn req_18_unreadable_or_missing_files_are_skipped() {
        let dir = TempDir::new().unwrap();
        assert_eq!(
            process_file(dir.path(), "falta.rs", LIMIT),
            skipped("falta.rs", SkipReason::Unreadable)
        );
        fs::create_dir(dir.path().join("carpeta.rs")).unwrap();
        assert_eq!(
            process_file(dir.path(), "carpeta.rs", LIMIT),
            skipped("carpeta.rs", SkipReason::Unreadable)
        );
    }

    #[test]
    fn req_07_generated_files_are_flagged_by_their_header_but_still_counted() {
        let dir = TempDir::new().unwrap();
        let flag = |outcome: &FileOutcome| match outcome {
            FileOutcome::Analyzed { generated, .. } => *generated,
            other => panic!("{other:?}"),
        };
        let generated = process(
            &dir,
            "gen.rs",
            b"// Code generated by x. DO NOT EDIT.\nfn a() {}\n",
        );
        assert!(flag(&generated));
        assert_eq!(counts_of(&generated), (1, 1, 0));
        assert!(!flag(&process(&dir, "plain.rs", b"fn a() {}\n")));
    }

    #[test]
    fn req_01_an_empty_file_is_analyzed_with_zero_lines() {
        let dir = TempDir::new().unwrap();
        assert_eq!(counts_of(&process(&dir, "vacio.rs", b"")), (0, 0, 0));
    }

    #[cfg(unix)]
    #[test]
    fn req_18_a_file_without_read_permission_is_skipped_but_an_unrecognized_one_is_not_even_opened()
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        for name in ["cerrado.rs", "cerrado.xyz"] {
            let path = dir.path().join(name);
            fs::write(&path, "x").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        }
        let readable_anyway = fs::read(dir.path().join("cerrado.rs")).is_ok();
        let known = process_file(dir.path(), "cerrado.rs", LIMIT);
        let unknown = process_file(dir.path(), "cerrado.xyz", LIMIT);
        if readable_anyway {
            return;
        }
        assert_eq!(known, skipped("cerrado.rs", SkipReason::Unreadable));
        assert_eq!(unknown, FileOutcome::Unrecognized);
    }
}
