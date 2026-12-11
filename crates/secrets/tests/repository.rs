//! Ningún archivo del repositorio contiene un literal con la forma de una regla: las
//! claves de las pruebas se fabrican por partes. Si alguien pega una clave sintética
//! completa, esta prueba falla antes de que GitHub bloquee el empuje.

use std::fs;
use std::path::{Path, PathBuf};

use debtscope_secrets::scan_text;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !matches!(name.as_ref(), "target" | ".git" | "node_modules") {
                files(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

#[test]
fn req_15_no_file_of_the_repository_contains_a_literal_shaped_like_a_secret() {
    let root = workspace_root();
    let mut all = Vec::new();
    files(&root, &mut all);
    let mut scanned = 0;
    let mut offenders = Vec::new();
    for path in all {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        scanned += 1;
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let result = scan_text(&relative, &text);
        offenders.extend(
            result
                .findings
                .iter()
                .map(|f| format!("{}:{} ({})", f.path, f.line, f.rule)),
        );
    }
    assert!(scanned > 100, "se esperaban más archivos, hay {scanned}");
    assert!(
        offenders.is_empty(),
        "literales con forma de secreto: {offenders:?}"
    );
}
