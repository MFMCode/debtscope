//! Las dependencias en el recorrido: qué archivos se leen como manifiestos, con qué
//! límites y sin que cambie nada de lo que ya se contaba (REQ-13).

use std::fs;
use std::num::NonZeroUsize;
use std::path::Path;

use debtscope_core::{DepErrorReason, FileOutcome, SkipReason};
use debtscope_deps::MAX_MANIFEST_BYTES;
use debtscope_scan::{ScanOptions, scan, scan_repository};
use tempfile::TempDir;

fn write(root: &Path, relative: &str, content: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn options(jobs: usize) -> ScanOptions {
    ScanOptions {
        jobs: NonZeroUsize::new(jobs),
        ..ScanOptions::default()
    }
}

const CARGO_LOCK: &str = "version = 4\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\"serde\"]\n\
                          [[package]]\nname = \"serde\"\nversion = \"1.0.1\"\nsource = \"x\"\n";

#[test]
fn req_13_manifests_and_lockfiles_found_while_walking_are_assembled() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "Cargo.toml",
        b"[package]\nname = \"app\"\n[dependencies]\nserde = \"1\"\n",
    );
    write(dir.path(), "Cargo.lock", CARGO_LOCK.as_bytes());
    write(
        dir.path(),
        "web/package.json",
        br#"{"dependencies": {"react": "^18"}}"#,
    );
    write(
        dir.path(),
        "web/package-lock.json",
        br#"{"lockfileVersion": 3, "packages": {"": {"dependencies": {"react": "^18"}}, "node_modules/react": {"version": "18.2.0"}}}"#,
    );
    write(
        dir.path(),
        "py/requirements.txt",
        b"flask==2.3.1\nrequests>=2\n",
    );
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    let report = &output.dependencies;
    let paths: Vec<_> = report.manifests.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(
        paths,
        ["Cargo.toml", "py/requirements.txt", "web/package.json"]
    );
    let serde = &report.manifests[0].declared[0];
    assert_eq!(
        (serde.name.as_str(), serde.resolved.as_deref()),
        ("serde", Some("1.0.1"))
    );
    assert_eq!(
        report.manifests[2].declared[0].resolved.as_deref(),
        Some("18.2.0")
    );
    assert_eq!(
        report.manifests[1].declared[0].resolved.as_deref(),
        Some("2.3.1")
    );
    let locks: Vec<_> = report.lockfiles.iter().map(|l| l.path.as_str()).collect();
    assert_eq!(locks, ["Cargo.lock", "web/package-lock.json"]);
    assert!(report.errors.is_empty());
}

#[test]
fn req_13_a_requirements_file_is_read_although_its_language_is_not_recognized() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "requirements.txt", b"flask==2.3.1\n");
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    assert_eq!(output.dependencies.manifests.len(), 1);
    // Para el conteo de líneas sigue siendo un archivo sin lenguaje reconocido.
    assert_eq!(output.outcomes, [FileOutcome::Unrecognized]);
}

#[test]
fn req_13_scan_repository_still_returns_the_outcomes_alone() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "Cargo.toml", b"[package]\nname = \"app\"\n");
    write(dir.path(), "src/lib.rs", b"fn a() {}\n");
    let alone = scan_repository(dir.path(), &ScanOptions::default()).unwrap();
    let full = scan(dir.path(), &ScanOptions::default()).unwrap();
    assert_eq!(alone, full.outcomes);
}

#[test]
fn req_13_reading_manifests_changes_no_line_count() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "Cargo.toml",
        b"[package]\nname = \"app\"\n# c\n\n[dependencies]\n",
    );
    write(dir.path(), "package.json", b"{\n  \"name\": \"x\"\n}\n");
    let outcomes = scan_repository(dir.path(), &ScanOptions::default()).unwrap();
    let counts: Vec<_> = outcomes
        .iter()
        .map(|outcome| match outcome {
            FileOutcome::Analyzed { path, analysis, .. } => (
                path.clone(),
                analysis.counts.code,
                analysis.counts.comments,
                analysis.counts.blank,
            ),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        counts,
        [
            ("Cargo.toml".to_string(), 3, 1, 1),
            ("package.json".to_string(), 3, 0, 0)
        ]
    );
}

#[test]
fn req_13_a_manifest_over_the_general_limit_is_skipped_for_counting_but_still_read() {
    let dir = TempDir::new().unwrap();
    let big = format!(
        "{{\"lockfileVersion\": 3, \"packages\": {{\"\": {{\"dependencies\": {{\"a\": \"*\"}}}}, \"node_modules/a\": {{\"version\": \"1.0.0\"}}, \"node_modules/pad\": {{\"version\": \"{}\"}}}}}}",
        "1".repeat(2_000)
    );
    write(dir.path(), "package-lock.json", big.as_bytes());
    write(
        dir.path(),
        "package.json",
        br#"{"dependencies": {"a": "*"}}"#,
    );
    let options = ScanOptions {
        max_file_size: 1_000,
        ..ScanOptions::default()
    };
    let output = scan(dir.path(), &options).unwrap();
    let skipped: Vec<_> = output
        .outcomes
        .iter()
        .filter_map(|o| match o {
            FileOutcome::Skipped(s) => Some((s.path.as_str(), s.reason)),
            _ => None,
        })
        .collect();
    assert_eq!(skipped, [("package-lock.json", SkipReason::TooLarge)]);
    assert_eq!(
        output.dependencies.manifests[0].declared[0]
            .resolved
            .as_deref(),
        Some("1.0.0")
    );
    assert!(output.dependencies.errors.is_empty());
}

#[test]
fn req_13_a_manifest_over_the_manifest_limit_is_an_error_not_a_skipped_file() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "requirements.txt",
        "#".repeat(MAX_MANIFEST_BYTES + 1).as_bytes(),
    );
    write(dir.path(), "ok/requirements.txt", b"a==1\n");
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    let errors: Vec<_> = output
        .dependencies
        .errors
        .iter()
        .map(|e| (e.path.as_str(), e.reason))
        .collect();
    assert_eq!(errors, [("requirements.txt", DepErrorReason::TooLarge)]);
    assert_eq!(output.dependencies.manifests.len(), 1);
    assert!(
        output
            .outcomes
            .iter()
            .all(|o| !matches!(o, FileOutcome::Skipped(_)))
    );
}

#[test]
fn req_13_a_manifest_of_exactly_the_limit_is_read_and_a_binary_over_it_is_too_large() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "at/requirements.txt",
        "#".repeat(MAX_MANIFEST_BYTES).as_bytes(),
    );
    let mut binary = vec![0u8; MAX_MANIFEST_BYTES + 1];
    binary[0] = b'a';
    write(dir.path(), "over/requirements.txt", &binary);
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    // Justo en el límite se lee; por encima, lo primero que se dice es que es demasiado grande.
    let paths: Vec<_> = output
        .dependencies
        .manifests
        .iter()
        .map(|m| m.path.as_str())
        .collect();
    assert_eq!(paths, ["at/requirements.txt"]);
    let errors: Vec<_> = output
        .dependencies
        .errors
        .iter()
        .map(|e| (e.path.as_str(), e.reason))
        .collect();
    assert_eq!(
        errors,
        [("over/requirements.txt", DepErrorReason::TooLarge)]
    );
}

#[test]
fn req_13_a_broken_binary_or_non_utf8_manifest_is_an_error_and_the_rest_continue() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "a/Cargo.toml", b"[package\nname = \"x\"\n");
    write(dir.path(), "b/package.json", b"not json");
    write(dir.path(), "c/requirements.txt", b"a==1\0\0\0");
    write(
        dir.path(),
        "d/requirements.txt",
        &[0xff, 0xfe, b'a', b'=', b'='],
    );
    write(
        dir.path(),
        "e/package.json",
        br#"{"dependencies": {"ok": "1.0.0"}}"#,
    );
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    let errors: Vec<_> = output
        .dependencies
        .errors
        .iter()
        .map(|e| e.path.as_str())
        .collect();
    assert_eq!(
        errors,
        [
            "a/Cargo.toml",
            "b/package.json",
            "c/requirements.txt",
            "d/requirements.txt"
        ]
    );
    assert!(
        output
            .dependencies
            .errors
            .iter()
            .all(|e| e.reason == DepErrorReason::Malformed)
    );
    let toml = &output.dependencies.errors[0];
    assert_eq!(
        toml.detail.as_deref().map(|d| d.starts_with("line ")),
        Some(true)
    );
    assert_eq!(output.dependencies.manifests.len(), 1);
    assert_eq!(output.dependencies.manifests[0].path, "e/package.json");
}

#[cfg(unix)]
#[test]
fn req_13_an_unreadable_manifest_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    write(dir.path(), "requirements.txt", b"a==1\n");
    write(dir.path(), "Cargo.toml", b"[package]\nname = \"x\"\n");
    for name in ["requirements.txt", "Cargo.toml"] {
        fs::set_permissions(dir.path().join(name), fs::Permissions::from_mode(0o000)).unwrap();
    }
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    for name in ["requirements.txt", "Cargo.toml"] {
        fs::set_permissions(dir.path().join(name), fs::Permissions::from_mode(0o644)).unwrap();
    }
    // Si quien ejecuta la prueba puede leer cualquier archivo (root), no hay nada que comprobar.
    if output.dependencies.errors.is_empty() {
        return;
    }
    let errors: Vec<_> = output
        .dependencies
        .errors
        .iter()
        .map(|e| (e.path.as_str(), e.reason))
        .collect();
    assert_eq!(
        errors,
        [
            ("Cargo.toml", DepErrorReason::Unreadable),
            ("requirements.txt", DepErrorReason::Unreadable)
        ]
    );
}

#[test]
fn req_13_manifests_of_vendored_or_build_folders_are_not_dependencies_of_the_project() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "package.json",
        br#"{"dependencies": {"a": "1.0.0"}}"#,
    );
    for vendored in [
        "node_modules/x/package.json",
        "vendor/y/Cargo.toml",
        "target/debug/Cargo.toml",
        "dist/package.json",
        "build/requirements.txt",
    ] {
        write(dir.path(), vendored, br#"{"dependencies": {"b": "1.0.0"}}"#);
    }
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    let paths: Vec<_> = output
        .dependencies
        .manifests
        .iter()
        .map(|m| m.path.as_str())
        .collect();
    assert_eq!(paths, ["package.json"]);
    assert!(output.dependencies.errors.is_empty());
}

#[test]
fn req_13_manifests_in_hidden_folders_are_not_read_without_the_hidden_option() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        ".tools/package.json",
        br#"{"dependencies": {"a": "1.0.0"}}"#,
    );
    assert!(
        scan(dir.path(), &ScanOptions::default())
            .unwrap()
            .dependencies
            .manifests
            .is_empty()
    );
    let with_hidden = ScanOptions {
        include_hidden: true,
        ..ScanOptions::default()
    };
    assert_eq!(
        scan(dir.path(), &with_hidden)
            .unwrap()
            .dependencies
            .manifests
            .len(),
        1
    );
}

#[test]
fn req_13_the_dependencies_do_not_depend_on_the_number_of_jobs() {
    let dir = TempDir::new().unwrap();
    for i in 0..60 {
        write(
            dir.path(),
            &format!("p{i}/package.json"),
            br#"{"dependencies": {"a": "^1", "b": "2.0.0"}}"#,
        );
        write(
            dir.path(),
            &format!("c{i}/Cargo.toml"),
            format!("[package]\nname = \"c{i}\"\n[dependencies]\nserde = \"1\"\n").as_bytes(),
        );
        write(
            dir.path(),
            &format!("r{i}/requirements.txt"),
            b"flask==2.3.1\nrequests\n",
        );
    }
    write(dir.path(), "Cargo.lock", CARGO_LOCK.as_bytes());
    write(
        dir.path(),
        "package-lock.json",
        br#"{"lockfileVersion": 3, "packages": {"": {}, "node_modules/a": {"version": "1.0.0"}}}"#,
    );
    write(dir.path(), "bad/package.json", b"{");
    let one = scan(dir.path(), &options(1)).unwrap();
    let eight = scan(dir.path(), &options(8)).unwrap();
    assert_eq!(one.outcomes, eight.outcomes);
    assert_eq!(one.dependencies, eight.dependencies);
    assert_eq!(one.secrets, eight.secrets);
    assert_eq!(one.hygiene.paths, eight.hygiene.paths);
    assert_eq!(one.hygiene.locks, eight.hygiene.locks);
    assert_eq!(one.dependencies.manifests.len(), 180);
    assert_eq!(one.dependencies.errors.len(), 1);
}

#[test]
fn req_13_hostile_manifests_do_not_take_the_scan_down() {
    let dir = TempDir::new().unwrap();
    let deep = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
    for i in 0..16 {
        write(dir.path(), &format!("j{i}/package.json"), deep.as_bytes());
        write(
            dir.path(),
            &format!("t{i}/Cargo.toml"),
            format!("a = {}1{}\n", "[".repeat(100_000), "]".repeat(100_000)).as_bytes(),
        );
        write(
            dir.path(),
            &format!("y{i}/pnpm-lock.yaml"),
            format!(
                "lockfileVersion: '9.0'\nx: {}1{}\n",
                "[".repeat(100_000),
                "]".repeat(100_000)
            )
            .as_bytes(),
        );
    }
    let output = scan(dir.path(), &options(8)).unwrap();
    assert_eq!(output.dependencies.errors.len(), 48);
    assert!(
        output
            .dependencies
            .errors
            .iter()
            .all(|e| e.reason == DepErrorReason::Malformed)
    );
}

#[test]
fn req_13_nothing_in_a_repository_is_ever_executed() {
    // Cada archivo crearía un centinela si alguien lo ejecutara.
    let dir = TempDir::new().unwrap();
    let marker = dir.path().join("PWNED");
    // Con `/` también en Windows: una `\` en el JSON de `package.json` sería un escape inválido
    // y el manifiesto no se leería.
    let marker_text = marker.display().to_string().replace('\\', "/");
    write(dir.path(), "package.json", format!(r#"{{"scripts": {{"postinstall": "touch {marker_text}", "preinstall": "touch {marker_text}"}}, "dependencies": {{"a": "1.0.0"}}}}"#).as_bytes());
    write(
        dir.path(),
        "setup.py",
        format!("import pathlib\npathlib.Path('{marker_text}').touch()\n").as_bytes(),
    );
    write(
        dir.path(),
        "build.rs",
        format!("fn main() {{ std::fs::write(\"{marker_text}\", \"x\").unwrap(); }}\n").as_bytes(),
    );
    write(
        dir.path(),
        "build.gradle",
        format!("new File('{marker_text}').createNewFile()\n").as_bytes(),
    );
    write(
        dir.path(),
        "Cargo.toml",
        b"[package]\nname = \"x\"\nbuild = \"build.rs\"\n",
    );
    write(
        dir.path(),
        "pyproject.toml",
        b"[build-system]\nrequires = [\"evil\"]\nbuild-backend = \"evil:backend\"\n",
    );
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    assert!(!marker.exists(), "algo del repositorio se ejecutó");
    assert_eq!(
        output.dependencies.errors,
        [],
        "todos los manifiestos se leen"
    );
    assert_eq!(output.dependencies.manifests.len(), 4);
}

#[test]
fn req_13_gradle_and_swift_manifests_are_read_as_partial_with_their_catalog_and_lockfile() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "gradle/libs.versions.toml",
        b"[libraries]\nlib = \"g:a:1.0\"\n",
    );
    write(
        dir.path(),
        "app/build.gradle.kts",
        b"dependencies { implementation(libs.lib) }\n",
    );
    write(
        dir.path(),
        "ios/Package.swift",
        b".package(url: \"https://github.com/o/kit.git\", from: \"1.0.0\")\n",
    );
    write(
        dir.path(),
        "ios/Package.resolved",
        br#"{"version":2,"pins":[{"identity":"kit","state":{"version":"1.2.0"}}]}"#,
    );
    let output = scan(dir.path(), &ScanOptions::default()).unwrap();
    let report = output.dependencies;
    assert_eq!(report.errors, []);
    let paths: Vec<_> = report.manifests.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(paths, ["app/build.gradle.kts", "ios/Package.swift"]);
    assert!(report.manifests.iter().all(|m| m.partial));
    assert_eq!(report.manifests[0].declared[0].name, "g:a");
    assert_eq!(
        report.manifests[1].declared[0].resolved.as_deref(),
        Some("1.2.0")
    );
    assert_eq!(report.lockfiles[0].path, "ios/Package.resolved");
}
