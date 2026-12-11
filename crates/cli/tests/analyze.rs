//! Pruebas de extremo a extremo del subcomando `analyze`: ejecutan el binario.

mod common;

use std::fs;
use std::path::Path;

#[cfg(all(feature = "rust", feature = "python"))]
use common::VERSION;
use common::run;
#[cfg(unix)]
use common::run_with_env;
use serde_json::{Value, json};
use tempfile::TempDir;

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn small_tree() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "a.rs",
        "fn a(c: bool) { if c { } }\n// TODO: x\n",
    );
    write(dir.path(), "b.py", "# c\n");
    dir
}

fn path_of(dir: &TempDir) -> &str {
    dir.path().to_str().unwrap()
}

// Usa archivos de Rust y de Python: solo vale con esas gramáticas compiladas.
#[test]
#[cfg(all(feature = "rust", feature = "python"))]
fn req_04_analyze_prints_the_json_report_of_a_directory() {
    let dir = small_tree();
    let result = run(&["analyze", path_of(&dir), "--format", "json"], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(
        result.stderr,
        "note: history not available: not a git repository\n"
    );

    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(
        report,
        json!({
            "schema_version": 4,
            "tool": {"name": "debtscope", "version": VERSION},
            "summary": {
                "files": 2, "skipped_files": 0, "unrecognized_files": 0, "code": 1, "comments": 2, "blank": 0,
                "complexity": {"structural_files": 2, "approximate_files": 0, "structural_percent": 100.0, "partial_files": 0}
            },
            "languages": [
                {"name": "Rust", "files": 1, "code": 1, "comments": 1, "blank": 0},
                {"name": "Python", "files": 1, "code": 0, "comments": 1, "blank": 0}
            ],
            "directories": [{"path": ".", "files": 2, "code": 1, "comments": 2, "blank": 0}],
            "files": [
                {"path": "a.rs", "language": "Rust", "code": 1, "comments": 1, "blank": 0,
                 "complexity": {"kind": "structural", "value": 1, "functions": 1,
                                "worst": {"name": "a", "line": 1, "value": 1, "lines": 1, "max_nesting": 1}, "partial": false}},
                {"path": "b.py", "language": "Python", "code": 0, "comments": 1, "blank": 0,
                 "complexity": {"kind": "structural", "value": 0, "functions": 0, "worst": null, "partial": false}}
            ],
            "top_functions": [{"path": "a.rs", "name": "a", "line": 1, "value": 1, "lines": 1, "max_nesting": 1}],
            "markers": [{"path": "a.rs", "line": 2, "kind": "todo", "text": "TODO: x"}],
            "skipped": [],
            "dependencies": {"manifests": [], "lockfiles": [], "errors": [], "summary": {"ecosystems": [], "errors": 0}},
            "secrets": {"summary": {"total": 0, "high": 0, "medium": 0, "low": 0, "suppressed": 0, "files_scanned": 2}, "findings": []},
            "hygiene": {"earned": 0, "possible": 7, "percent": 0.0, "checks": [
                {"id": "readme", "status": "fail", "detail": "no README in the root"},
                {"id": "license", "status": "fail", "detail": "no LICENSE, LICENCE, COPYING or UNLICENSE in the root"},
                {"id": "contributing", "status": "fail", "detail": "no CONTRIBUTING in the root, .github/ or docs/"},
                {"id": "security", "status": "fail", "detail": "no SECURITY.md in the root, .github/ or docs/"},
                {"id": "tests", "status": "fail", "detail": "no test folder or test files"},
                {"id": "ci", "status": "fail", "detail": "no CI configuration (GitHub Actions, GitLab, Jenkins, CircleCI, Azure, Travis, Bitbucket or Buildkite)"},
                {"id": "gitignore", "status": "fail", "detail": "no .gitignore in the root"},
                {"id": "lockfiles", "status": "not_applicable", "detail": "no manifests that need a lockfile"},
                {"id": "tracked_files", "status": "not_applicable", "detail": "not a Git repository, or git is not available"}
            ]},
            "history": {"status": "unavailable", "reason": "not_a_repository"}
        })
    );
}

#[cfg(unix)]
#[test]
fn req_01_the_global_gitignore_of_the_user_is_respected() {
    let tree = TempDir::new().unwrap();
    write(tree.path(), "visible.rs", "fn a() {}\n");
    write(tree.path(), "global_ignorado.rs", "fn b() {}\n");

    let analyzed_with_home = |home: &Path| -> Vec<String> {
        let config = home.join(".config");
        let result = run_with_env(
            &["analyze", path_of(&tree), "-f", "json"],
            None,
            &[("HOME", home), ("XDG_CONFIG_HOME", &config)],
        );
        assert_eq!(result.code, 0, "{}", result.stderr);
        let report: Value = serde_json::from_str(&result.stdout).unwrap();
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| file["path"].as_str().unwrap().to_string())
            .collect()
    };

    let without_config = TempDir::new().unwrap();
    assert_eq!(
        analyzed_with_home(without_config.path()),
        ["global_ignorado.rs", "visible.rs"]
    );

    let with_config = TempDir::new().unwrap();
    write(
        with_config.path(),
        ".config/git/ignore",
        "global_ignorado.rs\n",
    );
    assert_eq!(analyzed_with_home(with_config.path()), ["visible.rs"]);
}

#[test]
#[cfg(all(feature = "rust", feature = "python"))]
fn req_04_the_default_format_is_the_terminal_table() {
    let dir = small_tree();
    let result = run(&["analyze", path_of(&dir)], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let expected = format!(
        "\
debtscope {VERSION}

Language  Files  Code  Comments  Blank
--------  -----  ----  --------  -----
Rust          1     1         1      0
Python        1     0         1      0
--------  -----  ----  --------  -----
Total         2     1         2      0

Markers: 1 TODO
Skipped files: none
Unrecognized files: 0

Cognitive complexity: 100.0 % of code files analyzed structurally (0 partial)
Most complex functions
Value  Location  Function
-----  --------  --------
    1  a.rs:1    a

Secrets: 0 found (0 high, 0 medium, 0 low), 0 suppressed, 2 files scanned

Hygiene: 0 of 7 checks pass (0.0 %)
Status          Check          Detail
--------------  -------------  ------------------------------------------------------------------------------------------------------
fail            readme         no README in the root
fail            license        no LICENSE, LICENCE, COPYING or UNLICENSE in the root
fail            contributing   no CONTRIBUTING in the root, .github/ or docs/
fail            security       no SECURITY.md in the root, .github/ or docs/
fail            tests          no test folder or test files
fail            ci             no CI configuration (GitHub Actions, GitLab, Jenkins, CircleCI, Azure, Travis, Bitbucket or Buildkite)
fail            gitignore      no .gitignore in the root
not_applicable  lockfiles      no manifests that need a lockfile
not_applicable  tracked_files  not a Git repository, or git is not available

History: unavailable (not a git repository)
"
    );
    assert_eq!(result.stdout, expected);
}

#[test]
fn req_01_the_path_defaults_to_the_current_directory() {
    let dir = small_tree();
    let result = run(&["analyze", "--format", "json"], Some(dir.path()));
    assert_eq!(result.code, 0, "{}", result.stderr);
    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(report["summary"]["files"], json!(2));
}

#[test]
fn req_13_the_report_lists_the_dependencies_of_the_manifests_in_json_and_terminal() {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n[dependencies]\nserde = \"1\"\n",
    );
    write(
        dir.path(),
        "Cargo.lock",
        "version = 3\n[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\ndependencies = [\"serde\"]\n\
         [[package]]\nname = \"serde\"\nversion = \"1.0.2\"\n",
    );
    write(dir.path(), "web/package.json", "{ broken");

    let json = run(&["analyze", path_of(&dir), "--format", "json"], None);
    assert_eq!(json.code, 0, "{}", json.stderr);
    let report: Value = serde_json::from_str(&json.stdout).unwrap();
    let dependencies = &report["dependencies"];
    assert_eq!(dependencies["manifests"][0]["path"], json!("Cargo.toml"));
    assert_eq!(
        dependencies["manifests"][0]["lockfile"],
        json!("Cargo.lock")
    );
    assert_eq!(
        dependencies["manifests"][0]["declared"][0]["resolved"],
        json!("1.0.2")
    );
    assert_eq!(
        dependencies["errors"],
        json!([{"path": "web/package.json", "reason": "malformed", "detail": "line 1, column 3"}])
    );

    let terminal = run(&["analyze", path_of(&dir)], None);
    assert_eq!(terminal.code, 0, "{}", terminal.stderr);
    assert!(
        terminal
            .stdout
            .contains("Dependencies: 1 manifests, 1 errors"),
        "{}",
        terminal.stdout
    );
    assert!(
        terminal.stdout.contains("web/package.json (malformed"),
        "{}",
        terminal.stdout
    );
}

#[test]
fn req_04_the_json_output_has_no_absolute_paths() {
    let dir = small_tree();
    let result = run(&["analyze", path_of(&dir), "--format", "json"], None);
    assert!(!result.stdout.contains(path_of(&dir)));
    assert!(
        !result.stdout.contains(
            &dir.path()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string()
        )
    );
}

#[test]
fn req_05_the_report_is_identical_for_any_number_of_jobs() {
    let dir = TempDir::new().unwrap();
    for i in 0..300 {
        let extension = ["rs", "py", "md", "js", "txt"][i % 5];
        let content = format!("// c{i}\nfn f{i}() {{}}\n\n/* TODO {i} */\n");
        write(
            dir.path(),
            &format!("d{}/s{}/f{i}.{extension}", i % 7, i % 3),
            &content,
        );
    }
    let one = run(
        &["analyze", path_of(&dir), "-f", "json", "--jobs", "1"],
        None,
    );
    let eight = run(&["analyze", path_of(&dir), "-f", "json", "-j", "8"], None);
    assert_eq!((one.code, eight.code), (0, 0));
    assert_eq!(one.stdout, eight.stdout);
}

#[test]
#[cfg(all(
    feature = "rust",
    feature = "python",
    feature = "typescript",
    feature = "javascript"
))]
fn req_11_the_complexity_in_the_output_follows_the_schema_and_ignores_the_number_of_jobs() {
    let dir = TempDir::new().unwrap();
    // 40 archivos por lenguaje con grammar, 20 scripts de shell y 10 documentos.
    for i in 0..40 {
        write(
            dir.path(),
            &format!("r/f{i}.rs"),
            &format!("fn f{i}(c: bool) {{ if c {{ if c {{ }} }} }}\n"),
        );
        write(
            dir.path(),
            &format!("p/f{i}.py"),
            &format!("def f{i}(c):\n    if c:\n        pass\n"),
        );
        write(
            dir.path(),
            &format!("t/f{i}.ts"),
            &format!("function f{i}(c: boolean) {{ return c ? 1 : 2; }}\n"),
        );
        write(
            dir.path(),
            &format!("j/f{i}.js"),
            &format!("function f{i}(c) {{ if (c && c) {{ }} }}\n"),
        );
    }
    for i in 0..20 {
        write(
            dir.path(),
            &format!("s/run{i}.sh"),
            "if true; then echo a; fi\n",
        );
    }
    for i in 0..10 {
        write(dir.path(), &format!("docs/d{i}.md"), "# titulo\n");
    }
    // Un archivo con errores de sintaxis.
    write(
        dir.path(),
        "r/broken.rs",
        "fn ok(c: bool) { if c { } }\nfn bad( {\n",
    );

    let one = run(
        &["analyze", path_of(&dir), "-f", "json", "--jobs", "1"],
        None,
    );
    let eight = run(
        &["analyze", path_of(&dir), "-f", "json", "--jobs", "8"],
        None,
    );
    assert_eq!((one.code, eight.code), (0, 0), "{}", one.stderr);
    assert_eq!(one.stdout, eight.stdout);

    let report: Value = serde_json::from_str(&one.stdout).unwrap();
    let schema_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/report-schema.json");
    let schema: Value = serde_json::from_str(&fs::read_to_string(schema_path).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = validator
        .iter_errors(&report)
        .map(|e| e.to_string())
        .collect();
    assert!(
        errors.is_empty(),
        "no cumple el esquema:\n{}",
        errors.join("\n")
    );

    assert_eq!(report["schema_version"], json!(4));
    // 161 archivos de código con gramática, 20 de shell sin ella; los 10 .md no cuentan.
    assert_eq!(
        report["summary"]["complexity"],
        json!({"structural_files": 161, "approximate_files": 20,
               "structural_percent": 89.0, "partial_files": 1})
    );
    let file = |path: &str| {
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == path)
            .unwrap()
            .clone()
    };
    assert_eq!(file("r/f7.rs")["complexity"]["value"], json!(3));
    assert_eq!(file("p/f7.py")["complexity"]["value"], json!(1));
    assert_eq!(file("t/f7.ts")["complexity"]["value"], json!(1));
    assert_eq!(file("j/f7.js")["complexity"]["value"], json!(2));
    assert_eq!(
        file("s/run3.sh")["complexity"],
        json!({"kind": "approximate", "value": 1, "reason": "no_grammar"})
    );
    assert_eq!(file("r/broken.rs")["complexity"]["partial"], json!(true));
    assert!(file("docs/d1.md").get("complexity").is_none());
    // Las 20 más complejas son las funciones de Rust con valor 3, por ruta.
    let top = report["top_functions"].as_array().unwrap();
    assert_eq!(top.len(), 20);
    assert!(
        top.iter()
            .all(|f| f["value"] == json!(3) && f["path"].as_str().unwrap().starts_with("r/f"))
    );
}

/// Vale con cualquier combinación de gramáticas: cada archivo sale `structural`
/// si su gramática está compilada y `approximate` con `feature_disabled` si no.
#[test]
fn req_10_the_binary_reports_each_grammar_as_structural_or_disabled_by_its_feature() {
    let dir = TempDir::new().unwrap();
    let cases = [
        (
            "a.rs",
            "fn a(c: bool) { if c { } }\n",
            cfg!(feature = "rust"),
        ),
        (
            "a.py",
            "def a(c):\n    if c:\n        pass\n",
            cfg!(feature = "python"),
        ),
        (
            "a.ts",
            "function a(c: boolean) { if (c) { } }\n",
            cfg!(feature = "typescript"),
        ),
        (
            "a.tsx",
            "function a(c: boolean) { if (c) { } }\n",
            cfg!(feature = "typescript"),
        ),
        (
            "a.js",
            "function a(c) { if (c) { } }\n",
            cfg!(feature = "javascript"),
        ),
        (
            "A.java",
            "class A { void a(boolean c) { if (c) { } } }\n",
            cfg!(feature = "java"),
        ),
        (
            "a.kt",
            "fun a(c: Boolean) {\n    if (c) { }\n}\n",
            cfg!(feature = "kotlin"),
        ),
        (
            "a.swift",
            "func a(_ c: Bool) {\n    if c { }\n}\n",
            cfg!(feature = "swift"),
        ),
        ("a.sh", "if true; then :; fi\n", false),
    ];
    for (name, content, _) in cases {
        write(dir.path(), name, content);
    }
    let result = run(
        &["analyze", path_of(&dir), "-f", "json", "--no-history"],
        None,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    for (name, _, enabled) in cases {
        let file = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == name)
            .unwrap();
        let complexity = &file["complexity"];
        match (name, enabled) {
            ("a.sh", _) => assert_eq!(complexity["reason"], json!("no_grammar"), "{name}"),
            (_, true) => {
                assert_eq!(complexity["kind"], json!("structural"), "{name}");
                assert_eq!(complexity["value"], json!(1), "{name}");
            }
            (_, false) => {
                assert_eq!(complexity["kind"], json!("approximate"), "{name}");
                assert_eq!(complexity["reason"], json!("feature_disabled"), "{name}");
            }
        }
    }
}

#[test]
fn req_01_hidden_and_max_file_size_options_change_what_is_analyzed() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "visible.rs", "fn a() {}\n");
    write(dir.path(), ".oculto.rs", "fn b() {}\n");
    write(dir.path(), "grande.rs", &"x".repeat(50));
    let files = |extra: &[&str]| -> (u64, Vec<String>) {
        let mut args = vec!["analyze", path_of(&dir), "-f", "json"];
        args.extend(extra);
        let result = run(&args, None);
        assert_eq!(result.code, 0, "{}", result.stderr);
        let report: Value = serde_json::from_str(&result.stdout).unwrap();
        let skipped = report["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["path"].as_str().unwrap().to_string())
            .collect();
        (report["summary"]["files"].as_u64().unwrap(), skipped)
    };

    assert_eq!(files(&[]), (2, vec![]));
    assert_eq!(files(&["--hidden"]), (3, vec![]));
    assert_eq!(
        files(&["--max-file-size", "20"]),
        (1, vec!["grande.rs".to_string()])
    );
}

#[test]
fn req_18_a_missing_or_non_directory_path_is_a_fatal_error_with_exit_code_1() {
    let dir = small_tree();
    let missing = dir.path().join("no-existe");
    let result = run(&["analyze", missing.to_str().unwrap()], None);
    assert_eq!(result.code, 1);
    assert_eq!(result.stdout, "");
    assert!(result.stderr.starts_with("error: "), "{}", result.stderr);
    assert!(
        result.stderr.contains("no such file or directory"),
        "{}",
        result.stderr
    );

    let file = dir.path().join("a.rs");
    let result = run(&["analyze", file.to_str().unwrap()], None);
    assert_eq!(result.code, 1);
    assert!(
        result.stderr.contains("not a directory"),
        "{}",
        result.stderr
    );
}

#[test]
fn req_18_usage_errors_exit_with_code_2() {
    let dir = small_tree();
    for args in [
        vec!["analyze", path_of(&dir), "--format", "xml"],
        vec!["analyze", path_of(&dir), "--jobs", "0"],
        vec!["analyze", path_of(&dir), "--max-file-size", "mucho"],
        vec!["analyze", path_of(&dir), "--no-existe"],
        vec!["otro-comando"],
    ] {
        let result = run(&args, None);
        assert_eq!(result.code, 2, "{args:?}: {}", result.stderr);
        assert_eq!(result.stdout, "");
    }
}

#[test]
fn req_04_help_lists_the_command_and_its_options() {
    let general = run(&["--help"], None);
    assert_eq!(general.code, 0);
    assert!(general.stdout.contains("analyze"));

    let analyze = run(&["analyze", "--help"], None);
    assert_eq!(analyze.code, 0);
    for option in [
        "--format",
        "--jobs",
        "--max-file-size",
        "--hidden",
        "--include-tests",
        "--no-history",
        "--since",
        "--until",
        "--max-commits",
        "--half-life",
        "--max-files-per-commit",
        "--hotspot-threshold",
        "--git-timeout",
        "--anonymize-authors",
    ] {
        assert!(
            analyze.stdout.contains(option),
            "falta {option}:\n{}",
            analyze.stdout
        );
    }

    let bare = run(&[], None);
    assert_eq!(bare.code, 2);
    assert!(bare.stderr.contains("Usage"), "{}", bare.stderr);
}
