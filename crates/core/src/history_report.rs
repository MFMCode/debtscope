//! Bloque de historia del informe: ensambla ventana, churn, hotspots, autores y
//! acoplamiento a partir de los commits.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::authors::{AuthorTotals, FileAuthors, compute_ownership};
use crate::churn::{
    DEFAULT_MAX_FILES_PER_COMMIT, FileChurn, HalfLife, churn_by_file, resolve_commits,
};
use crate::coupling::{Coupling, CouplingParams, compute_coupling};
use crate::exclude::is_excluded_path;
use crate::history::{Commit, HistoryError};
use crate::hotspot::{Complexity, DEFAULT_THRESHOLD, HotspotScore, Quadrant, score_files};
use crate::language::{LanguageKind, language_kind};
use crate::report::FileMetrics;
use crate::time::format_rfc3339;
use crate::window::{WindowParams, WindowReason, select_window};

/// Autores que se listan en el informe.
pub const MAX_AUTHORS_LISTED: usize = 20;

/// Por qué no hay historia en el informe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnavailableReason {
    Disabled,
    NotARepository,
    GitNotFound,
    RepositoryUnusable,
    NoCommits,
}

impl From<&HistoryError> for UnavailableReason {
    fn from(error: &HistoryError) -> Self {
        match error {
            HistoryError::NotARepository => Self::NotARepository,
            HistoryError::GitNotFound => Self::GitNotFound,
            HistoryError::NoCommits => Self::NoCommits,
            HistoryError::Unusable(_) => Self::RepositoryUnusable,
        }
    }
}

/// Historia del informe: disponible, o la razón por la que no lo está.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum History {
    Unavailable { reason: UnavailableReason },
    Available(Box<HistoryReport>),
}

/// Ventana usada y su motivo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WindowInfo {
    pub since: String,
    pub until: String,
    pub reason: WindowReason,
    pub half_life_days: f64,
}

/// Commits usados y descartados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitStats {
    pub used: u64,
    pub discarded_too_large: u64,
    pub max_files_per_commit: u64,
}

/// Archivos elegibles por cuadrante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct QuadrantCounts {
    pub hotspot: u64,
    pub active_simple: u64,
    pub complex_stable: u64,
    pub stable: u64,
}

/// Historia de un archivo con al menos un commit en la ventana.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileHistory {
    pub path: String,
    pub commits: u64,
    pub added: u64,
    pub deleted: u64,
    pub churn: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authors: Option<FileAuthors>,
    /// Solo los archivos elegibles tienen hotspot (código, no generado).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotspot: Option<HotspotScore>,
}

/// Resumen de autores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuthorsSummary {
    pub total: u64,
    pub top: Vec<AuthorTotals>,
}

/// Historia disponible.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HistoryReport {
    pub window: WindowInfo,
    pub commits: CommitStats,
    pub quadrants: QuadrantCounts,
    pub files: Vec<FileHistory>,
    pub authors: AuthorsSummary,
    pub coupling: Coupling,
}

/// Opciones del cálculo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryOptions {
    pub window: WindowParams,
    pub max_files_per_commit: usize,
    pub half_life: HalfLife,
    pub anonymize_authors: bool,
    pub hotspot_threshold: f64,
    pub coupling: CouplingParams,
}

impl Default for HistoryOptions {
    fn default() -> Self {
        Self {
            window: WindowParams::default(),
            max_files_per_commit: DEFAULT_MAX_FILES_PER_COMMIT,
            half_life: HalfLife::default(),
            anonymize_authors: false,
            hotspot_threshold: DEFAULT_THRESHOLD,
            coupling: CouplingParams::default(),
        }
    }
}

/// Calcula el bloque de historia. No depende del orden de `commits` ni de `files`.
pub fn build_history(
    files: &[FileMetrics],
    commits: &[Commit],
    options: &HistoryOptions,
) -> History {
    let Some((window, used)) = select_window(commits, &options.window) else {
        return History::Unavailable {
            reason: UnavailableReason::NoCommits,
        };
    };

    let known: BTreeMap<&str, &FileMetrics> = files
        .iter()
        .filter(|file| !file.generated && !is_excluded_path(&file.path))
        .map(|file| (file.path.as_str(), file))
        .collect();
    let resolved = resolve_commits(&used, options.max_files_per_commit, &|path| {
        known.contains_key(path)
    });

    let churn = churn_by_file(&resolved.commits, window.until, options.half_life);
    let ownership = compute_ownership(&resolved.commits, options.anonymize_authors);
    let coupling = compute_coupling(&resolved.commits, &options.coupling);

    let eligible: Vec<&FileMetrics> = known
        .values()
        .copied()
        .filter(|file| language_kind(&file.language) == Some(LanguageKind::Code))
        .collect();
    let inputs: Vec<(f64, Complexity)> = eligible
        .iter()
        .map(|file| {
            (
                churn.get(&file.path).map_or(0.0, |entry| entry.weighted),
                Complexity::Approximate(file.counts.code),
            )
        })
        .collect();
    let scores = score_files(&inputs, options.hotspot_threshold);

    let mut quadrants = QuadrantCounts::default();
    let mut hotspots: BTreeMap<&str, HotspotScore> = BTreeMap::new();
    for (file, score) in eligible.iter().zip(scores) {
        match score.quadrant {
            Quadrant::Hotspot => quadrants.hotspot += 1,
            Quadrant::ActiveSimple => quadrants.active_simple += 1,
            Quadrant::ComplexStable => quadrants.complex_stable += 1,
            Quadrant::Stable => quadrants.stable += 1,
        }
        hotspots.insert(file.path.as_str(), score);
    }

    let mut entries: Vec<FileHistory> = churn
        .into_iter()
        .map(
            |(
                path,
                FileChurn {
                    commits,
                    added,
                    deleted,
                    weighted,
                },
            )| {
                let hotspot = hotspots.remove(path.as_str());
                FileHistory {
                    authors: ownership.files.get(&path).cloned(),
                    path,
                    commits,
                    added,
                    deleted,
                    churn: weighted,
                    hotspot,
                }
            },
        )
        .collect();
    entries.sort_by(|a, b| {
        let score = |entry: &FileHistory| entry.hotspot.as_ref().map(|h| h.score);
        score(b)
            .partial_cmp(&score(a))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.churn.total_cmp(&a.churn))
            .then_with(|| a.path.cmp(&b.path))
    });

    let total_authors = ownership.authors.len() as u64;
    let mut top_authors = ownership.authors;
    top_authors.truncate(MAX_AUTHORS_LISTED);

    History::Available(Box::new(HistoryReport {
        window: WindowInfo {
            since: format_rfc3339(window.since),
            until: format_rfc3339(window.until),
            reason: window.reason,
            half_life_days: options.half_life.days(),
        },
        commits: CommitStats {
            used: resolved.commits.len() as u64,
            discarded_too_large: resolved.discarded_too_large as u64,
            max_files_per_commit: options.max_files_per_commit as u64,
        },
        quadrants,
        files: entries,
        authors: AuthorsSummary {
            total: total_authors,
            top: top_authors,
        },
        coupling,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::counts::LineCounts;
    use crate::history::{Author, FileChange};
    use crate::time::SECONDS_PER_DAY;

    const END: i64 = 1_800_000_000;
    const DAY: i64 = SECONDS_PER_DAY;

    fn file(path: &str, language: &str, code: u64) -> FileMetrics {
        FileMetrics {
            path: path.to_string(),
            language: language.to_string(),
            counts: LineCounts {
                code,
                comments: 0,
                blank: 0,
            },
            generated: false,
        }
    }

    fn commit(id: usize, age_days: i64, author: (&str, &str), paths: &[&str]) -> Commit {
        Commit {
            id: format!("{id:05}"),
            time: END - age_days * DAY,
            author: Author {
                name: author.0.to_string(),
                email: author.1.to_string(),
            },
            files_changed: paths.len(),
            changes: paths
                .iter()
                .map(|path| FileChange {
                    path: path.to_string(),
                    previous_path: None,
                    added: 10,
                    deleted: 0,
                })
                .collect(),
        }
    }

    const ANA: (&str, &str) = ("Ana", "ana@example.com");
    const LUIS: (&str, &str) = ("Luis", "luis@example.com");

    fn available(history: History) -> HistoryReport {
        match history {
            History::Available(report) => *report,
            other => panic!("{other:?}"),
        }
    }

    fn build(files: &[FileMetrics], commits: &[Commit]) -> HistoryReport {
        available(build_history(files, commits, &HistoryOptions::default()))
    }

    fn paths(report: &HistoryReport) -> Vec<&str> {
        report.files.iter().map(|f| f.path.as_str()).collect()
    }

    #[test]
    fn req_06_without_commits_the_history_is_unavailable() {
        assert_eq!(
            build_history(&[], &[], &HistoryOptions::default()),
            History::Unavailable {
                reason: UnavailableReason::NoCommits
            }
        );
    }

    #[test]
    fn req_06_every_history_error_maps_to_its_reason() {
        let cases = [
            (
                HistoryError::NotARepository,
                UnavailableReason::NotARepository,
            ),
            (HistoryError::GitNotFound, UnavailableReason::GitNotFound),
            (HistoryError::NoCommits, UnavailableReason::NoCommits),
            (
                HistoryError::Unusable("dubious ownership".into()),
                UnavailableReason::RepositoryUnusable,
            ),
        ];
        for (error, reason) in cases {
            assert_eq!(UnavailableReason::from(&error), reason);
        }
    }

    #[test]
    fn req_06_the_window_is_reported_with_dates_reason_and_half_life() {
        let commits = [commit(1, 0, ANA, &["a.rs"]), commit(2, 10, ANA, &["a.rs"])];
        let report = build(&[file("a.rs", "Rust", 10)], &commits);
        assert_eq!(report.window.until, format_rfc3339(END));
        assert_eq!(report.window.since, format_rfc3339(END - 10 * DAY));
        assert_eq!(report.window.reason, WindowReason::WholeHistory);
        assert_eq!(report.window.half_life_days, 90.0);
        assert_eq!(
            (report.commits.used, report.commits.max_files_per_commit),
            (2, 50)
        );
    }

    #[test]
    fn req_07_generated_vendored_and_lock_files_stay_out_of_the_history() {
        let mut generated = file("src/gen.rs", "Rust", 50);
        generated.generated = true;
        let files = [
            file("Cargo.lock", "TOML", 100),
            file("vendor/lib.js", "JavaScript", 100),
            file("web/app.min.js", "JavaScript", 100),
            generated,
            file("src/real.rs", "Rust", 100),
        ];
        let touched = [
            "Cargo.lock",
            "vendor/lib.js",
            "web/app.min.js",
            "src/gen.rs",
            "src/real.rs",
        ];
        let commits: Vec<Commit> = (0..6).map(|i| commit(i, i as i64, ANA, &touched)).collect();
        let report = build(&files, &commits);
        assert_eq!(paths(&report), ["src/real.rs"]);
        assert_eq!(
            report.quadrants.hotspot
                + report.quadrants.stable
                + report.quadrants.active_simple
                + report.quadrants.complex_stable,
            1
        );
        assert!(report.coupling.pairs.is_empty());
    }

    #[test]
    fn req_11_data_files_have_history_and_authors_but_no_hotspot() {
        let files = [
            file("README.md", "Markdown", 0),
            file("package.json", "JSON", 40),
            file("src/a.rs", "Rust", 100),
            file("run.sh", "Shell", 30),
        ];
        let commits = [commit(
            1,
            1,
            ANA,
            &["README.md", "package.json", "src/a.rs", "run.sh"],
        )];
        let report = build(&files, &commits);
        let by_path: BTreeMap<&str, &FileHistory> =
            report.files.iter().map(|f| (f.path.as_str(), f)).collect();
        assert!(by_path["README.md"].hotspot.is_none() && by_path["README.md"].authors.is_some());
        assert!(by_path["package.json"].hotspot.is_none());
        assert_eq!(
            by_path["src/a.rs"].hotspot.as_ref().unwrap().complexity,
            Complexity::Approximate(100)
        );
        assert_eq!(
            by_path["run.sh"].hotspot.as_ref().unwrap().complexity,
            Complexity::Approximate(30)
        );
        // Solo los dos archivos de código entran en el reparto de cuadrantes.
        let total = report.quadrants;
        assert_eq!(
            total.hotspot + total.active_simple + total.complex_stable + total.stable,
            2
        );
    }

    #[test]
    fn req_07_files_without_commits_in_the_window_still_count_in_the_quadrants_but_are_not_listed()
    {
        let files = [
            file("a.rs", "Rust", 10),
            file("b.rs", "Rust", 10),
            file("c.rs", "Rust", 10),
        ];
        let commits = [commit(1, 1, ANA, &["a.rs"])];
        let report = build(&files, &commits);
        assert_eq!(paths(&report), ["a.rs"]);
        let q = report.quadrants;
        assert_eq!(q.hotspot + q.active_simple + q.complex_stable + q.stable, 3);
    }

    #[test]
    fn req_07_commits_of_exactly_fifty_files_count_and_of_fifty_one_are_discarded() {
        let names: Vec<String> = (0..51).map(|i| format!("f{i:02}.rs")).collect();
        let files: Vec<FileMetrics> = names.iter().map(|n| file(n, "Rust", 5)).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let commits = [
            commit(1, 1, ANA, &refs[..50]),
            commit(2, 2, ANA, &refs),
            commit(3, 3, ANA, &refs[..1]),
        ];
        let report = build(&files, &commits);
        assert_eq!(report.commits.used, 2);
        assert_eq!(report.commits.discarded_too_large, 1);
        assert!(report.files.iter().all(|f| f.path != "f50.rs"));

        let options = HistoryOptions {
            max_files_per_commit: 10,
            ..HistoryOptions::default()
        };
        let strict = available(build_history(&files, &commits, &options));
        assert_eq!(
            (strict.commits.used, strict.commits.discarded_too_large),
            (1, 2)
        );
    }

    #[test]
    fn req_07_the_files_are_listed_by_score_then_churn_then_path_with_plain_files_last() {
        let files = [
            file("big.rs", "Rust", 1000),
            file("small.rs", "Rust", 10),
            file("notes.md", "Markdown", 0),
        ];
        let commits = [
            commit(1, 1, ANA, &["big.rs", "notes.md", "small.rs"]),
            commit(2, 2, ANA, &["big.rs", "notes.md"]),
            commit(3, 3, ANA, &["big.rs"]),
        ];
        let report = build(&files, &commits);
        assert_eq!(paths(&report), ["big.rs", "small.rs", "notes.md"]);
    }

    #[test]
    fn req_07_a_hotspot_reaches_the_top_quadrant_with_its_reason() {
        let names: Vec<String> = (0..8).map(|i| format!("f{i}.rs")).collect();
        let files: Vec<FileMetrics> = names
            .iter()
            .enumerate()
            .map(|(i, n)| file(n, "Rust", (i as u64 + 1) * 10))
            .collect();
        let mut commits = Vec::new();
        for (i, name) in names.iter().enumerate() {
            for k in 0..=i {
                commits.push(commit(i * 10 + k, 1, ANA, &[name]));
            }
        }
        let options = HistoryOptions {
            hotspot_threshold: 0.75,
            ..HistoryOptions::default()
        };
        let report = available(build_history(&files, &commits, &options));
        let top = &report.files[0];
        assert_eq!(top.path, "f7.rs");
        let hotspot = top.hotspot.as_ref().unwrap();
        assert_eq!(hotspot.quadrant, Quadrant::Hotspot);
        assert!(
            hotspot
                .reason
                .starts_with("churn percentile 0.9375 >= 0.75 and complexity")
        );
        assert_eq!(report.quadrants.hotspot, 2);
    }

    #[test]
    fn req_08_authors_are_summarized_and_can_be_anonymized() {
        let files = [file("a.rs", "Rust", 10)];
        let commits = [
            commit(1, 1, ANA, &["a.rs"]),
            commit(2, 2, ANA, &["a.rs"]),
            commit(3, 3, LUIS, &["a.rs"]),
        ];
        let plain = build(&files, &commits);
        assert_eq!(plain.authors.total, 2);
        assert_eq!(plain.authors.top[0].name, "Ana");
        assert_eq!(plain.files[0].authors.as_ref().unwrap().top, "Ana");

        let options = HistoryOptions {
            anonymize_authors: true,
            ..HistoryOptions::default()
        };
        let anonymous = available(build_history(&files, &commits, &options));
        assert_eq!(anonymous.authors.top[0].name, "author-1");
        assert_eq!(anonymous.files[0].authors.as_ref().unwrap().top, "author-1");
    }

    #[test]
    fn req_08_only_the_twenty_most_active_authors_are_listed_but_the_total_is_kept() {
        let files = [file("a.rs", "Rust", 10)];
        let emails: Vec<String> = (0..25).map(|i| format!("p{i:02}@example.com")).collect();
        let commits: Vec<Commit> = emails
            .iter()
            .enumerate()
            .map(|(i, email)| commit(i, i as i64, ("Person", email), &["a.rs"]))
            .collect();
        let report = build(&files, &commits);
        assert_eq!(report.authors.total, 25);
        assert_eq!(report.authors.top.len(), MAX_AUTHORS_LISTED);
    }

    #[test]
    fn req_09_coupled_files_are_reported() {
        let files = [file("a.rs", "Rust", 10), file("b/b.rs", "Rust", 10)];
        let commits: Vec<Commit> = (0..5)
            .map(|i| commit(i, i as i64, ANA, &["a.rs", "b/b.rs"]))
            .collect();
        let report = build(&files, &commits);
        assert_eq!(report.coupling.pairs_total, 1);
        assert!(report.coupling.pairs[0].cross_directory);
    }

    #[test]
    fn req_04_the_history_does_not_depend_on_the_order_of_commits_or_files() {
        let files = [
            file("a.rs", "Rust", 10),
            file("b.rs", "Rust", 20),
            file("c.py", "Python", 30),
            file("d.md", "Markdown", 5),
        ];
        let touched: [&[&str]; 4] = [
            &["a.rs", "b.rs"],
            &["a.rs", "c.py"],
            &["b.rs", "d.md"],
            &["a.rs"],
        ];
        let commits: Vec<Commit> = (0..24)
            .map(|i| {
                commit(
                    i,
                    (i * 7) as i64,
                    if i % 3 == 0 { LUIS } else { ANA },
                    touched[i % 4],
                )
            })
            .collect();
        let forward = build_history(&files, &commits, &HistoryOptions::default());

        let mut shuffled_commits = commits.clone();
        shuffled_commits.reverse();
        shuffled_commits.rotate_left(5);
        let mut shuffled_files = files.to_vec();
        shuffled_files.reverse();
        let backward = build_history(
            &shuffled_files,
            &shuffled_commits,
            &HistoryOptions::default(),
        );
        assert_eq!(forward, backward);
    }
}
