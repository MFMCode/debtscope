//! Lectura de un archivo con límites: tamaño máximo, binarios y UTF-8.
//!
//! Ningún problema con un archivo detiene el análisis: se devuelve como
//! omitido con su motivo.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use debtscope_core::{
    DepError, DepErrorReason, FileOutcome, LanguageKind, LanguageSpec, SecretFinding, SkipReason,
    SkippedFile, analyze_text, detect_language, is_example_path, is_excluded_path,
    is_generated_text, is_test_path, is_vendored_path,
};
use debtscope_deps::{FileKind, MAX_MANIFEST_BYTES, ParsedFile, classify, parse};
use debtscope_secrets::scan_text;
use debtscope_structure::{Limits, analyze};
use ignore::gitignore::Gitignore;

/// Bytes iniciales que se examinan para decidir si un archivo es binario.
pub const BINARY_SNIFF_BYTES: usize = 8192;

/// Lo que sale de un archivo: su resultado para el conteo y, si es un manifiesto o un
/// lockfile de dependencias, lo que se ha leído de él o por qué no se pudo; y, si se
/// pidió y el archivo se examinó, sus secretos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileScan {
    pub outcome: FileOutcome,
    pub manifest: Option<Result<ParsedFile, DepError>>,
    pub secrets: Option<FileSecrets>,
}

/// Los secretos de un archivo examinado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileSecrets {
    pub findings: Vec<SecretFinding>,
    /// Hallazgos ocultados por una supresión o por `.debtscope-ignore`.
    pub suppressed: u64,
}

/// Cómo se buscan los secretos.
#[derive(Debug, Clone, Copy)]
pub struct SecretConfig<'a> {
    /// Si también se examinan los archivos de pruebas.
    pub include_tests: bool,
    /// Las rutas de `.debtscope-ignore`: sus hallazgos se cuentan como suprimidos.
    pub ignore: &'a Gitignore,
}

/// Procesa el archivo `relative` (con `/` como separador) dentro de `root` y devuelve
/// solo su resultado para el conteo.
///
/// Los archivos de un lenguaje no reconocido no se cuentan ni se analizan; un manifiesto
/// sí se abre para sus dependencias (véase [`process_file_full`]).
pub fn process_file(root: &Path, relative: &str, max_file_size: u64) -> FileOutcome {
    process_file_full(root, relative, max_file_size).outcome
}

/// Como [`process_file`], y además lee los manifiestos y lockfiles de dependencias.
///
/// Un manifiesto se lee aunque su lenguaje no se reconozca (`requirements.txt`) y hasta
/// [`MAX_MANIFEST_BYTES`], más allá de `max_file_size`: un archivo demasiado grande para
/// contar sus líneas sigue siendo un manifiesto. Los de carpetas vendorizadas o de
/// compilación (`node_modules/`, `vendor/`, `target/`…) no son del proyecto y no se leen.
/// El archivo se lee una sola vez.
pub fn process_file_full(root: &Path, relative: &str, max_file_size: u64) -> FileScan {
    read_file(root, relative, max_file_size, true, None)
}

/// Como [`process_file_full`], y además busca secretos en el mismo archivo, leído una sola
/// vez, sea cual sea su extensión.
pub fn process_file_with_secrets(
    root: &Path,
    relative: &str,
    max_file_size: u64,
    secrets: &SecretConfig<'_>,
) -> FileScan {
    read_file(root, relative, max_file_size, true, Some(secrets))
}

/// Solo los secretos de un archivo que no cuenta para los totales (un archivo oculto sin
/// `--hidden`): ni se cuenta ni se lee como manifiesto. `None` si no se examinó.
pub fn scan_secrets_only(
    root: &Path,
    relative: &str,
    max_file_size: u64,
    secrets: &SecretConfig<'_>,
) -> Option<FileSecrets> {
    read_file(root, relative, max_file_size, false, Some(secrets)).secrets
}

/// Si la ruta se examina en busca de secretos: no es un lockfile ni de una carpeta
/// vendorizada, ni una plantilla (`.env.example`), ni de pruebas salvo que se pidan. Se
/// decide solo con la ruta, antes de abrir el archivo.
fn wants_secrets(relative: &str, config: &SecretConfig<'_>) -> bool {
    !is_excluded_path(relative)
        && !is_example_path(relative)
        && (config.include_tests || !is_test_path(relative))
}

fn read_file(
    root: &Path,
    relative: &str,
    max_file_size: u64,
    counted: bool,
    secrets: Option<&SecretConfig<'_>>,
) -> FileScan {
    let spec = detect_language(relative).filter(|_| counted);
    let kind = classify(relative).filter(|_| counted && !is_vendored_path(relative));
    let secrets = secrets.filter(|config| wants_secrets(relative, config));
    let nothing = || FileScan {
        outcome: FileOutcome::Unrecognized,
        manifest: None,
        secrets: None,
    };
    if spec.is_none() && kind.is_none() && secrets.is_none() {
        return nothing();
    }
    let skip = |reason| {
        FileOutcome::Skipped(SkippedFile {
            path: relative.to_string(),
            reason,
        })
    };
    let failure = |reason| FileScan {
        outcome: if spec.is_some() {
            skip(reason)
        } else {
            FileOutcome::Unrecognized
        },
        manifest: kind.map(|_| {
            Err(DepError {
                path: relative.to_string(),
                reason: DepErrorReason::Unreadable,
                detail: None,
            })
        }),
        secrets: None,
    };

    let Ok(mut file) = File::open(root.join(relative)) else {
        return failure(SkipReason::Unreadable);
    };
    let limit = if kind.is_some() {
        max_file_size.max(MAX_MANIFEST_BYTES as u64)
    } else {
        max_file_size
    };
    // Se lee un byte más que el límite para distinguir un archivo justo en el
    // límite de uno demasiado grande, sin cargar nunca más de lo permitido.
    let mut remaining = limit.saturating_add(1);
    let mut bytes = Vec::new();
    if spec.is_none() && kind.is_none() {
        // Solo se mira por los secretos: un binario se descarta con sus primeros bytes, sin
        // leer el resto (imágenes, ejecutables).
        let head = remaining.min(BINARY_SNIFF_BYTES as u64);
        if (&mut file).take(head).read_to_end(&mut bytes).is_err() {
            return failure(SkipReason::Unreadable);
        }
        if bytes.contains(&0) {
            return nothing();
        }
        remaining -= bytes.len() as u64;
    }
    if (&mut file).take(remaining).read_to_end(&mut bytes).is_err() {
        return failure(SkipReason::Unreadable);
    }
    let manifest = kind.map(|kind| read_manifest(relative, kind, &bytes));
    let found = secrets.and_then(|config| find_secrets(relative, &bytes, max_file_size, config));
    let outcome = match spec {
        Some(spec) => count(relative, spec, &bytes, max_file_size),
        None => FileOutcome::Unrecognized,
    };
    FileScan {
        outcome,
        manifest,
        secrets: found,
    }
}

/// Los secretos de un archivo de texto dentro del límite de tamaño. Los binarios, el texto
/// que no es UTF-8 y los archivos que se declaran generados no se examinan.
fn find_secrets(
    relative: &str,
    bytes: &[u8],
    max_file_size: u64,
    config: &SecretConfig<'_>,
) -> Option<FileSecrets> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_file_size
        || bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0)
    {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    if is_generated_text(text) {
        return None;
    }
    let found = scan_text(relative, text);
    let ignored = config
        .ignore
        .matched_path_or_any_parents(relative, false)
        .is_ignore();
    Some(if ignored {
        FileSecrets {
            findings: Vec::new(),
            suppressed: found.suppressed + found.findings.len() as u64,
        }
    } else {
        FileSecrets {
            findings: found.findings,
            suppressed: found.suppressed,
        }
    })
}

/// Lee un manifiesto. Un archivo que no es texto (binario o sin UTF-8 válido) está
/// mal formado.
fn read_manifest(relative: &str, kind: FileKind, bytes: &[u8]) -> Result<ParsedFile, DepError> {
    let error = |reason| DepError {
        path: relative.to_string(),
        reason,
        detail: None,
    };
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(error(DepErrorReason::TooLarge));
    }
    if bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0) {
        return Err(error(DepErrorReason::Malformed));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| error(DepErrorReason::Malformed))?;
    match parse(kind, text) {
        Ok(parsed) => Ok(ParsedFile {
            path: relative.to_string(),
            kind,
            parsed,
        }),
        Err(failure) => Err(failure.into_dep_error(relative)),
    }
}

/// El resultado para el conteo de líneas de un archivo de lenguaje reconocido.
fn count(relative: &str, spec: &LanguageSpec, bytes: &[u8], max_file_size: u64) -> FileOutcome {
    let skip = |reason| {
        FileOutcome::Skipped(SkippedFile {
            path: relative.to_string(),
            reason,
        })
    };
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_file_size {
        return skip(SkipReason::TooLarge);
    }
    if bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0) {
        return skip(SkipReason::Binary);
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return skip(SkipReason::NotUtf8);
    };

    let structure =
        (spec.kind == LanguageKind::Code).then(|| analyze(relative, text, &Limits::default()));

    FileOutcome::Analyzed {
        path: relative.to_string(),
        language: spec.name.to_string(),
        analysis: analyze_text(text, spec),
        generated: is_generated_text(text),
        structure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::{ApproxReason, LineCounts, SkipReason, SkippedFile, Structure};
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

    fn structure_of(outcome: &FileOutcome) -> &Option<Structure> {
        match outcome {
            FileOutcome::Analyzed { structure, .. } => structure,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    #[cfg(feature = "rust")]
    fn req_11_code_files_carry_their_structural_complexity() {
        let dir = TempDir::new().unwrap();
        let outcome = process(&dir, "src/lib.rs", b"fn a(c: bool) { if c { } }\n");
        let Some(Structure::Parsed(structure)) = structure_of(&outcome) else {
            panic!("{outcome:?}");
        };
        assert_eq!((structure.value, structure.functions), (1, 1));
        assert!(!structure.partial);
    }

    #[test]
    fn req_11_data_files_have_no_complexity() {
        let dir = TempDir::new().unwrap();
        for (name, content) in [
            ("datos.json", &b"{\"a\": 1}\n"[..]),
            ("README.md", b"# Titulo\n"),
            ("config.yaml", b"a: 1\n"),
            ("Cargo.toml", b"[package]\n"),
        ] {
            assert_eq!(structure_of(&process(&dir, name, content)), &None, "{name}");
        }
    }

    #[test]
    fn req_11_code_without_a_grammar_is_unavailable_with_its_reason() {
        let dir = TempDir::new().unwrap();
        for (name, content) in [
            ("run.sh", &b"if true; then echo a; fi\n"[..]),
            ("style.css", b"a { color: red }\n"),
            ("index.html", b"<p>hola</p>\n"),
            ("Dockerfile", b"FROM scratch\n"),
            ("Makefile", b"all:\n\techo a\n"),
        ] {
            assert_eq!(
                structure_of(&process(&dir, name, content)),
                &Some(Structure::Unavailable(ApproxReason::NoGrammar)),
                "{name}"
            );
        }
    }

    #[test]
    #[cfg(not(feature = "python"))]
    fn req_10_a_disabled_grammar_is_reported_as_such_for_its_files_only() {
        let dir = TempDir::new().unwrap();
        assert_eq!(
            structure_of(&process(&dir, "a.py", b"if x:\n    pass\n")),
            &Some(Structure::Unavailable(ApproxReason::FeatureDisabled))
        );
        // El shell no tiene gramática en ningún caso: no es un «desactivada».
        assert_eq!(
            structure_of(&process(&dir, "a.sh", b"echo a\n")),
            &Some(Structure::Unavailable(ApproxReason::NoGrammar))
        );
    }

    #[test]
    #[cfg(all(feature = "rust", not(feature = "python")))]
    fn req_10_disabling_one_grammar_does_not_affect_the_others() {
        let dir = TempDir::new().unwrap();
        let outcome = process(&dir, "a.rs", b"fn a(c: bool) { if c { } }\n");
        assert!(matches!(structure_of(&outcome), Some(Structure::Parsed(_))));
    }

    #[test]
    #[cfg(not(feature = "rust"))]
    fn req_10_without_the_rust_feature_rust_files_are_feature_disabled() {
        let dir = TempDir::new().unwrap();
        assert_eq!(
            structure_of(&process(&dir, "a.rs", b"fn a() {}\n")),
            &Some(Structure::Unavailable(ApproxReason::FeatureDisabled))
        );
    }

    #[test]
    fn req_18_files_that_are_not_read_never_reach_the_engine() {
        let dir = TempDir::new().unwrap();
        for outcome in [
            process(&dir, "bin.rs", b"fn a() {}\0"),
            process(&dir, "latin1.rs", &[b'a', 0xff]),
            process(&dir, "big.rs", "a".repeat(LIMIT as usize + 1).as_bytes()),
        ] {
            assert!(matches!(outcome, FileOutcome::Skipped(_)), "{outcome:?}");
        }
    }
}
