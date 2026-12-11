//! Oráculos independientes de las dependencias (F4-SC-14): el conjunto `(nombre, versión)`
//! de un lockfile frente al que dan `cargo metadata --locked` y `npm ls --all
//! --package-lock-only --json`, que no comparten código con `debtscope`.
//!
//! Las pruebas con proyecto guardado comparan con la salida de cada herramienta
//! guardada en `tests/oracle/`; las `live_*` (ignoradas) la ejecutan sobre una ruta:
//! `just oracle-deps <ruta>`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use debtscope_deps::{FileKind, Parsed, parse};
use serde_json::Value;

type Pairs = BTreeSet<(String, String)>;

fn oracle_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/oracle")
        .join(name)
}

/// Los pares de un lockfile según `debtscope`.
fn locked_pairs(kind: FileKind, lockfile: &Path) -> Pairs {
    let text = fs::read_to_string(lockfile).unwrap();
    match parse(kind, &text).unwrap() {
        Parsed::Lock(lock) => lock
            .packages
            .into_iter()
            .map(|p| (p.name, p.version))
            .collect(),
        Parsed::Manifest(_) => panic!("{} no es un lockfile", lockfile.display()),
    }
}

/// Un par por línea: `nombre versión`.
fn saved_pairs(file: &Path) -> Pairs {
    fs::read_to_string(file)
        .unwrap()
        .lines()
        .map(|line| {
            let (name, version) = line.rsplit_once(' ').unwrap();
            (name.to_string(), version.to_string())
        })
        .collect()
}

fn describe(label: &str, ours: &Pairs, oracle: &Pairs) -> String {
    let only = |a: &Pairs, b: &Pairs| -> Vec<String> {
        a.difference(b).map(|(n, v)| format!("{n} {v}")).collect()
    };
    format!(
        "{label}: debtscope {} / oráculo {}\n  solo debtscope: {:?}\n  solo el oráculo: {:?}",
        ours.len(),
        oracle.len(),
        only(ours, oracle),
        only(oracle, ours)
    )
}

/// Los paquetes de un árbol de `npm ls --json`, sin los enlaces locales (workspaces).
fn npm_ls_pairs(json: &str) -> Pairs {
    fn walk(node: &Value, out: &mut Pairs) {
        let Some(dependencies) = node.get("dependencies").and_then(Value::as_object) else {
            return;
        };
        for (name, dependency) in dependencies {
            let is_link = dependency
                .get("resolved")
                .and_then(Value::as_str)
                .is_some_and(|resolved| resolved.starts_with("file:"));
            if let (Some(version), false) =
                (dependency.get("version").and_then(Value::as_str), is_link)
            {
                out.insert((name.clone(), version.to_string()));
            }
            walk(dependency, out);
        }
    }
    let mut out = Pairs::new();
    walk(&serde_json::from_str::<Value>(json).unwrap(), &mut out);
    out
}

/// Todos los paquetes de `cargo metadata`, también los locales (sin `source`): `Cargo.lock`
/// los lista igual.
fn cargo_metadata_pairs(json: &str) -> Pairs {
    let metadata: Value = serde_json::from_str(json).unwrap();
    metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|package| {
            (
                package["name"].as_str().unwrap().to_string(),
                package["version"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn req_13_the_saved_cargo_lock_matches_the_saved_cargo_metadata() {
    let dir = oracle_dir("cargo");
    let ours = locked_pairs(FileKind::CargoLock, &dir.join("Cargo.lock"));
    let oracle = saved_pairs(&dir.join("metadata.txt"));
    assert!(oracle.len() > 30);
    assert_eq!(ours, oracle, "{}", describe("Cargo.lock", &ours, &oracle));
}

#[test]
fn req_13_the_saved_package_lock_matches_the_saved_npm_ls() {
    let dir = oracle_dir("npm");
    let ours = locked_pairs(FileKind::PackageLock, &dir.join("package-lock.json"));
    let oracle = saved_pairs(&dir.join("npm-ls.txt"));
    assert!(oracle.len() > 100);
    assert_eq!(
        ours,
        oracle,
        "{}",
        describe("package-lock.json", &ours, &oracle)
    );
}

#[test]
fn req_13_the_npm_ls_reader_ignores_links_and_keeps_every_version_of_a_package() {
    let json = r#"{"dependencies": {
        "a": {"version": "1.0.0", "dependencies": {"b": {"version": "2.0.0"}}},
        "b": {"version": "1.0.0"},
        "ws": {"version": "1.0.0", "resolved": "file:../ws", "dependencies": {"c": {"version": "3.0.0"}}},
        "missing": {"required": ">=1", "missing": true}}}"#;
    let pairs: Vec<_> = npm_ls_pairs(json)
        .into_iter()
        .map(|(n, v)| format!("{n} {v}"))
        .collect();
    assert_eq!(pairs, ["a 1.0.0", "b 1.0.0", "b 2.0.0", "c 3.0.0"]);
}

fn live_path() -> Option<PathBuf> {
    let path = std::env::var("ORACLE_PATH").ok()?;
    Some(PathBuf::from(path))
}

fn run(command: &mut Command) -> String {
    let output = command.output().expect("no se pudo ejecutar el oráculo");
    assert!(
        output.status.success() || !output.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
#[ignore = "necesita cargo y ORACLE_PATH: just oracle-deps <ruta>"]
fn live_comparison_with_cargo_metadata() {
    let Some(root) = live_path() else {
        panic!("falta ORACLE_PATH");
    };
    if !root.join("Cargo.lock").exists() {
        println!(
            "sin Cargo.lock en {}: no hay nada que comparar",
            root.display()
        );
        return;
    }
    let json = run(Command::new("cargo")
        .args([
            "metadata",
            "--locked",
            "--all-features",
            "--format-version",
            "1",
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml")));
    let ours = locked_pairs(FileKind::CargoLock, &root.join("Cargo.lock"));
    let oracle = cargo_metadata_pairs(&json);
    println!("{}", describe("Cargo.lock", &ours, &oracle));
    assert_eq!(ours, oracle);
}

#[test]
#[ignore = "necesita npm y ORACLE_PATH: just oracle-deps <ruta>"]
fn live_comparison_with_npm_ls() {
    let Some(root) = live_path() else {
        panic!("falta ORACLE_PATH");
    };
    if !root.join("package-lock.json").exists() {
        println!(
            "sin package-lock.json en {}: no hay nada que comparar",
            root.display()
        );
        return;
    }
    let json = run(Command::new("npm")
        .args(["ls", "--all", "--package-lock-only", "--json"])
        .current_dir(&root));
    let ours = locked_pairs(FileKind::PackageLock, &root.join("package-lock.json"));
    let oracle = npm_ls_pairs(&json);
    println!("{}", describe("package-lock.json", &ours, &oracle));
    assert_eq!(ours, oracle);
}
