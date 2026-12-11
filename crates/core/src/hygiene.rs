//! Higiene del repositorio (REQ-16): una lista de comprobaciones de un punto cada una.
//!
//! [`evaluate`] es una función pura: recibe las rutas del repositorio y unos pocos datos ya
//! calculados (ecosistemas, manifiestos sin lockfile, un comprobador de `.gitignore` y los
//! archivos versionados) y no abre ningún archivo.

use std::collections::HashSet;

use serde::Serialize;

use crate::deps::Ecosystem;
use crate::exclude::{is_example_path, is_test_path};

/// Rutas que se citan, como máximo, en el `detail` de una comprobación que falla.
pub const MAX_LISTED_PATHS: usize = 10;

/// El resultado de una comprobación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Fail,
    NotApplicable,
}

/// Una comprobación: vale un punto si pasa; si no es aplicable, no cuenta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HygieneCheck {
    pub id: &'static str,
    pub status: CheckStatus,
    pub detail: String,
}

/// Lo que necesita [`evaluate`].
pub struct HygieneInput<'a> {
    /// Rutas de los archivos del repositorio que recorre el análisis, relativas y con `/`:
    /// los ocultos incluidos, pero no los que ignora `.gitignore` (ni el del usuario), ni
    /// `.git/`, ni las carpetas vendorizadas ni, salvo con `--hidden`, las cachés de
    /// herramientas.
    pub paths: &'a [String],
    /// Ecosistemas con algún manifiesto.
    pub ecosystems: &'a [Ecosystem],
    /// Cuántos manifiestos (Rust, Node, Python y Swift) deberían tener un lockfile.
    pub lockable: usize,
    /// Los que no lo tienen.
    pub lockless: &'a [String],
    /// Si las reglas reales de `.gitignore` ignoran una ruta.
    pub ignores: &'a dyn Fn(&str) -> bool,
    /// Archivos que Git versiona; `None` si no es un repositorio de Git o falta `git`.
    pub tracked: Option<&'a [String]>,
    /// Si `git` no pudo dar la lista aun siendo un repositorio (plazo agotado, lista
    /// enorme, fallo): no es lo mismo que «no aplicable», porque no permite dar por buena la
    /// comprobación.
    pub tracked_failed: bool,
}

/// La puntuación de higiene con su desglose.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HygieneReport {
    /// Comprobaciones que pasan.
    pub earned: u64,
    /// Comprobaciones aplicables.
    pub possible: u64,
    /// `earned / possible` en porcentaje con un decimal; 0,0 si no hay ninguna aplicable.
    pub percent: f64,
    pub checks: Vec<HygieneCheck>,
}

impl HygieneReport {
    pub fn new(checks: Vec<HygieneCheck>) -> Self {
        let earned = checks
            .iter()
            .filter(|check| check.status == CheckStatus::Pass)
            .count() as u64;
        let possible = checks
            .iter()
            .filter(|check| check.status != CheckStatus::NotApplicable)
            .count() as u64;
        let percent = if possible == 0 {
            0.0
        } else {
            (earned as f64 * 1000.0 / possible as f64).round() / 10.0
        };
        Self {
            earned,
            possible,
            percent,
            checks,
        }
    }
}

/// Las nueve comprobaciones, en el orden de la tabla de la spec.
pub fn evaluate(input: &HygieneInput<'_>) -> Vec<HygieneCheck> {
    vec![
        readme(input),
        license(input),
        contributing(input),
        security(input),
        tests(input),
        ci(input),
        gitignore(input),
        lockfiles(input),
        tracked_files(input),
    ]
}

fn check(id: &'static str, passes: bool, found: String, missing: String) -> HygieneCheck {
    HygieneCheck {
        id,
        status: if passes {
            CheckStatus::Pass
        } else {
            CheckStatus::Fail
        },
        detail: if passes { found } else { missing },
    }
}

/// Hasta [`MAX_LISTED_PATHS`] rutas separadas por comas y cuántas más hay.
fn list(paths: &[String]) -> String {
    let shown: Vec<&str> = paths
        .iter()
        .take(MAX_LISTED_PATHS)
        .map(String::as_str)
        .collect();
    let extra = paths.len().saturating_sub(MAX_LISTED_PATHS);
    if extra == 0 {
        shown.join(", ")
    } else {
        format!("{} and {extra} more", shown.join(", "))
    }
}

/// El nombre del archivo y su carpeta, si `path` está directamente en `dir` (`""` es la raíz).
fn name_in<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    if dir.is_empty() {
        (!path.contains('/')).then_some(path)
    } else {
        path.strip_prefix(dir)
            .and_then(|rest| rest.strip_prefix('/'))
            .filter(|name| !name.contains('/'))
    }
}

/// El primer archivo de `dirs` cuyo nombre cumple `matches`.
fn first_in<'a>(
    paths: &'a [String],
    dirs: &[&str],
    matches: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    paths
        .iter()
        .find(|path| {
            dirs.iter()
                .any(|dir| name_in(path, dir).is_some_and(&matches))
        })
        .map(String::as_str)
}

fn readme(input: &HygieneInput<'_>) -> HygieneCheck {
    let found = first_in(input.paths, &[""], |name| {
        let name = name.to_ascii_lowercase();
        matches!(
            name.as_str(),
            "readme" | "readme.md" | "readme.rst" | "readme.txt" | "readme.adoc"
        )
    });
    check(
        "readme",
        found.is_some(),
        found.unwrap_or_default().to_string(),
        "no README in the root".to_string(),
    )
}

fn license(input: &HygieneInput<'_>) -> HygieneCheck {
    let found = first_in(input.paths, &[""], |name| {
        let name = name.to_ascii_lowercase();
        ["license", "licence", "copying", "unlicense"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
    });
    check(
        "license",
        found.is_some(),
        found.unwrap_or_default().to_string(),
        "no LICENSE, LICENCE, COPYING or UNLICENSE in the root".to_string(),
    )
}

/// `stem` o `stem.<extensión>` sin distinguir mayúsculas.
fn has_stem(name: &str, stem: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == stem
        || name
            .strip_prefix(stem)
            .is_some_and(|rest| rest.starts_with('.') && rest.len() > 1)
}

fn contributing(input: &HygieneInput<'_>) -> HygieneCheck {
    let found = first_in(input.paths, &["", ".github", "docs"], |name| {
        has_stem(name, "contributing")
    });
    check(
        "contributing",
        found.is_some(),
        found.unwrap_or_default().to_string(),
        "no CONTRIBUTING in the root, .github/ or docs/".to_string(),
    )
}

fn security(input: &HygieneInput<'_>) -> HygieneCheck {
    let found = first_in(input.paths, &["", ".github", "docs"], |name| {
        name.eq_ignore_ascii_case("security.md")
    });
    check(
        "security",
        found.is_some(),
        found.unwrap_or_default().to_string(),
        "no SECURITY.md in the root, .github/ or docs/".to_string(),
    )
}

fn tests(input: &HygieneInput<'_>) -> HygieneCheck {
    let found = input.paths.iter().find(|path| is_test_path(path));
    check(
        "tests",
        found.is_some(),
        found.cloned().unwrap_or_default(),
        "no test folder or test files".to_string(),
    )
}

/// Archivos de integración continua en la raíz.
const CI_FILES: &[&str] = &[
    ".gitlab-ci.yml",
    "Jenkinsfile",
    "azure-pipelines.yml",
    ".travis.yml",
    "bitbucket-pipelines.yml",
];

fn ci(input: &HygieneInput<'_>) -> HygieneCheck {
    let found = input.paths.iter().find(|path| {
        CI_FILES.contains(&path.as_str())
            || path.as_str() == ".circleci/config.yml"
            || path.starts_with(".buildkite/")
            || name_in(path, ".github/workflows")
                .is_some_and(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
    });
    check(
        "ci",
        found.is_some(),
        found.cloned().unwrap_or_default(),
        "no CI configuration (GitHub Actions, GitLab, Jenkins, CircleCI, Azure, Travis, Bitbucket or Buildkite)"
            .to_string(),
    )
}

/// Los artefactos de cada ecosistema: basta con que se ignore uno de cada lista.
fn artifacts(ecosystem: Ecosystem) -> &'static [&'static str] {
    match ecosystem {
        Ecosystem::Rust => &["target/"],
        Ecosystem::Node => &["node_modules/"],
        Ecosystem::Python => &["__pycache__/", ".venv/"],
        Ecosystem::Gradle => &["build/", ".gradle/"],
        Ecosystem::Swift => &[".build/"],
    }
}

fn gitignore(input: &HygieneInput<'_>) -> HygieneCheck {
    if !input.paths.iter().any(|path| path == ".gitignore") {
        return check(
            "gitignore",
            false,
            String::new(),
            "no .gitignore in the root".to_string(),
        );
    }
    let mut missing = Vec::new();
    for ecosystem in input.ecosystems {
        let options = artifacts(*ecosystem);
        let ignored = options
            .iter()
            .any(|artifact| (input.ignores)(&format!("{artifact}probe")));
        if !ignored {
            missing.push(options.join(" or "));
        }
    }
    check(
        "gitignore",
        missing.is_empty(),
        ".gitignore ignores the build artifacts".to_string(),
        format!(".gitignore does not ignore: {}", missing.join(", ")),
    )
}

fn lockfiles(input: &HygieneInput<'_>) -> HygieneCheck {
    if input.lockable == 0 {
        return HygieneCheck {
            id: "lockfiles",
            status: CheckStatus::NotApplicable,
            detail: "no manifests that need a lockfile".to_string(),
        };
    }
    check(
        "lockfiles",
        input.lockless.is_empty(),
        format!("{} manifests, all with a lockfile", input.lockable),
        format!("manifests without a lockfile: {}", list(input.lockless)),
    )
}

/// Si el archivo versionado está dentro de una carpeta `target/` de Cargo: la que tiene
/// un `Cargo.toml` al lado. Una carpeta `target` cualquiera (`src/target/mod.rs`) no lo es.
fn in_cargo_target(path: &str, tracked: &HashSet<&str>) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    (0..parts.len().saturating_sub(1)).any(|at| {
        parts[at] == "target"
            && (at == 0 && tracked.contains("Cargo.toml")
                || at > 0
                    && tracked.contains(format!("{}/Cargo.toml", parts[..at].join("/")).as_str()))
    })
}

/// Si un archivo versionado no debería estarlo.
fn is_unwanted(path: &str, tracked: &HashSet<&str>) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let component = |wanted: &str| path.split('/').rev().skip(1).any(|part| part == wanted);
    let env = (name == ".env" || name.starts_with(".env.")) && !is_example_path(path);
    env || component("node_modules")
        || in_cargo_target(path, tracked)
        || component("__pycache__")
        || name.ends_with(".pyc")
        || name == ".DS_Store"
        || name.ends_with(".log")
        || [".pem", ".p12", ".keystore"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
        || matches!(name, "id_rsa" | "id_ed25519")
}

fn tracked_files(input: &HygieneInput<'_>) -> HygieneCheck {
    if input.tracked_failed {
        return HygieneCheck {
            id: "tracked_files",
            status: CheckStatus::Fail,
            detail: "could not read the list of files Git tracks (timeout or error)".to_string(),
        };
    }
    let Some(tracked) = input.tracked else {
        return HygieneCheck {
            id: "tracked_files",
            status: CheckStatus::NotApplicable,
            detail: "not a Git repository, or git is not available".to_string(),
        };
    };
    let known: HashSet<&str> = tracked.iter().map(String::as_str).collect();
    let unwanted: Vec<String> = tracked
        .iter()
        .filter(|path| is_unwanted(path, &known))
        .cloned()
        .collect();
    check(
        "tracked_files",
        unwanted.is_empty(),
        "Git tracks nothing that should be ignored".to_string(),
        format!("tracked by Git: {}", list(&unwanted)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|path| (*path).to_string()).collect()
    }

    fn run(
        files: &[&str],
        ecosystems: &[Ecosystem],
        lockless: &[&str],
        lockable: usize,
        ignored: &[&str],
        tracked: Option<&[&str]>,
    ) -> Vec<HygieneCheck> {
        let files = paths(files);
        let lockless = paths(lockless);
        let tracked = tracked.map(paths);
        let ignored: Vec<String> = paths(ignored);
        let ignores = move |path: &str| ignored.iter().any(|dir| path.starts_with(dir.as_str()));
        evaluate(&HygieneInput {
            paths: &files,
            ecosystems,
            lockable,
            lockless: &lockless,
            ignores: &ignores,
            tracked: tracked.as_deref(),
            tracked_failed: false,
        })
    }

    fn only(files: &[&str]) -> Vec<HygieneCheck> {
        run(files, &[], &[], 0, &[], None)
    }

    fn status(checks: &[HygieneCheck], id: &str) -> CheckStatus {
        checks.iter().find(|check| check.id == id).unwrap().status
    }

    fn detail<'a>(checks: &'a [HygieneCheck], id: &str) -> &'a str {
        &checks.iter().find(|check| check.id == id).unwrap().detail
    }

    #[test]
    fn req_16_the_nine_checks_come_in_the_order_of_the_spec() {
        let ids: Vec<_> = only(&[]).iter().map(|check| check.id).collect();
        assert_eq!(
            ids,
            [
                "readme",
                "license",
                "contributing",
                "security",
                "tests",
                "ci",
                "gitignore",
                "lockfiles",
                "tracked_files"
            ]
        );
    }

    #[test]
    fn req_16_readme_and_license_are_looked_for_in_the_root_in_any_case() {
        for readme in [
            "README",
            "README.md",
            "readme.md",
            "Readme.RST",
            "README.txt",
            "README.adoc",
        ] {
            assert_eq!(
                status(&only(&[readme]), "readme"),
                CheckStatus::Pass,
                "{readme}"
            );
        }
        for not_readme in [
            "docs/README.md",
            "README.markdown",
            "READMEFIRST",
            "notes.md",
        ] {
            assert_eq!(
                status(&only(&[not_readme]), "readme"),
                CheckStatus::Fail,
                "{not_readme}"
            );
        }
        for license in [
            "LICENSE",
            "LICENSE-MIT",
            "license.md",
            "LICENCE",
            "COPYING",
            "UNLICENSE",
        ] {
            assert_eq!(
                status(&only(&[license]), "license"),
                CheckStatus::Pass,
                "{license}"
            );
        }
        for not_license in ["docs/LICENSE", "licenses/MIT", "NOTICE"] {
            assert_eq!(
                status(&only(&[not_license]), "license"),
                CheckStatus::Fail,
                "{not_license}"
            );
        }
        assert_eq!(detail(&only(&["README.md"]), "readme"), "README.md");
        assert_eq!(detail(&only(&[]), "readme"), "no README in the root");
    }

    #[test]
    fn req_16_contributing_and_security_are_looked_for_in_the_root_github_and_docs() {
        for file in [
            "CONTRIBUTING.md",
            ".github/CONTRIBUTING.md",
            "docs/contributing.rst",
            "CONTRIBUTING",
        ] {
            assert_eq!(
                status(&only(&[file]), "contributing"),
                CheckStatus::Pass,
                "{file}"
            );
        }
        for file in ["SECURITY.md", ".github/SECURITY.md", "docs/security.md"] {
            assert_eq!(
                status(&only(&[file]), "security"),
                CheckStatus::Pass,
                "{file}"
            );
        }
        for file in [
            "src/CONTRIBUTING.md",
            "CONTRIBUTING.",
            "CONTRIBUTINGS.md",
            "github/CONTRIBUTING.md",
        ] {
            assert_eq!(
                status(&only(&[file]), "contributing"),
                CheckStatus::Fail,
                "{file}"
            );
        }
        for file in ["src/SECURITY.md", "SECURITY.txt", "SECURITY"] {
            assert_eq!(
                status(&only(&[file]), "security"),
                CheckStatus::Fail,
                "{file}"
            );
        }
    }

    #[test]
    fn req_16_tests_use_the_same_patterns_as_the_secrets() {
        for file in [
            "tests/a.rs",
            "src/foo_test.go",
            "a.spec.js",
            "src/FooTest.java",
        ] {
            assert_eq!(status(&only(&[file]), "tests"), CheckStatus::Pass, "{file}");
        }
        for file in ["src/main.rs", "latest/a.rs", "contest.rs"] {
            assert_eq!(status(&only(&[file]), "tests"), CheckStatus::Fail, "{file}");
        }
    }

    #[test]
    fn req_16_continuous_integration_is_any_of_the_known_files() {
        for file in [
            ".github/workflows/ci.yml",
            ".github/workflows/release.yaml",
            ".gitlab-ci.yml",
            "Jenkinsfile",
            ".circleci/config.yml",
            "azure-pipelines.yml",
            ".travis.yml",
            "bitbucket-pipelines.yml",
            ".buildkite/pipeline.yml",
        ] {
            assert_eq!(status(&only(&[file]), "ci"), CheckStatus::Pass, "{file}");
        }
        for file in [
            ".github/workflows/notes.md",
            ".github/workflows/sub/ci.yml",
            "ci.yml",
            "src/.gitlab-ci.yml",
            ".github/ci.yml",
            ".circleci/other.yml",
        ] {
            assert_eq!(status(&only(&[file]), "ci"), CheckStatus::Fail, "{file}");
        }
    }

    #[test]
    fn req_16_gitignore_must_exist_and_ignore_the_artifact_of_each_ecosystem() {
        let files = [".gitignore"];
        let ecosystems = [Ecosystem::Rust, Ecosystem::Node];
        let none = run(&files, &ecosystems, &[], 0, &[], None);
        assert_eq!(status(&none, "gitignore"), CheckStatus::Fail);
        assert_eq!(
            detail(&none, "gitignore"),
            ".gitignore does not ignore: target/, node_modules/"
        );
        let half = run(&files, &ecosystems, &[], 0, &["target/"], None);
        assert_eq!(
            detail(&half, "gitignore"),
            ".gitignore does not ignore: node_modules/"
        );
        let all = run(
            &files,
            &ecosystems,
            &[],
            0,
            &["target/", "node_modules/"],
            None,
        );
        assert_eq!(status(&all, "gitignore"), CheckStatus::Pass);
        let missing_file = run(
            &[],
            &ecosystems,
            &[],
            0,
            &["target/", "node_modules/"],
            None,
        );
        assert_eq!(status(&missing_file, "gitignore"), CheckStatus::Fail);
        assert_eq!(
            detail(&missing_file, "gitignore"),
            "no .gitignore in the root"
        );
    }

    #[test]
    fn req_16_one_artifact_of_the_options_is_enough_and_no_ecosystem_needs_none() {
        let files = [".gitignore"];
        let python = run(&files, &[Ecosystem::Python], &[], 0, &[".venv/"], None);
        assert_eq!(status(&python, "gitignore"), CheckStatus::Pass);
        let python = run(
            &files,
            &[Ecosystem::Python],
            &[],
            0,
            &["__pycache__/"],
            None,
        );
        assert_eq!(status(&python, "gitignore"), CheckStatus::Pass);
        let gradle = run(&files, &[Ecosystem::Gradle], &[], 0, &[".gradle/"], None);
        assert_eq!(status(&gradle, "gitignore"), CheckStatus::Pass);
        let swift = run(&files, &[Ecosystem::Swift], &[], 0, &[], None);
        assert_eq!(
            detail(&swift, "gitignore"),
            ".gitignore does not ignore: .build/"
        );
        let nothing = run(&files, &[], &[], 0, &[], None);
        assert_eq!(status(&nothing, "gitignore"), CheckStatus::Pass);
    }

    #[test]
    fn req_16_lockfiles_pass_fail_or_do_not_apply() {
        let na = run(&[], &[], &[], 0, &[], None);
        assert_eq!(status(&na, "lockfiles"), CheckStatus::NotApplicable);
        let pass = run(&[], &[], &[], 3, &[], None);
        assert_eq!(status(&pass, "lockfiles"), CheckStatus::Pass);
        let fail = run(&[], &[], &["web/package.json", "Cargo.toml"], 3, &[], None);
        assert_eq!(status(&fail, "lockfiles"), CheckStatus::Fail);
        assert_eq!(
            detail(&fail, "lockfiles"),
            "manifests without a lockfile: web/package.json, Cargo.toml"
        );
    }

    #[test]
    fn req_16_tracked_files_are_not_applicable_without_git() {
        let none = run(&[], &[], &[], 0, &[], None);
        assert_eq!(status(&none, "tracked_files"), CheckStatus::NotApplicable);
    }

    #[test]
    fn req_16_tracked_files_flag_secrets_dependencies_builds_and_junk() {
        for tracked in [
            ".env",
            "app/.env",
            ".env.local",
            ".env.production",
            "node_modules/x/index.js",
            "web/node_modules/a.js",
            "target/debug/a",
            "crates/x/target/debug/a",
            "pkg/__pycache__/a.cpython.pyc",
            "a.pyc",
            ".DS_Store",
            "sub/.DS_Store",
            "debug.log",
            "keys/server.pem",
            "a.p12",
            "release.keystore",
            "id_rsa",
            ".ssh/id_ed25519",
        ] {
            let checks = run(
                &[],
                &[],
                &[],
                0,
                &[],
                Some(&["src/main.rs", "Cargo.toml", "crates/x/Cargo.toml", tracked]),
            );
            assert_eq!(
                status(&checks, "tracked_files"),
                CheckStatus::Fail,
                "{tracked}"
            );
            assert_eq!(
                detail(&checks, "tracked_files"),
                format!("tracked by Git: {tracked}")
            );
        }
    }

    #[test]
    fn req_16_examples_and_look_alikes_are_not_flagged() {
        for tracked in [
            ".env.example",
            ".env.sample",
            ".env.template",
            "config/.env.example",
            "src/main.rs",
            "target.rs",
            "mytarget/a.rs",
            "node_modules.md",
            "environment.rs",
            "id_rsa.pub",
            "a.pem.txt",
            "logs/readme.md",
            "catalog.logic",
            "target",
            "src/target/mod.rs",
            "web/target/index.ts",
        ] {
            let checks = run(&[], &[], &[], 0, &[], Some(&[tracked]));
            assert_eq!(
                status(&checks, "tracked_files"),
                CheckStatus::Pass,
                "{tracked}"
            );
        }
    }

    #[test]
    fn req_16_a_failing_check_lists_at_most_ten_paths_and_counts_the_rest() {
        let many: Vec<String> = (0..13).map(|i| format!("logs/{i:02}.log")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        let checks = run(&[], &[], &[], 0, &[], Some(&refs));
        let text = detail(&checks, "tracked_files");
        assert!(text.ends_with("logs/09.log and 3 more"), "{text}");
        assert!(!text.contains("logs/10.log"));
        let exactly: Vec<&str> = refs[..10].to_vec();
        let checks = run(&[], &[], &[], 0, &[], Some(&exactly));
        assert!(!detail(&checks, "tracked_files").contains("more"));
    }

    #[test]
    fn req_16_the_score_counts_applicable_checks_and_rounds_to_one_decimal() {
        let check = |status| HygieneCheck {
            id: "x",
            status,
            detail: String::new(),
        };
        let report = HygieneReport::new(vec![
            check(CheckStatus::Pass),
            check(CheckStatus::Pass),
            check(CheckStatus::Fail),
            check(CheckStatus::NotApplicable),
        ]);
        assert_eq!((report.earned, report.possible), (2, 3));
        assert!((report.percent - 66.7).abs() < 1e-9);
        let all = HygieneReport::new(vec![check(CheckStatus::Pass); 9]);
        assert_eq!((all.earned, all.possible, all.percent), (9, 9, 100.0));
        let none = HygieneReport::new(vec![check(CheckStatus::NotApplicable)]);
        assert_eq!((none.earned, none.possible, none.percent), (0, 0, 0.0));
        let empty = HygieneReport::new(Vec::new());
        assert_eq!((empty.possible, empty.percent), (0, 0.0));
        let third = HygieneReport::new(vec![
            check(CheckStatus::Pass),
            check(CheckStatus::Fail),
            check(CheckStatus::Fail),
        ]);
        assert!((third.percent - 33.3).abs() < 1e-9);
    }

    #[test]
    fn req_16_the_report_serializes_with_stable_names() {
        let report = HygieneReport::new(vec![
            HygieneCheck {
                id: "readme",
                status: CheckStatus::Pass,
                detail: "README.md".to_string(),
            },
            HygieneCheck {
                id: "lockfiles",
                status: CheckStatus::NotApplicable,
                detail: "x".to_string(),
            },
        ]);
        let value = serde_json::to_value(&report).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "earned": 1, "possible": 1, "percent": 100.0,
                "checks": [
                    {"id": "readme", "status": "pass", "detail": "README.md"},
                    {"id": "lockfiles", "status": "not_applicable", "detail": "x"}
                ]
            })
        );
        assert_eq!(serde_json::to_value(CheckStatus::Fail).unwrap(), "fail");
    }

    #[test]
    fn req_16_a_failed_listing_is_a_fail_not_a_not_applicable() {
        let files: Vec<String> = Vec::new();
        let ignores = |_: &str| false;
        let checks = evaluate(&HygieneInput {
            paths: &files,
            ecosystems: &[],
            lockable: 0,
            lockless: &[],
            ignores: &ignores,
            tracked: None,
            tracked_failed: true,
        });
        assert_eq!(status(&checks, "tracked_files"), CheckStatus::Fail);
        assert!(detail(&checks, "tracked_files").contains("could not read"));
        let report = HygieneReport::new(checks);
        assert!(report.possible >= 1);
    }

    #[test]
    fn req_16_a_target_folder_is_cargos_only_beside_a_cargo_manifest() {
        let beside = run(&[], &[], &[], 0, &[], Some(&["Cargo.toml", "target/a"]));
        assert_eq!(status(&beside, "tracked_files"), CheckStatus::Fail);
        let nested = run(
            &[],
            &[],
            &[],
            0,
            &[],
            Some(&["app/Cargo.toml", "app/target/a"]),
        );
        assert_eq!(status(&nested, "tracked_files"), CheckStatus::Fail);
        let elsewhere = run(&[], &[], &[], 0, &[], Some(&["Cargo.toml", "app/target/a"]));
        assert_eq!(status(&elsewhere, "tracked_files"), CheckStatus::Pass);
    }
}
