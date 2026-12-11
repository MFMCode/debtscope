//! Bloque de historia del informe: ensambla ventana, churn, hotspots, autores y
//! acoplamiento a partir de los commits.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::authors::{AuthorTotals, FileAuthors, compute_ownership};
use crate::churn::{
    DEFAULT_MAX_FILES_PER_COMMIT, FileChurn, HalfLife, churn_by_file, resolve_commits,
};
use crate::complexity::FileComplexity;
use crate::coupling::{CoupledPair, Coupling, CouplingParams, compute_coupling};
use crate::exclude::is_excluded_path;
use crate::history::{Commit, HistoryError, path_key};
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
    TimedOut,
}

impl From<&HistoryError> for UnavailableReason {
    fn from(error: &HistoryError) -> Self {
        match error {
            HistoryError::NotARepository => Self::NotARepository,
            HistoryError::GitNotFound => Self::GitNotFound,
            HistoryError::NoCommits => Self::NoCommits,
            HistoryError::Unusable(_) => Self::RepositoryUnusable,
            HistoryError::TimedOut(_) => Self::TimedOut,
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

/// Nombre que el archivo tiene en disco para una clave de ruta.
fn display_path(known: &BTreeMap<String, &FileMetrics>, key: &str) -> String {
    known
        .get(key)
        .map_or_else(|| key.to_string(), |file| file.path.clone())
}

/// Parejas con los nombres del disco, otra vez con `a < b` y en el orden del informe.
fn display_pairs(
    known: &BTreeMap<String, &FileMetrics>,
    pairs: Vec<CoupledPair>,
) -> Vec<CoupledPair> {
    let mut shown: Vec<CoupledPair> = pairs
        .into_iter()
        .map(|mut pair| {
            pair.a = display_path(known, &pair.a);
            pair.b = display_path(known, &pair.b);
            if pair.a.cmp(&pair.b) == std::cmp::Ordering::Greater {
                std::mem::swap(&mut pair.a, &mut pair.b);
                std::mem::swap(&mut pair.commits_a, &mut pair.commits_b);
            }
            pair
        })
        .collect();
    shown.sort_by(|x, y| {
        y.degree
            .total_cmp(&x.degree)
            .then_with(|| y.shared.cmp(&x.shared))
            .then_with(|| x.a.cmp(&y.a))
            .then_with(|| x.b.cmp(&y.b))
    });
    shown
}

/// Complejidad con la que un archivo entra en los hotspots: la del informe y,
/// si no la lleva, sus líneas de código como estimación.
fn complexity_of(file: &FileMetrics) -> Complexity {
    match &file.complexity {
        Some(FileComplexity::Structural { value, .. }) => Complexity::Structural(*value),
        Some(FileComplexity::Approximate { value, .. }) => Complexity::Approximate(*value),
        None => Complexity::Approximate(file.counts.code),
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

    // Las rutas de la historia y las del recorrido se comparan por su clave
    // normalizada; el informe usa siempre el nombre que tiene el archivo en disco.
    let mut known: BTreeMap<String, &FileMetrics> = BTreeMap::new();
    for file in files
        .iter()
        .filter(|file| !file.generated && !is_excluded_path(&file.path))
    {
        known.entry(path_key(&file.path)).or_insert(file);
    }
    let resolved = resolve_commits(&used, options.max_files_per_commit, &|key| {
        known.contains_key(key)
    });

    let churn = churn_by_file(&resolved.commits, window.until, options.half_life);
    let ownership = compute_ownership(&resolved.commits, options.anonymize_authors);
    let coupling = compute_coupling(&resolved.commits, &options.coupling);

    let eligible: Vec<(&String, &FileMetrics)> = known
        .iter()
        .map(|(key, file)| (key, *file))
        .filter(|(_, file)| language_kind(&file.language) == Some(LanguageKind::Code))
        .collect();
    let inputs: Vec<(f64, Complexity)> = eligible
        .iter()
        .map(|(key, file)| {
            (
                churn.get(*key).map_or(0.0, |entry| entry.weighted),
                complexity_of(file),
            )
        })
        .collect();
    let scores = score_files(&inputs, options.hotspot_threshold);

    let mut quadrants = QuadrantCounts::default();
    let mut hotspots: BTreeMap<&str, HotspotScore> = BTreeMap::new();
    for ((key, _), score) in eligible.iter().zip(scores) {
        match score.quadrant {
            Quadrant::Hotspot => quadrants.hotspot += 1,
            Quadrant::ActiveSimple => quadrants.active_simple += 1,
            Quadrant::ComplexStable => quadrants.complex_stable += 1,
            Quadrant::Stable => quadrants.stable += 1,
        }
        hotspots.insert(key.as_str(), score);
    }

    let mut entries: Vec<FileHistory> = churn
        .into_iter()
        .map(
            |(
                key,
                FileChurn {
                    commits,
                    added,
                    deleted,
                    weighted,
                },
            )| {
                let hotspot = hotspots.remove(key.as_str());
                FileHistory {
                    authors: ownership.files.get(&key).cloned(),
                    path: display_path(&known, &key),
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

    let coupling = Coupling {
        pairs_total: coupling.pairs_total,
        pairs: display_pairs(&known, coupling.pairs),
    };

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
            complexity: None,
        }
    }

    fn commit(id: usize, age_days: i64, author: (&str, &str), paths: &[&str]) -> Commit {
        commit_at(id, END - age_days * DAY, author, paths)
    }

    fn commit_at(id: usize, time: i64, author: (&str, &str), paths: &[&str]) -> Commit {
        Commit {
            id: format!("{id:05}"),
            time,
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

    proptest::proptest! {
        /// Un repositorio hostil puede declarar cualquier fecha: nunca debe haber desbordes.
        #[test]
        fn rnf_04_any_commit_time_is_handled_without_overflow(
            times in proptest::collection::vec(proptest::prelude::any::<i64>(), 1..12),
            half_life in 0.000_001f64..1e9,
            manual in proptest::prelude::any::<bool>(),
        ) {
            let files = [file("a.rs", "Rust", 10)];
            let commits: Vec<Commit> = times
                .iter()
                .enumerate()
                .map(|(index, time)| commit_at(index, *time, ANA, &["a.rs"]))
                .collect();
            let mut options = HistoryOptions {
                half_life: HalfLife::new(half_life).unwrap(),
                ..HistoryOptions::default()
            };
            if manual {
                options.window.request = crate::window::WindowRequest::Range {
                    since: Some(times[0]),
                    until: times.get(1).copied(),
                };
            }
            match build_history(&files, &commits, &options) {
                History::Available(report) => {
                    proptest::prop_assert!(report.files.iter().all(|f| f.churn.is_finite() && f.churn >= 0.0));
                }
                History::Unavailable { .. } => {}
            }
        }
    }

    #[test]
    fn req_06_history_paths_match_files_whose_names_are_stored_decomposed() {
        // El recorrido devuelve `ü.rs` descompuesto (macOS) y Git lo guarda compuesto.
        let on_disk = "dir/u\u{308}.rs";
        let in_git = "dir/\u{fc}.rs";
        let files = [file(on_disk, "Rust", 10), file("dir/b.rs", "Rust", 10)];
        let commits: Vec<Commit> = (0..6)
            .map(|i| commit(i, i as i64, ANA, &[in_git, "dir/b.rs"]))
            .collect();
        let report = build(&files, &commits);
        let paths: Vec<&str> = report.files.iter().map(|f| f.path.as_str()).collect();
        assert!(
            paths.contains(&on_disk) && !paths.contains(&in_git),
            "{paths:?}"
        );
        assert_eq!(
            report
                .files
                .iter()
                .find(|f| f.path == on_disk)
                .unwrap()
                .commits,
            6
        );
        let pair = &report.coupling.pairs[0];
        assert!(
            [&pair.a, &pair.b].contains(&&on_disk.to_string()),
            "{pair:?}"
        );
        assert!(pair.a < pair.b);
    }

    #[test]
    fn req_09_coupled_pairs_keep_a_before_b_after_mapping_to_disk_names() {
        // Compuesta, `ü` va después de `z`; descompuesta (`u` + acento), antes.
        let on_disk = "u\u{308}.rs";
        let files = [file(on_disk, "Rust", 10), file("z.rs", "Rust", 10)];
        let mut commits: Vec<Commit> = (0..5)
            .map(|i| commit(i, i as i64, ANA, &["\u{fc}.rs", "z.rs"]))
            .collect();
        commits.extend((5..7).map(|i| commit(i, i as i64, ANA, &["z.rs"])));
        let pair = &build(&files, &commits).coupling.pairs[0];
        assert_eq!((pair.a.as_str(), pair.b.as_str()), (on_disk, "z.rs"));
        assert_eq!((pair.commits_a, pair.commits_b), (5, 7));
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
            (
                HistoryError::TimedOut(std::time::Duration::from_secs(120)),
                UnavailableReason::TimedOut,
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
    fn req_07_the_four_quadrants_are_counted_separately() {
        // (rango de churn, rango de complejidad) de ocho archivos, como en `hotspot.rs`.
        let ranks = [
            (7, 7),
            (6, 0),
            (0, 6),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 4),
            (5, 5),
        ];
        let names: Vec<String> = (0..8).map(|i| format!("f{i}.rs")).collect();
        let files: Vec<FileMetrics> = names
            .iter()
            .zip(ranks)
            .map(|(name, (_, complexity))| file(name, "Rust", (complexity as u64 + 1) * 10))
            .collect();
        let mut commits = Vec::new();
        for (name, (churn, _)) in names.iter().zip(ranks) {
            for round in 0..=churn {
                commits.push(commit(commits.len(), 1 + round as i64 % 2, ANA, &[name]));
            }
        }
        let options = HistoryOptions {
            hotspot_threshold: 0.75,
            ..HistoryOptions::default()
        };
        let report = available(build_history(&files, &commits, &options));
        assert_eq!(
            report.quadrants,
            QuadrantCounts {
                hotspot: 1,
                active_simple: 1,
                complex_stable: 1,
                stable: 5
            }
        );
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

    // --- Complejidad cognitiva en los hotspots (fase 3) ---

    use crate::complexity::ApproxReason;

    fn with_complexity(path: &str, code: u64, complexity: FileComplexity) -> FileMetrics {
        FileMetrics {
            complexity: Some(complexity),
            ..file(path, "Rust", code)
        }
    }

    fn structural(value: u64, partial: bool) -> FileComplexity {
        FileComplexity::Structural {
            value,
            functions: 1,
            worst: None,
            partial,
        }
    }

    fn hotspot_of<'a>(report: &'a HistoryReport, path: &str) -> &'a HotspotScore {
        report
            .files
            .iter()
            .find(|f| f.path == path)
            .and_then(|f| f.hotspot.as_ref())
            .unwrap()
    }

    #[test]
    fn req_11_a_short_but_complex_file_ranks_above_a_long_simple_one() {
        // Mismo churn: A tiene 400 líneas y complejidad 3; B, 80 líneas y 40.
        let commits = [commit(1, 1, ANA, &["a.rs", "b.rs"])];
        let by_lines = [file("a.rs", "Rust", 400), file("b.rs", "Rust", 80)];
        let by_lines = build(&by_lines, &commits);
        assert!(hotspot_of(&by_lines, "a.rs").score > hotspot_of(&by_lines, "b.rs").score);

        let structural_files = [
            with_complexity("a.rs", 400, structural(3, false)),
            with_complexity("b.rs", 80, structural(40, false)),
        ];
        let report = build(&structural_files, &commits);
        let (a, b) = (hotspot_of(&report, "a.rs"), hotspot_of(&report, "b.rs"));
        assert!(b.score > a.score, "{} frente a {}", b.score, a.score);
        assert_eq!(b.complexity, Complexity::Structural(40));
        assert_eq!(a.complexity, Complexity::Structural(3));
        assert!(b.reason.ends_with("(cognitive complexity)"), "{}", b.reason);
    }

    #[test]
    fn req_11_a_partial_structural_file_still_counts_as_structural() {
        let commits = [commit(1, 1, ANA, &["a.rs"])];
        let report = build(&[with_complexity("a.rs", 9, structural(5, true))], &commits);
        assert_eq!(
            hotspot_of(&report, "a.rs").complexity,
            Complexity::Structural(5)
        );
    }

    #[test]
    fn req_11_approximate_files_keep_their_own_percentile_group() {
        let files = [
            with_complexity("a.rs", 10, structural(1, false)),
            with_complexity("b.rs", 10, structural(9, false)),
            with_complexity(
                "c.rs",
                10,
                FileComplexity::Approximate {
                    value: 500,
                    reason: ApproxReason::Timeout,
                },
            ),
        ];
        let commits = [commit(1, 1, ANA, &["a.rs", "b.rs", "c.rs"])];
        let report = build(&files, &commits);
        let c = hotspot_of(&report, "c.rs");
        // El valor aproximado son sus líneas de código, y solo compite con su grupo.
        assert_eq!(c.complexity, Complexity::Approximate(500));
        assert_eq!(c.complexity_percentile, 0.5);
        assert_eq!(hotspot_of(&report, "a.rs").complexity_percentile, 0.25);
        assert_eq!(hotspot_of(&report, "b.rs").complexity_percentile, 0.75);
        assert!(
            c.reason.ends_with("(lines of code, approximate)"),
            "{}",
            c.reason
        );
    }

    #[test]
    fn req_11_the_approximate_value_comes_from_the_report_not_from_the_line_count() {
        let files = [with_complexity(
            "a.rs",
            10,
            FileComplexity::Approximate {
                value: 77,
                reason: ApproxReason::NoGrammar,
            },
        )];
        let commits = [commit(1, 1, ANA, &["a.rs"])];
        let report = build(&files, &commits);
        assert_eq!(
            hotspot_of(&report, "a.rs").complexity,
            Complexity::Approximate(77)
        );
    }

    #[test]
    fn req_12_the_extra_metrics_of_the_worst_function_do_not_change_the_hotspots() {
        use crate::complexity::FunctionComplexity;
        let worst = |lines, max_nesting| FileComplexity::Structural {
            value: 9,
            functions: 1,
            worst: Some(FunctionComplexity {
                name: "f".into(),
                line: 1,
                value: 9,
                lines,
                max_nesting,
            }),
            partial: false,
        };
        let commits = [commit(1, 1, ANA, &["a.rs", "b.rs"])];
        let report = |a: FileComplexity, b: FileComplexity| {
            build(
                &[
                    with_complexity("a.rs", 50, a),
                    with_complexity("b.rs", 50, b),
                ],
                &commits,
            )
        };
        assert_eq!(
            report(worst(Some(3), 1), worst(Some(900), 7)),
            report(worst(Some(900), 7), worst(None, 0))
        );
    }
}
