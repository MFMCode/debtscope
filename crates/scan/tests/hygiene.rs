//! Lo que el recorrido aporta a la higiene (REQ-16): las rutas con ocultos, el `.gitignore`
//! real de la raíz y los manifiestos sin lockfile.

use std::fs;
use std::path::Path;

use debtscope_scan::{ScanOptions, scan};
use tempfile::TempDir;

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn req_16_the_paths_include_hidden_files_and_leave_out_vendored_folders_and_git() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    for file in [
        "README.md",
        ".gitignore",
        ".github/workflows/ci.yml",
        "src/main.rs",
        "node_modules/x/test/a.js",
        "vendor/lib.go",
        ".git/config",
    ] {
        write(root, file, "x\n");
    }
    let output = scan(root, &ScanOptions::default()).unwrap();
    assert_eq!(
        output.hygiene.paths,
        [
            ".github/workflows/ci.yml",
            ".gitignore",
            "README.md",
            "src/main.rs"
        ]
    );
}

#[test]
fn req_16_the_gitignore_uses_the_real_rules_with_negations_anchors_and_subfolders() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(
        root,
        ".gitignore",
        "# build\n/target/\nnode_modules\n*.log\n!keep.log\nbuild/\n.venv/\n",
    );
    let ignore = scan(root, &ScanOptions::default())
        .unwrap()
        .hygiene
        .gitignore;
    for ignored in [
        "target/probe",
        "node_modules/probe",
        "web/node_modules/probe",
        "build/probe",
        ".venv/probe",
        "debug.log",
        "sub/debug.log",
    ] {
        assert!(ignore.ignores(ignored), "{ignored}");
    }
    for kept in [
        "src/target/probe",
        "keep.log",
        "sub/keep.log",
        "src/main.rs",
        "builds/probe",
    ] {
        assert!(!ignore.ignores(kept), "{kept}");
    }
}

#[test]
fn req_16_a_missing_or_nested_gitignore_ignores_nothing_at_the_root() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "sub/.gitignore", "target/\n");
    let ignore = scan(root, &ScanOptions::default())
        .unwrap()
        .hygiene
        .gitignore;
    assert!(!ignore.ignores("target/probe"));
    assert!(!ignore.ignores("sub/target/probe"));
}

#[test]
fn req_16_manifests_without_a_lockfile_are_reported_by_path() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(
        root,
        "Cargo.toml",
        "[package]\nname = \"a\"\n[dependencies]\nserde = \"1\"\n",
    );
    write(
        root,
        "Cargo.lock",
        "version = 4\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n",
    );
    write(
        root,
        "web/package.json",
        "{\"dependencies\": {\"a\": \"1\"}}",
    );
    write(root, "svc/requirements.txt", "flask==2.0.1\n");
    write(root, "svc2/requirements.txt", "flask>=2\n");
    write(
        root,
        "app/build.gradle",
        "dependencies { implementation 'g:a:1' }\n",
    );
    let output = scan(root, &ScanOptions::default()).unwrap();
    assert_eq!(output.hygiene.locks.lockable, 4);
    assert_eq!(
        output.hygiene.locks.lockless,
        ["svc2/requirements.txt", "web/package.json"]
    );
}

#[test]
fn req_16_manifests_in_test_folders_do_not_count_for_ecosystems_or_lockfiles() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "Cargo.toml", "[package]\nname = \"a\"\n");
    write(
        root,
        "Cargo.lock",
        "version = 4\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n",
    );
    write(
        root,
        "tests/corpus/web/package.json",
        "{\"dependencies\": {\"a\": \"1\"}}",
    );
    let output = scan(root, &ScanOptions::default()).unwrap();
    assert_eq!(output.hygiene.ecosystems, [debtscope_core::Ecosystem::Rust]);
    assert!(output.hygiene.locks.lockless.is_empty());
    // Pero el informe de dependencias sí los lista: son manifiestos del repositorio.
    assert_eq!(output.dependencies.manifests.len(), 2);
}
