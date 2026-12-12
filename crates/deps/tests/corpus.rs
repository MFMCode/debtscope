//! Corpus de manifiestos y lockfiles reales (formatos y versiones), y su comportamiento
//! ante archivos dañados: nunca un pánico y nunca un fragmento del archivo en un error.

use std::fs;
use std::path::{Path, PathBuf};

use debtscope_core::{DepKind, DependencyReport};
use debtscope_deps::{Parsed, ParsedFile, assemble::assemble, classify, parse};

/// Una credencial sintética repartida por el corpus. No puede salir en ningún resultado.
const SENTINEL: &str = "SENTINELTOKEN123";

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

/// `(ruta relativa al corpus, texto)` de cada archivo, ordenados.
fn corpus() -> Vec<(String, String)> {
    let mut files = Vec::new();
    for case in fs::read_dir(corpus_dir()).unwrap() {
        let case = case.unwrap().path();
        for entry in fs::read_dir(&case).unwrap() {
            let path = entry.unwrap().path();
            // Un editor puede crear carpetas de caché (`.gradle`) junto a los archivos.
            if !path.is_file() {
                continue;
            }
            let relative = format!(
                "{}/{}",
                case.file_name().unwrap().to_string_lossy(),
                path.file_name().unwrap().to_string_lossy()
            );
            files.push((relative, fs::read_to_string(&path).unwrap()));
        }
    }
    files.sort();
    files
}

fn read(path: &str, text: &str) -> Parsed {
    let kind = classify(path).unwrap_or_else(|| panic!("{path} no se reconoce"));
    parse(kind, text).unwrap_or_else(|e| panic!("{path}: {e:?}"))
}

fn declared(path: &str) -> Vec<(String, DepKind)> {
    let text = corpus().into_iter().find(|(p, _)| p == path).unwrap().1;
    match read(path, &text) {
        Parsed::Manifest(manifest) => manifest
            .declared
            .into_iter()
            .map(|d| (d.name, d.kind))
            .collect(),
        Parsed::Lock(_) => panic!("{path} es un lockfile"),
    }
}

fn locked(path: &str) -> Vec<(String, String)> {
    let text = corpus().into_iter().find(|(p, _)| p == path).unwrap().1;
    match read(path, &text) {
        Parsed::Lock(lock) => lock
            .packages
            .into_iter()
            .map(|p| (p.name, p.version))
            .collect(),
        Parsed::Manifest(_) => panic!("{path} es un manifiesto"),
    }
}

#[test]
fn req_13_every_corpus_file_is_recognized_and_read() {
    let files = corpus();
    assert_eq!(files.len(), 21);
    for (path, text) in &files {
        let parsed = read(path, text);
        let size = match parsed {
            Parsed::Manifest(manifest) => manifest.declared.len() + manifest.catalog.len(),
            Parsed::Lock(lock) => lock.packages.len(),
        };
        assert!(size > 0, "{path} no dio nada");
    }
}

#[test]
fn req_13_the_corpus_manifests_give_the_expected_dependencies() {
    assert_eq!(declared("cargo/Cargo.toml").len(), 10);
    assert_eq!(declared("npm-v1/package.json").len(), 3);
    assert_eq!(declared("npm-v2/package.json").len(), 3);
    assert_eq!(declared("npm-v3/package.json").len(), 3);
    assert_eq!(declared("python-requirements/requirements.txt").len(), 8);
    let pep = declared("python-pep621/pyproject.toml");
    assert_eq!(pep.len(), 9);
    assert_eq!(
        pep.iter()
            .filter(|(_, kind)| *kind == DepKind::Build)
            .count(),
        2
    );
    assert_eq!(declared("python-poetry/pyproject.toml").len(), 8);
    // Las referencias `libs.…` quedan por resolver y lo dinámico no cuenta.
    assert_eq!(declared("gradle/build.gradle.kts").len(), 8);
    for version in ["swift-v1", "swift-v2", "swift-v3"] {
        assert_eq!(declared(&format!("{version}/Package.swift")).len(), 4);
    }
}

#[test]
fn req_13_the_corpus_lockfiles_give_the_expected_packages() {
    assert_eq!(locked("cargo/Cargo.lock").len(), 7);
    // `private-git` tiene una URL por versión: no es un paquete del registro.
    assert_eq!(locked("npm-v1/package-lock.json").len(), 4);
    assert_eq!(locked("npm-v2/package-lock.json").len(), 4);
    assert_eq!(locked("npm-v3/package-lock.json").len(), 4);
    assert_eq!(locked("pnpm-v6/pnpm-lock.yaml").len(), 3);
    assert_eq!(locked("pnpm-v9/pnpm-lock.yaml").len(), 4);
    // `private-kit` está fijado a una rama, sin versión.
    assert_eq!(locked("swift-v1/Package.resolved").len(), 2);
    assert_eq!(locked("swift-v2/Package.resolved").len(), 2);
    assert_eq!(locked("swift-v3/Package.resolved").len(), 2);
}

fn assembled() -> DependencyReport {
    let files = corpus()
        .into_iter()
        .map(|(path, text)| {
            let kind = classify(&path).unwrap();
            ParsedFile {
                parsed: parse(kind, &text).unwrap(),
                path,
                kind,
            }
        })
        .collect();
    assemble(files, Vec::new())
}

#[test]
fn req_13_the_assembled_corpus_resolves_and_finds_duplicates() {
    let report = assembled();
    let by_path = |path: &str| report.manifests.iter().find(|m| m.path == path).unwrap();
    let resolved = |path: &str, name: &str| {
        by_path(path)
            .declared
            .iter()
            .find(|d| d.name == name)
            .and_then(|d| d.resolved.clone())
    };
    assert_eq!(
        resolved("cargo/Cargo.toml", "serde").as_deref(),
        Some("1.0.190")
    );
    assert_eq!(
        resolved("cargo/Cargo.toml", "syn").as_deref(),
        Some("1.0.109")
    );
    assert_eq!(
        resolved("npm-v3/package.json", "react").as_deref(),
        Some("18.2.0")
    );
    assert_eq!(
        resolved("python-requirements/requirements.txt", "flask").as_deref(),
        Some("2.3.1")
    );
    // Gradle: el catálogo resuelve `libs.…`, lo que no está en él no se inventa.
    let gradle = by_path("gradle/build.gradle.kts");
    assert!(gradle.partial && gradle.lockfile.is_none());
    let names: Vec<_> = gradle.declared.iter().map(|d| d.name.as_str()).collect();
    assert!(
        names.contains(&"com.squareup.okhttp3:okhttp")
            && names.contains(&"org.junit.jupiter:junit-jupiter")
            && names.contains(&"com.google.guava:guava")
            && !names.iter().any(|name| name.starts_with("libs.")),
        "{names:?}"
    );
    assert_eq!(
        resolved("gradle/build.gradle.kts", "com.squareup.okhttp3:okhttp").as_deref(),
        Some("4.12.0")
    );
    assert_eq!(
        resolved("gradle/build.gradle.kts", "org.slf4j:slf4j-api").as_deref(),
        Some("2.0.9")
    );
    assert!(
        !report
            .manifests
            .iter()
            .any(|m| m.path.ends_with(".toml") && m.path.starts_with("gradle/"))
    );
    // Swift: el `Package.resolved` de cada formato resuelve por identidad.
    for (version, argument_parser) in [
        ("swift-v1", "1.2.3"),
        ("swift-v2", "1.2.3"),
        ("swift-v3", "1.3.0"),
    ] {
        let manifest = format!("{version}/Package.swift");
        assert!(by_path(&manifest).partial);
        assert_eq!(
            by_path(&manifest).lockfile.as_deref(),
            Some(format!("{version}/Package.resolved").as_str())
        );
        assert_eq!(
            resolved(&manifest, "swift-argument-parser").as_deref(),
            Some(argument_parser)
        );
    }
    assert_eq!(
        resolved("swift-v3/Package.swift", "vapor").as_deref(),
        Some("4.89.0")
    );
    let duplicated = |lockfile: &str, name: &str| {
        report
            .lockfiles
            .iter()
            .find(|l| l.path == lockfile)
            .is_some_and(|l| l.duplicates.iter().any(|d| d.name == name))
    };
    assert!(duplicated("cargo/Cargo.lock", "syn"));
    assert!(duplicated("npm-v2/package-lock.json", "semver"));
    assert!(report.errors.is_empty());
}

#[test]
fn req_13_no_corpus_result_contains_a_credential_from_a_url() {
    let shown = format!("{:?}", assembled());
    assert!(
        !shown.contains(SENTINEL),
        "una credencial llegó al resultado"
    );
    assert!(
        !shown.contains("example.invalid"),
        "una URL llegó al resultado"
    );
}

/// Las variaciones de un texto: quitar un carácter, cambiarlo por uno incómodo, cortar el
/// texto, repetir un trozo. Son deterministas y cubren todo el archivo si es pequeño.
fn mutations(text: &str) -> Vec<String> {
    const NASTY: [char; 10] = ['"', '{', '[', '\n', '\0', ':', '\'', '\\', 'é', '#'];
    let chars: Vec<char> = text.chars().collect();
    let step = (chars.len() / 200).max(1);
    let mut out = Vec::new();
    for at in (0..chars.len()).step_by(step) {
        let mut cut = chars.clone();
        cut.remove(at);
        out.push(cut.iter().collect());
        out.push(chars[..at].iter().collect());
        for nasty in NASTY {
            let mut replaced = chars.clone();
            replaced[at] = nasty;
            out.push(replaced.iter().collect());
        }
        let mut repeated: Vec<char> = chars[..at].to_vec();
        repeated.extend_from_slice(&chars[at.saturating_sub(40)..at]);
        repeated.extend_from_slice(&chars[at..]);
        out.push(repeated.iter().collect());
    }
    out
}

#[test]
fn req_13_damaged_corpus_files_never_panic_and_their_errors_quote_nothing() {
    let mut errors = 0usize;
    for (path, text) in corpus() {
        let kind = classify(&path).unwrap();
        for mutated in mutations(&text) {
            match parse(kind, &mutated) {
                Ok(parsed) => {
                    // Lo que se lee de un archivo dañado también se ensambla sin pánico.
                    let file = ParsedFile {
                        path: path.clone(),
                        kind,
                        parsed,
                    };
                    let _ = assemble(vec![file], Vec::new());
                }
                Err(error) => {
                    errors += 1;
                    let shown = format!("{error:?} {:?}", error.clone().into_dep_error(&path));
                    // Ningún trozo de 10 caracteres del mensaje sale del archivo.
                    let chars: Vec<char> = shown.chars().collect();
                    for window in chars.windows(10) {
                        let window: String = window.iter().collect();
                        assert!(
                            !mutated.contains(&window) || path.contains(&window),
                            "{path}: el error cita {window:?}"
                        );
                    }
                    assert!(!shown.contains(SENTINEL));
                }
            }
        }
    }
    assert!(
        errors > 1_000,
        "las variaciones apenas producen errores: {errors}"
    );
}
