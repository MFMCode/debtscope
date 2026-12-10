//! Pruebas de extremo a extremo del subcomando `analyze`: ejecutan el binario.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], cwd: Option<&Path>) -> Run {
    run_with_env(args, cwd, &[])
}

fn run_with_env(args: &[&str], cwd: Option<&Path>, envs: &[(&str, &Path)]) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_debtscope"));
    command.args(args);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    for (name, value) in envs {
        command.env(name, value);
    }
    let output = command.output().expect("no se pudo ejecutar debtscope");
    Run {
        code: output.status.code().expect("terminó por una señal"),
        stdout: String::from_utf8(output.stdout).expect("salida UTF-8"),
        stderr: String::from_utf8(output.stderr).expect("error UTF-8"),
    }
}

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn small_tree() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "a.rs", "fn a() {}\n// TODO: x\n");
    write(dir.path(), "b.py", "# c\n");
    dir
}

fn path_of(dir: &TempDir) -> &str {
    dir.path().to_str().unwrap()
}

#[test]
fn req_04_analyze_prints_the_json_report_of_a_directory() {
    let dir = small_tree();
    let result = run(&["analyze", path_of(&dir), "--format", "json"], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stderr, "");

    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(
        report,
        json!({
            "schema_version": 2,
            "tool": {"name": "debtscope", "version": VERSION},
            "summary": {"files": 2, "skipped_files": 0, "unrecognized_files": 0, "code": 1, "comments": 2, "blank": 0},
            "languages": [
                {"name": "Rust", "files": 1, "code": 1, "comments": 1, "blank": 0},
                {"name": "Python", "files": 1, "code": 0, "comments": 1, "blank": 0}
            ],
            "directories": [{"path": ".", "files": 2, "code": 1, "comments": 2, "blank": 0}],
            "files": [
                {"path": "a.rs", "language": "Rust", "code": 1, "comments": 1, "blank": 0},
                {"path": "b.py", "language": "Python", "code": 0, "comments": 1, "blank": 0}
            ],
            "markers": [{"path": "a.rs", "line": 2, "kind": "todo", "text": "TODO: x"}],
            "skipped": [],
            "history": {"status": "unavailable", "reason": "disabled"}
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
    for option in ["--format", "--jobs", "--max-file-size", "--hidden"] {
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
