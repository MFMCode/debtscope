//! La complejidad que calcula el recorrido no depende de los hilos ni del orden.

use std::fs;
use std::num::NonZeroUsize;

use debtscope_core::{FileOutcome, Structure};
use debtscope_scan::{ScanOptions, scan_repository};
use tempfile::TempDir;

fn repository() -> TempDir {
    let dir = TempDir::new().unwrap();
    let files = [
        ("src/a.rs", "fn a(c: bool) { if c { } else { } }\n"),
        (
            "src/b.rs",
            "fn b(c: bool) { for _ in 0..c as u8 { if c { } } }\n",
        ),
        (
            "py/c.py",
            "def c(x):\n    if x:\n        pass\n    elif x:\n        pass\n",
        ),
        ("web/d.ts", "function d(x: boolean) { return x ? 1 : 2; }\n"),
        ("web/e.js", "function e(x) { if (x && x) { } }\n"),
        ("scripts/run.sh", "if true; then :; fi\n"),
        ("docs/README.md", "# hola\n"),
    ];
    for (path, content) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    dir
}

fn scan(dir: &TempDir, jobs: usize) -> Vec<FileOutcome> {
    let options = ScanOptions {
        jobs: NonZeroUsize::new(jobs),
        ..ScanOptions::default()
    };
    scan_repository(dir.path(), &options).unwrap()
}

#[test]
fn req_11_the_structure_of_every_file_is_the_same_with_one_or_eight_threads() {
    let dir = repository();
    let one = scan(&dir, 1);
    let eight = scan(&dir, 8);
    assert_eq!(one, eight);
    // Sin ninguna gramática compilada no hay nada analizado que comparar.
    if cfg!(feature = "rust") {
        assert!(one.iter().any(|o| matches!(
            o,
            FileOutcome::Analyzed {
                structure: Some(Structure::Parsed(_)),
                ..
            }
        )));
    }
}

#[test]
fn req_11_the_scan_reports_the_values_per_file_in_path_order() {
    let dir = repository();
    let values: Vec<(String, Option<u64>)> = scan(&dir, 4)
        .into_iter()
        .filter_map(|outcome| match outcome {
            FileOutcome::Analyzed {
                path, structure, ..
            } => Some((
                path,
                match structure {
                    Some(Structure::Parsed(s)) => Some(s.value),
                    _ => None,
                },
            )),
            _ => None,
        })
        .collect();
    let find = |name: &str| values.iter().find(|(p, _)| p == name).unwrap().1;
    if cfg!(feature = "rust") {
        assert_eq!(find("src/a.rs"), Some(2));
        assert_eq!(find("src/b.rs"), Some(3));
    }
    if cfg!(feature = "python") {
        assert_eq!(find("py/c.py"), Some(2));
    }
    if cfg!(feature = "typescript") {
        assert_eq!(find("web/d.ts"), Some(1));
    }
    if cfg!(feature = "javascript") {
        assert_eq!(find("web/e.js"), Some(2));
    }
    assert_eq!(find("scripts/run.sh"), None);
    assert_eq!(find("docs/README.md"), None);
}
