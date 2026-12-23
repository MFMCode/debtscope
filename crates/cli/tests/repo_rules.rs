//! Reglas del repositorio comprobadas automáticamente: arquitectura,
//! reproducibilidad y trazabilidad requisito → prueba.
//!
//! Las pruebas cuyo nombre empieza por `req_NN_` o `rnf_NN_` se enlazan con su
//! requisito en `docs/spec.md`. El escáner solo reconoce definiciones que
//! empiezan la línea con `fn`, así que los textos de ejemplo de este archivo
//! (entre comillas) no cuentan como pruebas.

use std::collections::{BTreeMap, BTreeSet};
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

/// Dependencias normales permitidas de los crates de lectura de la fase 4. Ninguno puede
/// depender de `scan`, `history`, `report` ni de red: reciben texto y devuelven valores.
const DEPS_ALLOWED_DEPENDENCIES: &[&str] = &[
    "debtscope-core",
    "saphyr",
    "serde",
    "serde_json",
    "thiserror",
    "toml",
];
const SECRETS_ALLOWED_DEPENDENCIES: &[&str] = &["debtscope-core", "regex", "thiserror"];

#[test]
fn rnf_05_the_phase_four_reader_crates_depend_only_on_allowed_crates() {
    let metadata = workspace_metadata();
    for (package, allowed) in [
        ("debtscope-deps", DEPS_ALLOWED_DEPENDENCIES),
        ("debtscope-secrets", SECRETS_ALLOWED_DEPENDENCIES),
    ] {
        let forbidden = disallowed_dependencies(&metadata, package, allowed)
            .expect("metadatos del workspace válidos");
        assert!(
            forbidden.is_empty(),
            "{package} depende de crates no permitidos: {forbidden:?}"
        );
    }
}

/// Clientes HTTP y bibliotecas de TLS: su presencia en el binario por defecto
/// contradice «sin `--online` no hay red» (REQ-19.1).
const NETWORK_CRATES: &[&str] = &[
    "ureq",
    "reqwest",
    "hyper",
    "curl",
    "isahc",
    "attohttpc",
    "minreq",
    "native-tls",
    "rustls",
    "openssl",
];

/// Los clientes de red que aparecen en un árbol de `cargo tree --prefix none`
/// (una línea `nombre vX.Y.Z` por paquete).
fn network_crates_in(tree: &str) -> Vec<String> {
    let mut found: Vec<String> = tree
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| {
            NETWORK_CRATES
                .iter()
                .any(|banned| name == banned || name.strip_suffix("-sys") == Some(*banned))
        })
        .map(String::from)
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn req_19_the_detector_of_network_crates_finds_them_in_a_tree() {
    // Control: sin él, un detector que no detecta nada pasaría siempre.
    let tree = "debtscope-cli v0.1.0\nclap v4.6.10\nureq v3.6.0\nrustls v0.23.0\ncurl-sys v0.4.0\n";
    assert_eq!(network_crates_in(tree), ["curl-sys", "rustls", "ureq"]);
    assert!(network_crates_in("clap v4.6.10\nregex v1.13.2\nhyperfine v1.0.0\n").is_empty());
}

#[test]
fn req_19_the_default_binary_has_no_network_client() {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "tree",
            "--workspace",
            "-e",
            "normal",
            "--prefix",
            "none",
            "--manifest-path",
        ])
        .arg(workspace_root().join("Cargo.toml"))
        .output()
        .expect("no se pudo ejecutar cargo tree");
    assert!(
        output.status.success(),
        "cargo tree falló: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8_lossy(&output.stdout);
    assert!(
        tree.contains("debtscope-cli"),
        "el árbol no incluye el binario"
    );
    let found = network_crates_in(&tree);
    assert!(
        found.is_empty(),
        "el binario por defecto depende de clientes de red: {found:?}"
    );
}

/// Usos que ningún lector de manifiestos ni secretos puede tener: recibe texto y devuelve
/// valores, no abre archivos, no lanza procesos y no usa la red (REQ-13.4 y REQ-19.1).
const READER_FORBIDDEN: &[&str] = &[
    "std::fs",
    "std::process",
    "std::net",
    "Command::new",
    "File::open",
];
/// `scan` lee archivos, pero nunca lanza procesos ni usa la red.
const SCAN_FORBIDDEN: &[&str] = &["std::process", "std::net", "Command::new"];

fn forbidden_uses(source: &str, needles: &[&str]) -> Vec<String> {
    needles
        .iter()
        .filter(|needle| source.contains(**needle))
        .map(|needle| (*needle).to_string())
        .collect()
}

#[test]
fn req_13_the_detector_of_forbidden_uses_finds_them() {
    // Control: sin él, un detector que no detecta nada pasaría siempre.
    let source =
        "use std::process::Command;\nfn f() { Command::new(\"sh\"); std::fs::read(\"x\"); }";
    assert_eq!(
        forbidden_uses(source, READER_FORBIDDEN),
        ["std::fs", "std::process", "Command::new"]
    );
    assert!(
        forbidden_uses(
            "fn pure(text: &str) -> usize { text.len() }",
            READER_FORBIDDEN
        )
        .is_empty()
    );
}

#[test]
fn req_13_the_reader_crates_never_open_files_spawn_processes_or_use_the_network() {
    for (crate_dir, forbidden) in [
        ("deps", READER_FORBIDDEN),
        ("secrets", READER_FORBIDDEN),
        ("scan", SCAN_FORBIDDEN),
    ] {
        let mut sources = Vec::new();
        rust_sources(
            &workspace_root().join("crates").join(crate_dir).join("src"),
            &mut sources,
        );
        assert!(!sources.is_empty(), "{crate_dir}: no hay código fuente");
        for source in sources {
            let found = forbidden_uses(&source, forbidden);
            assert!(found.is_empty(), "{crate_dir} usa {found:?}");
        }
    }
}

/// Las *features* de un paquete según `cargo metadata`, con lo que activa cada una.
fn features_of(metadata: &Value, package: &str) -> Result<BTreeMap<String, Vec<String>>, String> {
    let package = metadata["packages"]
        .as_array()
        .and_then(|packages| packages.iter().find(|p| p["name"] == package))
        .ok_or_else(|| format!("el paquete {package} no existe en el workspace"))?;
    Ok(package["features"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, enables)| {
            let enables = enables
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| item.as_str().map(String::from))
                .collect();
            (name.clone(), enables)
        })
        .collect())
}

/// Una *feature* por gramática: todas las de `debtscope-structure` salvo `default`.
fn grammar_features(metadata: &Value) -> Result<BTreeSet<String>, String> {
    Ok(features_of(metadata, "debtscope-structure")?
        .into_keys()
        .filter(|name| name != "default")
        .collect())
}

/// Errores de un paquete que debe ofrecer cada gramática y reenviarla a `target`.
fn forwarding_errors(
    features: &BTreeMap<String, Vec<String>>,
    package: &str,
    target: &str,
    grammars: &BTreeSet<String>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let default: BTreeSet<&str> = features
        .get("default")
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    for grammar in grammars {
        match features.get(grammar) {
            None => errors.push(format!("{package} no ofrece la feature `{grammar}`")),
            Some(enables) if !enables.contains(&format!("{target}/{grammar}")) => errors.push(
                format!("{package}: la feature `{grammar}` no activa `{target}/{grammar}`"),
            ),
            Some(_) => {}
        }
        if !default.contains(grammar.as_str()) {
            errors.push(format!(
                "{package}: `{grammar}` no está en las features por defecto"
            ));
        }
    }
    errors
}

/// Los valores de la matriz `feature: [...]` del trabajo de gramáticas de la CI.
fn ci_grammar_matrix(workflow: &str) -> BTreeSet<String> {
    workflow
        .lines()
        .filter_map(|line| line.trim().strip_prefix("feature: ["))
        .filter_map(|rest| rest.strip_suffix(']'))
        .flat_map(|list| list.split(','))
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

/// La CI debe probar cada gramática sola y ninguna (`none`), ni más ni menos.
fn ci_errors(workflow: &str, grammars: &BTreeSet<String>) -> Vec<String> {
    let matrix = ci_grammar_matrix(workflow);
    let mut expected = grammars.clone();
    expected.insert("none".to_string());
    let mut errors = Vec::new();
    for missing in expected.difference(&matrix) {
        errors.push(format!(
            "la matriz de gramáticas de la CI no incluye `{missing}`"
        ));
    }
    for extra in matrix.difference(&expected) {
        errors.push(format!(
            "la matriz de gramáticas de la CI incluye `{extra}`, que no existe"
        ));
    }
    errors
}

fn workspace_metadata() -> Value {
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
    serde_json::from_slice(&output.stdout).expect("JSON de cargo metadata")
}

#[test]
fn req_10_every_grammar_feature_is_offered_and_forwarded_down_to_the_engine() {
    let metadata = workspace_metadata();
    let grammars = grammar_features(&metadata).unwrap();
    assert!(grammars.len() >= 7, "{grammars:?}");
    // El motor ofrece las gramáticas por defecto; `scan` y la CLI las reenvían.
    let structure = features_of(&metadata, "debtscope-structure").unwrap();
    for grammar in &grammars {
        assert!(
            structure["default"].contains(grammar),
            "structure: {grammar} no está por defecto"
        );
    }
    for (package, target) in [
        ("debtscope-scan", "debtscope-structure"),
        ("debtscope-cli", "debtscope-scan"),
    ] {
        let features = features_of(&metadata, package).unwrap();
        let errors = forwarding_errors(&features, package, target, &grammars);
        assert!(errors.is_empty(), "{errors:#?}");
    }
}

#[test]
fn req_10_the_ci_tests_each_grammar_feature_alone_and_none() {
    let metadata = workspace_metadata();
    let grammars = grammar_features(&metadata).unwrap();
    let workflow = read(&workspace_root().join(".github/workflows/ci.yml"));
    let errors = ci_errors(&workflow, &grammars);
    assert!(errors.is_empty(), "{errors:#?}");
    // En una expresión de Actions la cadena vacía es falsa: `c && '' || x` siempre da `x`.
    let code = workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("&& '' ||"),
        "`c && '' || x` no devuelve la cadena vacía en Actions; calcula el valor en la shell"
    );
}

#[test]
fn req_10_the_feature_checks_detect_missing_forwarding_and_missing_ci_entries() {
    let grammars = set(&["rust", "python"]);
    let mut features: BTreeMap<String, Vec<String>> = BTreeMap::new();
    features.insert("default".into(), vec!["rust".into(), "python".into()]);
    features.insert("rust".into(), vec!["debtscope-structure/rust".into()]);
    assert_eq!(
        forwarding_errors(&features, "pkg", "debtscope-structure", &grammars),
        ["pkg no ofrece la feature `python`"]
    );
    features.insert("python".into(), vec!["otra/python".into()]);
    assert_eq!(
        forwarding_errors(&features, "pkg", "debtscope-structure", &grammars),
        ["pkg: la feature `python` no activa `debtscope-structure/python`"]
    );
    features.insert("python".into(), vec!["debtscope-structure/python".into()]);
    features.insert("default".into(), vec!["rust".into()]);
    assert_eq!(
        forwarding_errors(&features, "pkg", "debtscope-structure", &grammars),
        ["pkg: `python` no está en las features por defecto"]
    );

    let workflow = "      matrix:\n        feature: [none, rust, swift]\n";
    assert_eq!(
        ci_errors(workflow, &grammars),
        [
            "la matriz de gramáticas de la CI no incluye `python`",
            "la matriz de gramáticas de la CI incluye `swift`, que no existe",
        ]
    );
    assert!(ci_errors("        feature: [none, rust, python]", &grammars).is_empty());
    assert_eq!(ci_grammar_matrix("sin matriz"), BTreeSet::new());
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

#[test]
fn req_21_the_example_and_the_dogfooding_workflows_analyze_with_full_history() {
    let root = workspace_root();
    let example = read(&root.join("examples/github-workflow.yml"));
    assert!(example.contains("fetch-depth: 0"));
    assert!(example.contains("sha256sum --check"));
    assert!(example.contains("debtscope report \"$RUNNER_TEMP/report.json\""));

    let dogfood = read(&root.join(".github/workflows/dogfood.yml"));
    assert!(dogfood.contains("fetch-depth: 0"));
    // Solo con cada versión (tras Release) o a mano, no en cada push.
    let trigger = dogfood.split("\nenv:").next().unwrap();
    assert!(trigger.contains("workflow_run:") && trigger.contains("workflows: [Release]"));
    assert!(trigger.contains("workflow_dispatch:"));
    assert!(!trigger.contains("\n  push:"));
    assert!(dogfood.contains("github.event.workflow_run.conclusion == 'success'"));
    assert!(dogfood.contains("cargo build --release --locked -p debtscope-cli"));
    assert!(dogfood.contains("debtscope analyze . --format json"));
    assert!(dogfood.contains("debtscope report"));
    // El informe no debe escribirse dentro del árbol que se analiza.
    assert!(dogfood.contains("> \"$RUNNER_TEMP/report.json\""));
    assert!(dogfood.contains("actions/upload-artifact"));
    // Pages puede no estar activado: ese trabajo no debe dar rojo.
    let deploy = dogfood.split("  deploy:").nth(1).expect("trabajo deploy");
    assert!(deploy.contains("continue-on-error: true"));
    assert!(
        !dogfood
            .split("  deploy:")
            .next()
            .unwrap()
            .contains("pages: write")
    );
}

#[test]
fn req_20_the_release_workflow_builds_three_targets_and_only_publish_can_write() {
    let release = read(&workspace_root().join(".github/workflows/release.yml"));
    for target in [
        "aarch64-apple-darwin",
        "x86_64-unknown-linux-gnu",
        "x86_64-pc-windows-msvc",
    ] {
        assert!(release.contains(target), "{target}");
    }
    assert!(release.contains("scripts/package-release.py"));
    assert!(release.contains("SHA256SUMS"));
    assert!(release.contains("--locked"));
    assert_eq!(release.matches("contents: write").count(), 1);
    let before_publish = release.split("  publish:").next().unwrap();
    assert!(!before_publish.contains("contents: write"));
    assert!(release.contains("permissions:\n  contents: read"));
}

#[test]
fn req_20_the_readme_explains_the_install_in_three_steps_and_with_cargo() {
    // README.md en inglés y su copia en español (ADR-0014).
    for (file, heading) in [
        ("README.md", "## Installation\n"),
        ("README.es.md", "## Instalación\n"),
    ] {
        let readme = read(&workspace_root().join(file));
        let install = readme
            .split(heading)
            .nth(1)
            .and_then(|s| s.split("\n## ").next())
            .unwrap_or_else(|| panic!("{file}: falta la sección {heading:?}"));
        for step in ["\n1. ", "\n2. ", "\n3. "] {
            assert!(install.contains(step), "{file}: {step:?}");
        }
        assert!(
            install.contains("cargo install --git https://github.com/MFMCode/debtscope --locked"),
            "{file}"
        );
        assert!(
            install.contains("SHA256SUMS") && install.contains("xattr"),
            "{file}"
        );
    }
}
