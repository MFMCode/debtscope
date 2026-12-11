//! La higiene de punta a punta (REQ-16): repositorios de Git reales y reglas reales de
//! `.gitignore`.

mod common;

use common::run;
use debtscope_history::testing::TestRepo;
use serde_json::Value;

const ANA: (&str, &str) = ("Ana", "ana@example.com");

fn hygiene(repo: &TestRepo) -> Value {
    let result = run(
        &[
            "analyze",
            repo.path().to_str().unwrap(),
            "--no-history",
            "--format",
            "json",
        ],
        None,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    serde_json::from_str::<Value>(&result.stdout).unwrap()["hygiene"].clone()
}

fn check<'a>(hygiene: &'a Value, id: &str) -> (&'a str, &'a str) {
    let found = hygiene["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["id"] == id)
        .unwrap();
    (
        found["status"].as_str().unwrap(),
        found["detail"].as_str().unwrap(),
    )
}

#[test]
fn req_16_a_tidy_repository_passes_every_check() {
    let repo = TestRepo::init();
    repo.write("README.md", "# demo\n");
    repo.write("LICENSE", "MIT\n");
    repo.write("CONTRIBUTING.md", "how\n");
    repo.write(".github/SECURITY.md", "report\n");
    repo.write(".github/workflows/ci.yml", "on: push\n");
    repo.write("tests/it.rs", "#[test] fn t() {}\n");
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\n[dependencies]\nserde = \"1\"\n",
    );
    repo.write(
        "Cargo.lock",
        "version = 4\n[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\n",
    );
    repo.write(".gitignore", "/target\n");
    repo.commit(1_700_000_000, ANA, "first");
    let report = hygiene(&repo);
    assert_eq!(report["possible"], 9);
    assert_eq!(report["earned"], 9, "{report}");
    assert_eq!(report["percent"], 100.0);
}

#[test]
fn req_16_things_git_should_not_track_fail_the_check_but_an_example_does_not() {
    let repo = TestRepo::init();
    repo.write(".env", "A=1\n");
    repo.write(".env.example", "A=\n");
    repo.write(".DS_Store", "x");
    repo.write("node_modules/x/index.js", "x");
    repo.write("src/main.rs", "fn main() {}\n");
    repo.commit(1_700_000_000, ANA, "first");
    let report = hygiene(&repo);
    let (status, detail) = check(&report, "tracked_files");
    assert_eq!(status, "fail");
    for tracked in [".env", ".DS_Store", "node_modules/x/index.js"] {
        assert!(detail.contains(tracked), "{detail}");
    }
    assert!(!detail.contains(".env.example"), "{detail}");
}

#[test]
fn req_16_without_git_the_tracked_files_check_does_not_apply() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(dir.path().join("a.rs"), "fn a() {}\n").unwrap();
    let result = run(
        &[
            "analyze",
            dir.path().to_str().unwrap(),
            "--no-history",
            "--format",
            "json",
        ],
        None,
    );
    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(
        check(&report["hygiene"], "tracked_files").0,
        "not_applicable"
    );
}

#[test]
fn req_16_the_gitignore_is_judged_by_its_real_rules_not_by_its_text() {
    let ecosystems = |gitignore: &str| {
        let repo = TestRepo::init();
        repo.write("Cargo.toml", "[package]\nname = \"a\"\n");
        repo.write("web/package.json", "{}");
        repo.write(".gitignore", gitignore);
        repo.commit(1_700_000_000, ANA, "first");
        let report = hygiene(&repo);
        let (status, detail) = check(&report, "gitignore");
        (status.to_string(), detail.to_string())
    };
    // El texto menciona `target` y `node_modules`, pero una negación vuelve a incluirlos.
    let (status, detail) = ecosystems("target/\nnode_modules/\n!target/\n");
    assert_eq!(status, "fail");
    assert!(
        detail.contains("target/") && !detail.contains("node_modules"),
        "{detail}"
    );
    // Una regla de subcarpeta no cubre la raíz.
    let (status, _) = ecosystems("web/target/\nweb/node_modules/\n");
    assert_eq!(status, "fail");
    // Reglas equivalentes escritas de otra forma sí cuentan.
    for gitignore in [
        "/target\nnode_modules\n",
        "target\n**/node_modules/\n",
        "# c\ntarget/\n\nnode_modules/\n",
    ] {
        let (status, detail) = ecosystems(gitignore);
        assert_eq!(status, "pass", "{gitignore}: {detail}");
    }
}

#[test]
fn req_16_a_manifest_without_a_lockfile_fails_the_lockfiles_check_with_its_path() {
    let repo = TestRepo::init();
    repo.write("web/package.json", "{\"dependencies\": {\"a\": \"1\"}}");
    repo.write("svc/requirements.txt", "flask==2.0.1\n");
    repo.commit(1_700_000_000, ANA, "first");
    let report = hygiene(&repo);
    let (status, detail) = check(&report, "lockfiles");
    assert_eq!(status, "fail");
    assert_eq!(detail, "manifests without a lockfile: web/package.json");
}

#[test]
fn req_16_dependencies_secrets_and_hygiene_are_identical_with_any_number_of_jobs() {
    let repo = TestRepo::init();
    for i in 0..40 {
        repo.write(
            &format!("pkg{i}/package.json"),
            &format!("{{\"dependencies\": {{\"a{i}\": \"^1\"}}}}"),
        );
        repo.write(
            &format!("pkg{i}/Cargo.toml"),
            &format!("[package]\nname = \"p{i}\"\n[dependencies]\nserde = \"1\"\n"),
        );
        repo.write(
            &format!("cfg{i}/.env"),
            &format!(
                "api_key = \"{}\"\n",
                "aB3dE5gH7jK9mN1pQ3sT5vW7yZ2bD4f"
                    .chars()
                    .cycle()
                    .skip(i)
                    .take(32)
                    .collect::<String>()
            ),
        );
    }
    repo.write("README.md", "# x\n");
    repo.write("bad/package.json", "{");
    repo.commit(1_700_000_000, ANA, "first");
    let path = repo.path().to_str().unwrap();
    let report = |jobs: &str| {
        let result = run(
            &[
                "analyze",
                path,
                "--no-history",
                "--format",
                "json",
                "--jobs",
                jobs,
            ],
            None,
        );
        assert_eq!(result.code, 0, "{}", result.stderr);
        let value: Value = serde_json::from_str(&result.stdout).unwrap();
        (
            value["dependencies"].clone(),
            value["secrets"].clone(),
            value["hygiene"].clone(),
        )
    };
    let one = report("1");
    assert_eq!(one.0["manifests"].as_array().unwrap().len(), 80);
    assert_eq!(one.1["summary"]["total"], 40);
    assert_eq!(one, report("8"));
    assert_eq!(one, report("3"));
    let terminal =
        |jobs: &str| run(&["analyze", path, "--no-history", "--jobs", jobs], None).stdout;
    assert_eq!(terminal("1"), terminal("8"));
}
