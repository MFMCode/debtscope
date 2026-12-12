//! Los secretos en el recorrido (REQ-15): qué archivos se examinan, cuáles no y sin que
//! cambie nada de lo que ya se contaba. Las claves se fabrican por partes.

use std::fs;
use std::num::NonZeroUsize;
use std::path::Path;
use std::time::{Duration, Instant};

use debtscope_scan::{ScanOptions, scan};
use debtscope_secrets::RULES;
use tempfile::TempDir;

fn write(root: &Path, relative: &str, content: &[u8]) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Una clave de la regla `index` (`github_token` es la 1, `npm_token` la 6), distinta según `seed`.
fn key(index: usize, seed: usize) -> String {
    let rule = &RULES[index];
    let sample: Vec<char> = rule.sample.chars().collect();
    let body: String = (0..rule.length)
        .map(|i| sample[(i * 7 + 3 + seed) % sample.len()])
        .collect();
    format!("{}{body}", rule.prefixes[0])
}

fn paths_with_findings(options: &ScanOptions, root: &Path) -> Vec<String> {
    let output = scan(root, options).unwrap();
    let mut paths: Vec<String> = output
        .secrets
        .findings
        .iter()
        .map(|f| f.path.clone())
        .collect();
    paths.dedup();
    paths
}

#[test]
fn req_15_the_default_exclusions_hide_templates_tests_lockfiles_binaries_vendored_and_generated() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let k = key(6, 0);
    let line = format!("token = \"{k}\"\n");
    write(root, ".env.example", line.as_bytes());
    write(root, "config.sample", line.as_bytes());
    write(root, "tests/data.json", line.as_bytes());
    write(root, "Cargo.lock", line.as_bytes());
    write(root, "vendor/lib.js", line.as_bytes());
    write(root, "node_modules/x/a.txt", line.as_bytes());
    write(root, "gen.txt", format!("# @generated\n{line}").as_bytes());
    let mut binary = vec![0u8; 16];
    binary.extend_from_slice(line.as_bytes());
    write(root, "blob.bin", &binary);
    write(
        root,
        "values.txt",
        format!(
            "a = \"ghp_{}\"\nb = \"AKIA{}\"\n",
            "x".repeat(36),
            "A".repeat(16)
        )
        .as_bytes(),
    );

    assert!(paths_with_findings(&ScanOptions::default(), root).is_empty());
    let with_tests = ScanOptions {
        include_tests: true,
        ..ScanOptions::default()
    };
    assert_eq!(paths_with_findings(&with_tests, root), ["tests/data.json"]);
}

#[test]
fn req_15_hidden_files_unknown_extensions_and_files_without_extension_are_examined() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let line = |seed| format!("secret = {}\n", key(6, seed));
    write(root, ".env", line(1).as_bytes());
    write(root, "config.ini", line(2).as_bytes());
    write(root, "deploy", line(3).as_bytes());
    write(root, ".github/workflows/ci.yml", line(4).as_bytes());
    write(root, ".gitignore", b".env.local\n");
    write(root, ".env.local", line(5).as_bytes());
    write(root, ".venv/lib/a.txt", line(6).as_bytes());
    write(root, ".git/config", line(7).as_bytes());
    write(root, "src/main.rs", b"fn main() {}\n");

    let found = paths_with_findings(&ScanOptions::default(), root);
    assert_eq!(
        found,
        [".env", ".github/workflows/ci.yml", "config.ini", "deploy"]
    );
}

#[test]
fn req_15_hidden_files_do_not_change_the_totals_or_the_listed_outcomes() {
    let plain = TempDir::new().unwrap();
    let hidden = TempDir::new().unwrap();
    for root in [plain.path(), hidden.path()] {
        write(root, "src/main.rs", b"fn main() {}\n// TODO: x\n");
        write(root, "notes.md", b"# title\n");
        write(root, "data.xyz", b"x\n");
    }
    write(
        hidden.path(),
        ".env",
        format!("k = {}\n", key(6, 1)).as_bytes(),
    );
    write(hidden.path(), ".hidden.rs", b"fn hidden() {}\n");
    write(hidden.path(), ".config/app.json", b"{}\n");

    let a = scan(plain.path(), &ScanOptions::default()).unwrap();
    let b = scan(hidden.path(), &ScanOptions::default()).unwrap();
    assert_eq!(a.outcomes, b.outcomes);
    assert_eq!(a.dependencies, b.dependencies);
    assert_eq!(a.secrets.summary.total, 0);
    assert_eq!(b.secrets.summary.total, 1);
    // Con `--hidden` sí entran en los totales.
    let with_hidden = ScanOptions {
        include_hidden: true,
        ..ScanOptions::default()
    };
    let c = scan(hidden.path(), &with_hidden).unwrap();
    assert!(c.outcomes.len() > b.outcomes.len());
    assert_eq!(c.secrets.summary.total, 1);
}

#[test]
fn req_15_suppressions_hide_findings_and_are_counted() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let k = |seed| key(6, seed);
    write(
        root,
        "a.txt",
        format!("x = \"{}\" # debtscope:ignore\n", k(1)).as_bytes(),
    );
    write(
        root,
        "b.txt",
        format!("# debtscope:ignore\nx = \"{}\"\n", k(2)).as_bytes(),
    );
    write(
        root,
        "covered/c.txt",
        format!("x = \"{}\"\n", k(3)).as_bytes(),
    );
    write(root, "d.txt", format!("x = \"{}\"\n", k(4)).as_bytes());
    write(root, ".debtscope-ignore", b"covered/\n");

    let output = scan(root, &ScanOptions::default()).unwrap();
    let paths: Vec<_> = output
        .secrets
        .findings
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert_eq!(paths, ["d.txt"]);
    assert_eq!(output.secrets.summary.suppressed, 3);
    assert_eq!(output.secrets.summary.total, 1);
}

#[test]
fn req_15_a_debtscope_ignore_pattern_never_hides_a_file_it_does_not_match() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(
        root,
        ".debtscope-ignore",
        b"*.log\n!keep.log\n# comment\n\n[broken\n",
    );
    write(root, "a.log", format!("x = {}\n", key(6, 1)).as_bytes());
    write(root, "keep.log", format!("x = {}\n", key(6, 2)).as_bytes());
    write(root, "b.txt", format!("x = {}\n", key(6, 3)).as_bytes());
    let found = paths_with_findings(&ScanOptions::default(), root);
    assert_eq!(found, ["b.txt", "keep.log"]);
}

#[cfg(unix)]
#[test]
fn req_15_an_unreadable_excluded_file_is_neither_examined_nor_an_error() {
    use debtscope_core::FileOutcome;
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let unreadable = [
        ".env.example",
        "tests/data.txt",
        "vendor/a.txt",
        "yarn.lock",
    ];
    for file in unreadable {
        write(root, file, format!("x = {}\n", key(6, 1)).as_bytes());
        fs::set_permissions(root.join(file), fs::Permissions::from_mode(0o000)).unwrap();
    }
    write(root, "ok.txt", b"nothing\n");
    let output = scan(root, &ScanOptions::default()).unwrap();
    for file in unreadable {
        fs::set_permissions(root.join(file), fs::Permissions::from_mode(0o644)).unwrap();
    }
    assert!(output.secrets.findings.is_empty());
    assert_eq!(output.secrets.summary.files_scanned, 1, "solo ok.txt");
    assert!(
        output
            .outcomes
            .iter()
            .all(|outcome| !matches!(outcome, FileOutcome::Skipped(_))),
        "{:?}",
        output.outcomes
    );
}

#[test]
fn req_15_files_over_the_size_limit_and_text_that_is_not_utf8_are_not_examined() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let line = format!("x = {}\n", key(6, 1));
    let mut big = line.clone().into_bytes();
    big.extend(vec![b'a'; 2_000]);
    write(root, "big.txt", &big);
    let mut latin1 = line.clone().into_bytes();
    latin1.push(0xE9);
    write(root, "latin1.txt", &latin1);
    write(root, "ok.txt", line.as_bytes());
    let options = ScanOptions {
        max_file_size: 1_000,
        ..ScanOptions::default()
    };
    assert_eq!(paths_with_findings(&options, root), ["ok.txt"]);
}

#[test]
fn req_15_huge_lines_the_worst_case_and_binaries_finish_fast_and_the_binary_has_no_findings() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let mib = 1_000_000;
    write(root, "one_line.txt", "a ".repeat(mib / 2).as_bytes());
    write(root, "worst.txt", "AKIA".repeat(mib / 4).as_bytes());
    write(
        root,
        "dashes.txt",
        format!("xoxb-{}", "-".repeat(mib)).as_bytes(),
    );
    let mut binary = vec![0u8; 100];
    binary.extend_from_slice(key(6, 1).as_bytes());
    write(root, "blob.dat", &binary);
    write(root, "real.txt", key(6, 2).as_bytes());

    let started = Instant::now();
    let output = scan(root, &ScanOptions::default()).unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
    let paths: Vec<_> = output
        .secrets
        .findings
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert!(!paths.contains(&"blob.dat"), "{paths:?}");
    assert!(paths.contains(&"real.txt"));
}

#[test]
fn req_15_the_secrets_do_not_depend_on_the_number_of_jobs() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    for i in 0..60 {
        write(
            root,
            &format!("d{}/f{i}.txt", i % 7),
            format!("x = {}\n", key(6, i)).as_bytes(),
        );
        write(
            root,
            &format!(".h{}/f{i}.cfg", i % 3),
            format!("y = {}\n", key(1, i)).as_bytes(),
        );
    }
    let run = |jobs| {
        let options = ScanOptions {
            jobs: NonZeroUsize::new(jobs),
            ..ScanOptions::default()
        };
        scan(root, &options).unwrap().secrets
    };
    let one = run(1);
    assert_eq!(one.summary.total, 120);
    assert_eq!(one, run(8));
    assert_eq!(one, run(3));
}

#[test]
fn req_15_the_size_limit_is_inclusive_and_recognized_languages_and_nul_bytes_are_handled() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let line = format!("x = {}\n", key(6, 1));
    let max = line.len() as u64;
    write(root, "exact.txt", line.as_bytes());
    let mut over = line.clone().into_bytes();
    over.push(b'\n');
    write(root, "over.txt", &over);
    write(
        root,
        "code.rs",
        format!("// {}\nfn main() {{}}\n", key(6, 2)).as_bytes(),
    );
    let mut binary_code = format!("// {}\n", key(6, 3)).into_bytes();
    binary_code.push(0);
    write(root, "binary.rs", &binary_code);
    let options = ScanOptions {
        max_file_size: 200,
        ..ScanOptions::default()
    };
    assert_eq!(max, line.len() as u64);
    assert_eq!(
        paths_with_findings(&options, root),
        ["code.rs", "exact.txt", "over.txt"]
    );

    let tight = ScanOptions {
        max_file_size: max,
        ..ScanOptions::default()
    };
    assert_eq!(paths_with_findings(&tight, root), ["exact.txt"]);
}

#[test]
fn req_15_a_file_covered_by_debtscope_ignore_counts_both_kinds_of_suppression() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, ".debtscope-ignore", b"covered.txt\n");
    write(
        root,
        "covered.txt",
        format!(
            "a = {} # debtscope:ignore\n\nb = {}\n",
            key(6, 1),
            key(6, 2)
        )
        .as_bytes(),
    );
    let output = scan(root, &ScanOptions::default()).unwrap();
    assert!(output.secrets.findings.is_empty());
    assert_eq!(output.secrets.summary.suppressed, 2);
}
