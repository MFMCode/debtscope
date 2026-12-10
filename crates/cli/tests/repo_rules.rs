//! Reglas del repositorio comprobadas automáticamente: arquitectura,
//! reproducibilidad y trazabilidad requisito → prueba.
//!
//! Las pruebas cuyo nombre empieza por `req_NN_` o `rnf_NN_` se enlazan con su
//! requisito en `docs/spec.md`. El escáner solo reconoce definiciones que
//! empiezan la línea con `fn`, así que los textos de ejemplo de este archivo
//! (entre comillas) no cuentan como pruebas.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

const CORE_PACKAGE: &str = "debtscope-core";
const CORE_ALLOWED_DEPENDENCIES: &[&str] = &["serde", "thiserror", "unicode-normalization"];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("la raíz del workspace está dos niveles por encima de crates/cli")
        .to_path_buf()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("no se puede leer {}: {e}", path.display()))
}

fn disallowed_dependencies(
    metadata: &Value,
    package: &str,
    allowed: &[&str],
) -> Result<Vec<String>, String> {
    let packages = metadata["packages"]
        .as_array()
        .ok_or("la salida de cargo metadata no contiene paquetes")?;
    let package = packages
        .iter()
        .find(|p| p["name"] == package)
        .ok_or_else(|| format!("el paquete {package} no existe en el workspace"))?;
    Ok(package["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|dep| dep["kind"].is_null())
        .filter_map(|dep| dep["name"].as_str())
        .filter(|name| !allowed.contains(name))
        .map(String::from)
        .collect())
}

fn is_requirement_id(id: &str) -> bool {
    id.split_once('-').is_some_and(|(prefix, digits)| {
        matches!(prefix, "REQ" | "RNF")
            && digits.len() == 2
            && digits.chars().all(|c| c.is_ascii_digit())
    })
}

fn spec_ids(spec: &str) -> BTreeSet<String> {
    spec.lines()
        .filter_map(|line| {
            let rest = line
                .strip_prefix("#### ")
                .or_else(|| line.strip_prefix("| "))?;
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            is_requirement_id(&id).then_some(id)
        })
        .collect()
}

fn tested_ids(sources: &[String]) -> BTreeSet<String> {
    sources
        .iter()
        .flat_map(|source| source.lines())
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("fn ")?;
            let (prefix, tail) = rest.split_once('_')?;
            let digits: String = tail.chars().take(2).collect();
            let id = format!("{}-{digits}", prefix.to_uppercase());
            is_requirement_id(&id).then_some(id)
        })
        .collect()
}

fn implemented_ids(list: &str) -> BTreeSet<String> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect()
}

fn traceability_errors(
    spec: &BTreeSet<String>,
    tested: &BTreeSet<String>,
    implemented: &BTreeSet<String>,
) -> Vec<String> {
    let mut errors = Vec::new();
    for id in tested.difference(spec) {
        errors.push(format!("hay pruebas para {id}, que no existe en la spec"));
    }
    for id in implemented {
        if !spec.contains(id) {
            errors.push(format!(
                "{id} figura como implementado pero no existe en la spec"
            ));
        } else if !tested.contains(id) {
            errors.push(format!(
                "{id} figura como implementado pero no tiene ninguna prueba"
            ));
        }
    }
    errors
}

fn rust_sources(dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(read(&path));
        }
    }
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_string()).collect()
}

#[test]
fn rnf_05_core_depends_only_on_allowed_crates() {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(workspace_root().join("Cargo.toml"))
        .output()
        .expect("no se pudo ejecutar cargo metadata");
    assert!(output.status.success(), "cargo metadata falló");
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("JSON de cargo metadata");

    let forbidden = disallowed_dependencies(&metadata, CORE_PACKAGE, CORE_ALLOWED_DEPENDENCIES)
        .expect("metadatos del workspace válidos");
    assert!(
        forbidden.is_empty(),
        "{CORE_PACKAGE} depende de crates no permitidos: {forbidden:?}"
    );
}

#[test]
fn rnf_07_toolchain_and_lockfile_are_pinned() {
    let root = workspace_root();
    let toolchain = read(&root.join("rust-toolchain.toml"));
    let channel = toolchain
        .lines()
        .find_map(|line| line.trim().strip_prefix("channel"))
        .and_then(|rest| rest.split('"').nth(1))
        .expect("rust-toolchain.toml debe declarar channel");
    assert!(
        channel.starts_with(|c: char| c.is_ascii_digit()),
        "el toolchain debe fijar una versión concreta, no `{channel}`"
    );
    assert!(
        root.join("Cargo.lock").is_file(),
        "Cargo.lock debe estar versionado"
    );
}

#[test]
fn repository_traceability_is_consistent() {
    let root = workspace_root();
    let spec = spec_ids(&read(&root.join("docs/spec.md")));
    let implemented = implemented_ids(&read(&root.join("docs/implemented-requirements.txt")));
    let mut sources = Vec::new();
    rust_sources(&root.join("crates"), &mut sources);

    let errors = traceability_errors(&spec, &tested_ids(&sources), &implemented);
    assert!(
        errors.is_empty(),
        "trazabilidad rota:\n{}",
        errors.join("\n")
    );
}

#[test]
fn cli_version_flag_prints_name_and_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_debtscope"))
        .arg("--version")
        .output()
        .expect("no se pudo ejecutar debtscope");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("salida UTF-8");
    assert_eq!(
        stdout.trim(),
        format!("debtscope {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn traceability_reports_implemented_requirement_without_test() {
    let errors = traceability_errors(
        &set(&["REQ-01", "REQ-02"]),
        &set(&["REQ-01"]),
        &set(&["REQ-01", "REQ-02"]),
    );
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("REQ-02"));
}

#[test]
fn traceability_reports_test_for_unknown_requirement() {
    let errors = traceability_errors(
        &set(&["REQ-01"]),
        &set(&["REQ-01", "REQ-99"]),
        &set(&["REQ-01"]),
    );
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("REQ-99"));
}

#[test]
fn traceability_accepts_consistent_sets() {
    let ids = set(&["REQ-01", "RNF-05"]);
    assert!(traceability_errors(&ids, &ids, &ids).is_empty());
}

#[test]
fn scanners_extract_ids_from_spec_and_test_sources() {
    let spec = "#### REQ-01 Recorrido (M)\n| RNF-05 | Mantenibilidad |\n| ID | Requisito |\n";
    assert_eq!(spec_ids(spec), set(&["REQ-01", "RNF-05"]));

    let sources = vec![
        "    fn req_01_walks_repository() {}\nfn helper() {}\nfn rnf_05_core_is_pure() {}"
            .to_string(),
        "let text = \"fn req_99_in_a_string() {}\";".to_string(),
    ];
    assert_eq!(tested_ids(&sources), set(&["REQ-01", "RNF-05"]));
}

#[test]
fn architecture_check_flags_normal_dependencies_but_not_dev_dependencies() {
    let metadata = json!({"packages": [{
        "name": "debtscope-core",
        "dependencies": [
            {"name": "rayon", "kind": null},
            {"name": "thiserror", "kind": null},
            {"name": "proptest", "kind": "dev"}
        ]
    }]});
    let forbidden = disallowed_dependencies(&metadata, "debtscope-core", &["thiserror"]).unwrap();
    assert_eq!(forbidden, vec!["rayon".to_string()]);
    assert!(disallowed_dependencies(&metadata, "otro-paquete", &[]).is_err());
}
