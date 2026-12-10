//! Oráculo independiente de la historia: el recuento de commits por archivo se
//! compara con el que sale de `git log --name-only`, que no usa `--numstat`, ni
//! `-z`, ni el analizador, ni la resolución de renombrados de `debtscope`.

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use common::run;
use debtscope_core::time::parse_date;
use debtscope_history::testing::{TestRepo, Who};
use serde_json::Value;

const ANA: Who = ("Ana", "ana@example.com");
const LUIS: Who = ("Luis", "luis@example.com");
const MAX_FILES_PER_COMMIT: usize = 50;
const TOP: usize = 10;

fn git_output(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", debtscope_history::NULL_DEVICE)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Commits por archivo según `git log --name-only`, sin merges ni commits masivos
/// y solo para los archivos que existen en el árbol actual.
fn oracle_counts(repo: &Path, extra: &[&str]) -> BTreeMap<String, u64> {
    let mut args = vec!["log", "--no-merges", "--name-only", "--format=%x01%H"];
    args.extend(extra);
    let log = git_output(repo, &args);
    let tracked: Vec<String> = git_output(repo, &["ls-files"])
        .lines()
        .map(String::from)
        .collect();

    let mut counts = BTreeMap::new();
    for block in log.split('\u{1}').skip(1) {
        let files: Vec<&str> = block
            .lines()
            .skip(1)
            .filter(|line| !line.is_empty())
            .collect();
        if files.len() > MAX_FILES_PER_COMMIT {
            continue;
        }
        for file in files {
            if tracked.iter().any(|t| t == file) {
                *counts.entry(file.to_string()).or_default() += 1;
            }
        }
    }
    counts
}

fn top(counts: &BTreeMap<String, u64>) -> Vec<(String, u64)> {
    let mut ordered: Vec<(String, u64)> = counts.iter().map(|(p, c)| (p.clone(), *c)).collect();
    ordered.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ordered.truncate(TOP);
    ordered
}

fn reported_counts(report: &Value) -> BTreeMap<String, u64> {
    report["history"]["files"]
        .as_array()
        .expect("historia disponible")
        .iter()
        .map(|file| {
            (
                file["path"].as_str().unwrap().to_string(),
                file["commits"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn req_06_the_ten_most_changed_files_match_an_independent_git_log_count() {
    let repo = TestRepo::init();
    let base = parse_date("2025-01-01").unwrap();
    for index in 0..14 {
        repo.write(&format!("src/mod{index:02}.rs"), "fn f() {}\n");
    }
    repo.write("assets/logo.bin", [0u8, 1, 2]);
    repo.write("docs/guide.md", "# Guide\n");
    repo.commit(base, ANA, "initial");

    // Cada archivo cambia un número de veces distinto, con empates a propósito.
    let plan: [(usize, usize); 14] = [
        (0, 12),
        (1, 9),
        (2, 9),
        (3, 7),
        (4, 7),
        (5, 7),
        (6, 5),
        (7, 4),
        (8, 4),
        (9, 3),
        (10, 2),
        (11, 2),
        (12, 1),
        (13, 1),
    ];
    let mut day = 1;
    for (file, times) in plan {
        for round in 0..times {
            repo.write(
                &format!("src/mod{file:02}.rs"),
                format!("fn f() {{ {round} }}\n"),
            );
            repo.commit(
                base + day * 86_400,
                if day % 2 == 0 { ANA } else { LUIS },
                "edit",
            );
            day += 1;
        }
    }
    // Un archivo binario, uno borrado, un merge y un commit masivo no deben alterar el recuento.
    repo.write("assets/logo.bin", [9u8, 8, 7]);
    repo.commit(base + day * 86_400, ANA, "binary");
    repo.write("src/temp.rs", "fn t() {}\n");
    repo.commit(base + (day + 1) * 86_400, ANA, "temp");
    repo.remove("src/temp.rs");
    repo.commit(base + (day + 2) * 86_400, ANA, "remove temp");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("docs/guide.md", "# Guide\n\nSide.\n");
    repo.commit(base + (day + 3) * 86_400, LUIS, "side");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("docs/other.md", "x\n");
    repo.commit(base + (day + 4) * 86_400, ANA, "main");
    repo.merge(base + (day + 5) * 86_400, ANA, "side");
    for index in 0..60 {
        repo.write(&format!("generated/g{index:02}.txt"), "x\n");
    }
    repo.write("src/mod00.rs", "fn f() { reformatted }\n");
    repo.commit(base + (day + 6) * 86_400, ANA, "mass");

    let result = run(
        &["analyze", repo.path().to_str().unwrap(), "-f", "json"],
        None,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(report["history"]["commits"]["discarded_too_large"], 1);

    let expected = oracle_counts(repo.path(), &[]);
    assert_eq!(top(&reported_counts(&report)), top(&expected));
    assert_eq!(top(&expected)[0], ("src/mod00.rs".to_string(), 13));
}

/// Nombre de un renombrado: archivos que aparecen como destino de un renombrado.
fn renamed_destinations(repo: &Path) -> Vec<String> {
    git_output(
        repo,
        &[
            "log",
            "--no-merges",
            "-M",
            "--diff-filter=R",
            "--name-only",
            "--format=",
        ],
    )
    .lines()
    .filter(|line| !line.is_empty())
    .map(String::from)
    .collect()
}

/// Segundos Unix de `AAAA-MM-DDTHH:MM:SSZ`.
fn unix_of(timestamp: &str) -> i64 {
    let day = parse_date(&timestamp[..10]).unwrap();
    let clock: Vec<i64> = timestamp[11..19]
        .split(':')
        .map(|n| n.parse().unwrap())
        .collect();
    day + clock[0] * 3600 + clock[1] * 60 + clock[2]
}

/// Comparación sobre un repositorio real: `just oracle-history <ruta>`.
#[test]
#[ignore = "manual: just oracle-history <ruta>"]
fn live_history_comparison() {
    let path = std::env::var("ORACLE_PATH").expect("define ORACLE_PATH");
    let result = run(&["analyze", &path, "-f", "json"], None);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let report: Value = serde_json::from_str(&result.stdout).unwrap();
    let history = &report["history"];
    assert_eq!(history["status"], "available", "{}", result.stderr);

    let since = unix_of(history["window"]["since"].as_str().unwrap());
    let until = unix_of(history["window"]["until"].as_str().unwrap());
    let (since, until) = (format!("--since={since}"), format!("--until={until}"));
    let expected = oracle_counts(Path::new(&path), &[since.as_str(), until.as_str()]);
    let renamed = renamed_destinations(Path::new(&path));

    let reported = reported_counts(&report);
    println!(
        "ventana: {} .. {} ({}), {} commits usados, {} descartados",
        history["window"]["since"],
        history["window"]["until"],
        history["window"]["reason"],
        history["commits"]["used"],
        history["commits"]["discarded_too_large"]
    );
    println!("{:<60} {:>9} {:>7}", "archivo", "debtscope", "git");
    let mut mismatches = 0;
    for (file, ours) in top(&reported) {
        let theirs = expected.get(&file).copied().unwrap_or(0);
        let note = if ours == theirs {
            ""
        } else if renamed.contains(&file) {
            "  (renombrado: el oráculo no sigue renombrados)"
        } else {
            mismatches += 1;
            "  <-- DIFERENCIA"
        };
        println!("{file:<60} {ours:>9} {theirs:>7}{note}");
    }
    assert_eq!(
        mismatches, 0,
        "hay diferencias no explicadas por renombrados"
    );
}
