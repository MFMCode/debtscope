//! Prueba diferencial (REQ-06.6): `GitCli` y `Gix` DEBEN devolver la misma
//! historia sobre el mismo repositorio, campo a campo.

#![cfg(feature = "gix")]

use debtscope_core::{Commit, HistoryError, HistoryQuery, HistorySource};
use debtscope_history::testing::{TestRepo, Who};
use debtscope_history::{GitCli, Gix};

const ANA: Who = ("Ana", "ana@example.com");
const LUIS: Who = ("Luis", "luis@example.com");

fn query() -> HistoryQuery {
    HistoryQuery {
        since: None,
        until: None,
        max_commits: 5000,
        max_files_per_commit: 50,
    }
}

fn normalized(mut commits: Vec<Commit>) -> Vec<Commit> {
    commits.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.id.cmp(&b.id)));
    for commit in &mut commits {
        commit.changes.sort_by(|a, b| a.path.cmp(&b.path));
    }
    commits
}

fn both(
    repo: &TestRepo,
    query: &HistoryQuery,
) -> (
    Result<Vec<Commit>, HistoryError>,
    Result<Vec<Commit>, HistoryError>,
) {
    both_in(repo.path(), query)
}

fn both_in(
    path: &std::path::Path,
    query: &HistoryQuery,
) -> (
    Result<Vec<Commit>, HistoryError>,
    Result<Vec<Commit>, HistoryError>,
) {
    (
        GitCli::new(path).commits(query).map(normalized),
        Gix::new(path).commits(query).map(normalized),
    )
}

/// Las dos listas deben ser idénticas; devuelve la de `git` para más comprobaciones.
fn assert_same(repo: &TestRepo, query: &HistoryQuery) -> Vec<Commit> {
    let (git, gix) = both(repo, query);
    assert_eq!(gix, git);
    git.expect("historia disponible")
}

#[test]
fn req_06_both_adapters_agree_on_a_plain_history_with_several_authors() {
    let repo = TestRepo::init();
    repo.write("a.rs", "one\ntwo\nthree\n");
    repo.write("src/b.rs", "x\n");
    repo.commit(1_700_000_000, ANA, "first");
    repo.write("a.rs", "one\nTWO\nthree\nfour\n");
    repo.commit(1_700_086_400, LUIS, "second");
    repo.write("src/b.rs", "");
    repo.commit(1_700_172_800, ANA, "emptied");
    let commits = assert_same(&repo, &query());
    assert_eq!(commits.len(), 3);
}

#[test]
fn req_07_both_adapters_skip_merges_and_keep_the_merged_commits() {
    let repo = TestRepo::init();
    repo.write("a.rs", "base\n");
    repo.commit(1_700_000_000, ANA, "base");
    repo.git(&["checkout", "-q", "-b", "feature"]);
    repo.write("f.rs", "feature\n");
    repo.commit(1_700_000_100, LUIS, "feature");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("m.rs", "main\n");
    repo.commit(1_700_000_200, ANA, "main");
    repo.merge(1_700_000_300, ANA, "feature");
    assert_eq!(assert_same(&repo, &query()).len(), 3);
}

#[test]
fn req_07_both_adapters_report_a_mass_commit_without_its_files() {
    let repo = TestRepo::init();
    for index in 0..60 {
        repo.write(&format!("m/f{index:02}.rs"), "x\n");
    }
    repo.commit(1_700_000_000, ANA, "mass");
    repo.write("small.rs", "y\n");
    repo.commit(1_700_000_100, ANA, "small");
    let commits = assert_same(&repo, &query());
    assert_eq!((commits[0].files_changed, commits[0].changes.len()), (1, 1));
    assert_eq!(
        (commits[1].files_changed, commits[1].changes.len()),
        (60, 0)
    );
}

#[test]
fn req_06_both_adapters_agree_on_binary_empty_and_renamed_empty_files() {
    let repo = TestRepo::init();
    repo.write("logo.png", [0u8, 1, 2, 0, 255]);
    repo.write("empty_a.txt", "");
    repo.write("empty_b.txt", "");
    repo.write("text.rs", "a\nb\n");
    repo.commit(1_700_000_000, ANA, "add");
    repo.write("logo.png", [9u8, 0, 7]);
    repo.rename("empty_a.txt", "moved/empty_a.txt");
    repo.rename("empty_b.txt", "moved/empty_b.txt");
    repo.commit(1_700_000_100, ANA, "binary change and empty renames");
    assert_same(&repo, &query());
}

#[test]
fn req_07_both_adapters_agree_on_renames_exact_edited_and_too_different() {
    let repo = TestRepo::init();
    let body: String = (0..20).map(|i| format!("line number {i}\n")).collect();
    repo.write("exact.rs", &body);
    repo.write("edited.rs", &body);
    repo.write("different.rs", &body);
    repo.write("chain.rs", &body);
    repo.commit(1_700_000_000, ANA, "add");

    repo.rename("exact.rs", "dir/exact.rs");
    let edited: String = (0..20)
        .map(|i| {
            if i < 3 {
                format!("changed {i}\n")
            } else {
                format!("line number {i}\n")
            }
        })
        .collect();
    repo.write("edited.rs", &edited);
    repo.rename("edited.rs", "dir/edited.rs");
    repo.write("different.rs", "completely\nunrelated\ncontent\nhere\n");
    repo.rename("different.rs", "dir/different.rs");
    repo.rename("chain.rs", "chain2.rs");
    repo.commit(1_700_000_100, LUIS, "move");
    repo.rename("chain2.rs", "chain3.rs");
    repo.commit(1_700_000_200, LUIS, "move again");

    let commits = assert_same(&repo, &query());
    let renamed: Vec<_> = commits[1]
        .changes
        .iter()
        .filter(|c| c.previous_path.is_some())
        .collect();
    assert!(renamed.len() >= 3, "{renamed:?}");
}

#[test]
fn req_06_both_adapters_agree_when_whole_directories_are_moved_and_removed() {
    let repo = TestRepo::init();
    for file in ["olddir/a.rs", "olddir/sub/b.rs", "gone/c.rs", "gone/d.rs"] {
        repo.write(file, format!("contents of {file}\n"));
    }
    repo.commit(1_700_000_000, ANA, "add");
    repo.rename("olddir/a.rs", "newdir/a.rs");
    repo.rename("olddir/sub/b.rs", "newdir/sub/b.rs");
    repo.commit(1_700_000_100, ANA, "move directory");
    repo.remove("gone/c.rs");
    repo.remove("gone/d.rs");
    repo.commit(1_700_000_200, ANA, "remove directory");
    let commits = assert_same(&repo, &query());
    assert_eq!((commits[0].files_changed, commits[1].files_changed), (2, 2));
}

#[test]
fn req_07_both_adapters_treat_exactly_the_limit_and_one_more_the_same_way() {
    let repo = TestRepo::init();
    for index in 0..51 {
        repo.write(&format!("f{index:02}.rs"), "x\n");
    }
    repo.commit(1_700_000_000, ANA, "fifty-one");
    repo.git(&["rm", "-q", "f50.rs"]);
    repo.commit(1_700_000_100, ANA, "fifty-one again");
    for index in 0..50 {
        repo.write(&format!("f{index:02}.rs"), "y\n");
    }
    repo.commit(1_700_000_200, ANA, "fifty");
    let commits = assert_same(&repo, &query());
    assert_eq!(
        (commits[0].files_changed, commits[0].changes.len()),
        (50, 50)
    );
    assert_eq!(
        (commits[2].files_changed, commits[2].changes.len()),
        (51, 0)
    );
}

#[test]
fn req_08_both_adapters_apply_the_mailmap() {
    let repo = TestRepo::init();
    repo.write(
        ".mailmap",
        "Ana Garcia <ana@example.com> <ana.old@work.example>\n",
    );
    repo.write("a.rs", "x\n");
    repo.commit(
        1_700_000_000,
        ("ana", "ana.old@work.example"),
        "old identity",
    );
    repo.write("a.rs", "y\n");
    repo.commit(1_700_000_100, LUIS, "other");
    let commits = assert_same(&repo, &query());
    assert!(commits.iter().any(|c| c.author.name == "Ana Garcia"));
}

#[test]
fn rnf_04_both_adapters_ignore_the_mailmap_settings_of_the_repository_configuration() {
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("outside.txt");
    std::fs::write(&file, "Leaked File <leak@example.com> <ana@example.com>\n").unwrap();

    let repo = TestRepo::init();
    repo.write("a.rs", "x\n");
    repo.write(
        "authors.txt",
        "Leaked Blob <blob@example.com> <ana@example.com>\n",
    );
    repo.commit(1_700_000_000, ANA, "first");
    repo.git(&["config", "mailmap.file", &file.display().to_string()]);
    repo.git(&["config", "mailmap.blob", "HEAD:authors.txt"]);

    let commits = assert_same(&repo, &query());
    assert_eq!(commits[0].author.name, "Ana");
    assert_eq!(commits[0].author.email, "ana@example.com");
}

#[cfg(unix)]
#[test]
fn rnf_04_both_adapters_apply_a_regular_mailmap_but_not_a_symbolic_link() {
    let regular = TestRepo::init();
    regular.write(".mailmap", "Ana Garcia <ana@example.com>\n");
    regular.write("a.rs", "x\n");
    regular.commit(1_700_000_000, ANA, "first");
    assert_eq!(assert_same(&regular, &query())[0].author.name, "Ana Garcia");

    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("map.txt");
    std::fs::write(&target, "Leaked Link <ana@example.com>\n").unwrap();
    let linked = TestRepo::init();
    linked.write("a.rs", "x\n");
    std::os::unix::fs::symlink(&target, linked.path().join(".mailmap")).unwrap();
    linked.commit(1_700_000_000, ANA, "first");
    assert_eq!(assert_same(&linked, &query())[0].author.name, "Ana");
}

#[test]
fn req_06_both_adapters_see_the_same_history_of_a_subfolder() {
    let repo = TestRepo::init();
    repo.write("src/a.rs", "x\n");
    repo.write("docs/d.md", "x\n");
    repo.commit(1_700_000_000, ANA, "both");
    repo.write("docs/d.md", "y\n");
    repo.commit(1_700_000_100, ANA, "docs only");
    repo.write("src/a.rs", "z\n");
    repo.write("src/deep/c.rs", "c\n");
    repo.commit(1_700_000_200, ANA, "src");
    let (git, gix) = both_in(&repo.path().join("src"), &query());
    assert_eq!(gix, git);
    assert_eq!(git.unwrap().len(), 2);
}

#[test]
fn req_06_both_adapters_apply_the_time_bounds_and_the_cap() {
    let repo = TestRepo::init();
    for index in 0..8 {
        repo.write("a.rs", format!("{index}\n"));
        repo.commit(1_700_000_000 + index * 1000, ANA, "c");
    }
    for (since, until, max) in [
        (None, None, 5000),
        (Some(1_700_002_000), Some(1_700_005_000), 5000),
        (None, None, 3),
        (Some(1_800_000_000), None, 5000),
    ] {
        let q = HistoryQuery {
            since,
            until,
            max_commits: max,
            ..query()
        };
        let (git, gix) = both(&repo, &q);
        assert_eq!(gix, git, "{since:?} {until:?} {max}");
    }
}

#[test]
fn req_06_both_adapters_keep_unusual_paths_intact() {
    let repo = TestRepo::init();
    let mut names = vec!["with space.rs", "ünï-cødé.rs", "dir with space/a b.rs"];
    if cfg!(unix) {
        // Windows no admite comillas, tabuladores ni saltos de línea en los nombres.
        names.extend(["quo\"te.rs", "tab\there.rs", "new\nline.rs"]);
    }
    for name in &names {
        repo.write(name, "x\n");
    }
    repo.commit(1_700_000_000, ANA, "odd names");
    assert_eq!(assert_same(&repo, &query())[0].changes.len(), names.len());
}

#[test]
fn req_06_both_adapters_agree_on_deletions_and_crlf_files() {
    let repo = TestRepo::init();
    repo.write("gone.rs", "a\nb\nc\n");
    repo.write("crlf.rs", "a\r\nb\r\nc\r\n");
    repo.write("no_newline.rs", "a\nb");
    repo.commit(1_700_000_000, ANA, "add");
    repo.remove("gone.rs");
    repo.write("crlf.rs", "a\r\nB\r\nc\r\nd\r\n");
    repo.write("no_newline.rs", "a\nb\n");
    repo.commit(1_700_000_100, ANA, "edit");
    assert_same(&repo, &query());
}

#[cfg(unix)]
#[test]
fn req_06_both_adapters_agree_on_symlinks_executable_bits_and_submodule_entries() {
    use std::os::unix::fs::PermissionsExt;

    let repo = TestRepo::init();
    repo.write("script.sh", "#!/bin/sh\n");
    std::os::unix::fs::symlink("script.sh", repo.path().join("link")).unwrap();
    repo.commit(1_700_000_000, ANA, "add");

    std::fs::set_permissions(
        repo.path().join("script.sh"),
        std::fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    repo.commit(1_700_000_100, ANA, "chmod");

    std::fs::remove_file(repo.path().join("link")).unwrap();
    std::os::unix::fs::symlink("other", repo.path().join("link")).unwrap();
    // `commit` hace `git add -A`, que quitaría del índice una entrada que no existe en
    // disco: el submódulo se añade al índice y se confirma con `commit_index`.
    repo.git(&["add", "-A"]);
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        "160000,1234567890123456789012345678901234567890,vendor/sub",
    ]);
    let added = repo.commit_index(1_700_000_200, ANA, "retarget link, add gitlink");
    assert_eq!(added, repo.git(&["rev-parse", "HEAD"]));
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        "160000,abcdefabcdefabcdefabcdefabcdefabcdefabcd,vendor/sub",
    ]);
    repo.commit_index(1_700_000_300, ANA, "move gitlink");

    let commits = assert_same(&repo, &query());
    let gitlink = |commit: &Commit| {
        commit
            .changes
            .iter()
            .find(|c| c.path == "vendor/sub")
            .cloned()
    };
    // Un submódulo nuevo cuenta como una línea añadida; uno que cambia de commit, 1 y 1.
    let created = gitlink(&commits[1]).expect("el submódulo se añadió en el tercer commit");
    assert_eq!((created.added, created.deleted), (1, 0));
    let moved = gitlink(&commits[0]).expect("el submódulo cambió en el cuarto commit");
    assert_eq!((moved.added, moved.deleted), (1, 1));
    let link = commits[1]
        .changes
        .iter()
        .find(|c| c.path == "link")
        .expect("el enlace cambió");
    assert_eq!((link.added, link.deleted), (1, 1));
    assert_same(&repo, &query());
}

#[test]
fn req_18_gix_times_out_without_returning_commits_and_a_generous_deadline_changes_nothing() {
    let repo = TestRepo::init();
    for index in 0..5 {
        repo.write("a.rs", format!("{index}\n"));
        repo.commit(1_700_000_000 + index * 1000, ANA, "c");
    }
    let expired = Gix::new(repo.path()).with_timeout(Some(std::time::Duration::ZERO));
    assert_eq!(
        expired.commits(&query()),
        Err(HistoryError::TimedOut(std::time::Duration::ZERO))
    );

    let generous = Gix::new(repo.path()).with_timeout(Some(std::time::Duration::from_secs(60)));
    let unlimited = Gix::new(repo.path());
    assert_eq!(
        generous.commits(&query()).map(normalized),
        unlimited.commits(&query()).map(normalized)
    );
    assert_eq!(generous.commits(&query()).unwrap().len(), 5);
}

#[test]
fn req_18_a_cap_reached_before_the_deadline_is_not_a_timeout() {
    let repo = TestRepo::init();
    for index in 0..3 {
        repo.write("a.rs", format!("{index}\n"));
        repo.commit(1_700_000_000 + index * 1000, ANA, "c");
    }
    let capped = HistoryQuery {
        max_commits: 0,
        ..query()
    };
    let git = Gix::new(repo.path()).with_timeout(Some(std::time::Duration::ZERO));
    assert_eq!(git.commits(&capped), Err(HistoryError::NoCommits));
}

/// Generador congruencial: reproducible y sin dependencias.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % bound
    }
}

#[test]
fn req_06_both_adapters_count_the_same_lines_on_many_kinds_of_edits() {
    let repo = TestRepo::init();
    let mut random = Lcg(7);
    // Pocas líneas distintas y muchas repeticiones: los casos donde los algoritmos
    // de diferencias pueden elegir cambios distintos con el mismo coste.
    let vocabulary = [
        "}", "{", "", "fn a() {", "    x;", "    y;", "// c", "return;",
    ];
    let mut files: Vec<Vec<&str>> = (0..4)
        .map(|_| {
            (0..40)
                .map(|_| vocabulary[random.next(vocabulary.len())])
                .collect()
        })
        .collect();
    for (index, lines) in files.iter().enumerate() {
        repo.write(&format!("f{index}.txt"), lines.join("\n") + "\n");
    }
    repo.commit(1_700_000_000, ANA, "seed");

    for round in 1..=30 {
        let file = random.next(files.len());
        let lines = &mut files[file];
        for _ in 0..1 + random.next(6) {
            match random.next(4) {
                0 if !lines.is_empty() => {
                    lines.remove(random.next(lines.len()));
                }
                1 => lines.insert(
                    random.next(lines.len() + 1),
                    vocabulary[random.next(vocabulary.len())],
                ),
                2 if lines.len() > 1 => {
                    let (a, b) = (random.next(lines.len()), random.next(lines.len()));
                    lines.swap(a, b);
                }
                _ => {
                    let at = random.next(lines.len().max(1));
                    if at < lines.len() {
                        lines[at] = vocabulary[random.next(vocabulary.len())];
                    }
                }
            }
        }
        repo.write(&format!("f{file}.txt"), lines.join("\n") + "\n");
        repo.commit(1_700_000_000 + round * 1000, ANA, "edit");
    }
    assert_same(&repo, &query());
}

#[test]
fn req_06_both_adapters_treat_the_boundary_of_a_shallow_clone_as_the_root() {
    let repo = TestRepo::init();
    for index in 0..5 {
        repo.write("a.rs", format!("line {index}\n"));
        repo.write(&format!("b{index}.rs"), "x\n");
        repo.commit(1_700_000_000 + index * 1000, ANA, "c");
    }
    for depth in [1, 2, 4] {
        let clone = repo.shallow_clone(depth);
        let commits = assert_same(&clone, &query());
        assert_eq!(commits.len(), depth as usize, "profundidad {depth}");
        // El commit del borde aparece con todos los archivos añadidos, como una raíz.
        assert!(
            commits.last().unwrap().files_changed >= 2,
            "profundidad {depth}"
        );
    }
}

#[test]
fn req_06_both_adapters_report_the_same_errors() {
    let empty = TestRepo::init();
    let (git, gix) = both(&empty, &query());
    assert_eq!(
        (git, gix),
        (Err(HistoryError::NoCommits), Err(HistoryError::NoCommits))
    );

    let plain = tempfile::tempdir().unwrap();
    let (git, gix) = both_in(plain.path(), &query());
    assert_eq!(
        (git, gix),
        (
            Err(HistoryError::NotARepository),
            Err(HistoryError::NotARepository)
        )
    );

    let repo = TestRepo::init();
    repo.write("a.rs", "x\n");
    repo.commit(1_700_000_000, ANA, "one");
    let none = HistoryQuery {
        since: Some(1_800_000_000),
        ..query()
    };
    let (git, gix) = both(&repo, &none);
    assert_eq!(
        (git, gix),
        (Err(HistoryError::NoCommits), Err(HistoryError::NoCommits))
    );
}

#[cfg(unix)]
#[test]
fn rnf_04_gix_does_not_run_programs_from_a_hostile_repository_configuration() {
    use std::os::unix::fs::PermissionsExt;

    let repo = TestRepo::init();
    repo.write(".gitattributes", "*.rs diff=evil filter=evil\n");
    repo.write("a.rs", "one\n");
    repo.commit(1_700_000_000, ANA, "first");
    repo.write("a.rs", "two\nthree\n");
    repo.commit(1_700_000_100, ANA, "second");

    let scratch = tempfile::tempdir().unwrap();
    let marker = scratch.path().join("pwned");
    let script = scratch.path().join("evil.sh");
    std::fs::write(
        &script,
        format!("#!/bin/sh\ntouch '{}'\ncat\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = format!(
        "[core]\n\tfsmonitor = {0}\n[diff]\n\texternal = {0}\n[diff \"evil\"]\n\ttextconv = {0}\n\tcommand = {0}\n[filter \"evil\"]\n\tclean = {0}\n\tsmudge = {0}\n\tprocess = {0}\n",
        script.display()
    );
    let git_config = repo.path().join(".git").join("config");
    let mut text = std::fs::read_to_string(&git_config).unwrap();
    text.push_str(&config);
    std::fs::write(&git_config, text).unwrap();

    // Control: un `git diff` normal sí ejecuta el programa de la configuración.
    repo.write("a.rs", "three changes\n");
    repo.git_unchecked(&["diff"]);
    assert!(
        marker.exists(),
        "la prueba no es válida: el control no ejecutó el programa"
    );
    std::fs::remove_file(&marker).unwrap();

    let result = Gix::new(repo.path()).commits(&query());
    assert_eq!(result.unwrap().len(), 2);
    assert!(
        !marker.exists(),
        "el programa de la configuración se ejecutó"
    );
}

/// Comparación sobre un repositorio real: `just differential <ruta>`.
#[test]
#[ignore = "manual: just differential <ruta>"]
fn live_differential_comparison() {
    let path = std::env::var("ORACLE_PATH").expect("define ORACLE_PATH");
    let started = std::time::Instant::now();
    let git = GitCli::new(&path).commits(&query()).map(normalized);
    let git_time = started.elapsed();
    let started = std::time::Instant::now();
    let gix = Gix::new(&path).commits(&query()).map(normalized);
    let gix_time = started.elapsed();
    println!("git: {git_time:?}, gix: {gix_time:?}");
    let (git, gix) = (git.expect("git"), gix.expect("gix"));
    println!("commits: git {} / gix {}", git.len(), gix.len());

    // Con el tope, los commits que comparten el tiempo del último pueden elegirse de
    // forma distinta: el contrato solo promete «los más recientes».
    let boundary = |commits: &[Commit]| commits.iter().map(|c| c.time).min().unwrap_or(0);
    let tie_time = boundary(&git).max(boundary(&gix));
    let strictly_newer = |commits: &[Commit]| -> Vec<Commit> {
        commits
            .iter()
            .filter(|c| c.time > tie_time)
            .cloned()
            .collect()
    };
    let (git_newer, gix_newer) = (strictly_newer(&git), strictly_newer(&gix));
    println!(
        "commits más recientes que el empate del tope: {}",
        git_newer.len()
    );
    for commit in &git_newer {
        if !gix_newer.contains(commit) {
            println!(
                "solo en git o distinto: {} t={} files={} {:?}",
                commit.id,
                commit.time,
                commit.files_changed,
                gix_newer
                    .iter()
                    .find(|g| g.id == commit.id)
                    .map(|g| (g.files_changed, g.changes.len()))
            );
        }
    }
    for commit in &gix_newer {
        if !git_newer.iter().any(|g| g.id == commit.id) {
            println!("solo en gix: {} t={}", commit.id, commit.time);
        }
    }
    println!(
        "tie_time={tie_time} min git={} min gix={}",
        boundary(&git),
        boundary(&gix)
    );
    assert_eq!(git.len(), gix.len());
    assert_eq!(git_newer, gix_newer);
}
