//! Churn: cuánto cambia cada archivo en la ventana, con decaimiento temporal.
//!
//! Primero se resuelven los commits (descarte de los masivos, renombrados y
//! filtro de archivos) y después se calcula el churn sobre ese resultado, que
//! también usan los autores y el acoplamiento.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::history::{Commit, path_key};
use crate::time::SECONDS_PER_DAY;

/// Límite de archivos por commit a partir del cual un commit se descarta.
pub const DEFAULT_MAX_FILES_PER_COMMIT: usize = 50;

/// Vida media del decaimiento, en días.
pub const DEFAULT_HALF_LIFE_DAYS: f64 = 90.0;

/// Parámetro inválido.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParamsError {
    #[error("the half-life must be a positive number of days")]
    HalfLife,
}

/// Vida media validada: un número finito mayor que cero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HalfLife(f64);

impl HalfLife {
    pub fn new(days: f64) -> Result<Self, ParamsError> {
        if days.is_finite() && days > 0.0 {
            Ok(Self(days))
        } else {
            Err(ParamsError::HalfLife)
        }
    }

    pub fn days(self) -> f64 {
        self.0
    }
}

impl Default for HalfLife {
    fn default() -> Self {
        Self(DEFAULT_HALF_LIFE_DAYS)
    }
}

/// Cambio de un archivo en un commit, con la ruta ya resuelta a su nombre actual
/// y normalizada con [`path_key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChange {
    pub path: String,
    pub added: u64,
    pub deleted: u64,
}

/// Commit usado en el análisis, con sus cambios ordenados por ruta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCommit<'a> {
    pub commit: &'a Commit,
    pub changes: Vec<ResolvedChange>,
}

/// Resultado de resolver los commits de la ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved<'a> {
    /// Commits usados, del más reciente al más antiguo.
    pub commits: Vec<ResolvedCommit<'a>>,
    pub discarded_too_large: usize,
}

/// Descarta los commits con más de `max_files` archivos, atribuye los cambios
/// anteriores a un renombrado al nombre actual y conserva solo los archivos para
/// los que `is_tracked` devuelve `true`. Las rutas se normalizan con [`path_key`]
/// antes de compararlas y `is_tracked` las recibe ya normalizadas.
///
/// Un commit masivo no aporta cambios ni renombrados. Los cambios de un mismo
/// archivo dentro de un commit se agrupan. El resultado no depende del orden de
/// `commits`.
pub fn resolve_commits<'a>(
    commits: &[&'a Commit],
    max_files: usize,
    is_tracked: &dyn Fn(&str) -> bool,
) -> Resolved<'a> {
    let mut sorted = commits.to_vec();
    sorted.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.id.cmp(&b.id)));

    let mut alias: BTreeMap<String, String> = BTreeMap::new();
    let mut resolved = Vec::new();
    let mut discarded_too_large = 0;

    for commit in sorted {
        if commit.files_changed > max_files {
            discarded_too_large += 1;
            continue;
        }
        let mut by_path: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for change in &commit.changes {
            let path = path_key(&change.path);
            let current = alias.get(&path).cloned().unwrap_or(path);
            if let Some(previous) = &change.previous_path {
                alias.insert(path_key(previous), current.clone());
            }
            if is_tracked(&current) {
                let entry = by_path.entry(current).or_default();
                entry.0 += change.added;
                entry.1 += change.deleted;
            }
        }
        resolved.push(ResolvedCommit {
            commit,
            changes: by_path
                .into_iter()
                .map(|(path, (added, deleted))| ResolvedChange {
                    path,
                    added,
                    deleted,
                })
                .collect(),
        });
    }

    Resolved {
        commits: resolved,
        discarded_too_large,
    }
}

/// Churn de un archivo en la ventana.
#[derive(Debug, Clone, PartialEq)]
pub struct FileChurn {
    pub commits: u64,
    pub added: u64,
    pub deleted: u64,
    /// Líneas cambiadas ponderadas por `0,5^(edad / vida_media)`, a 6 decimales.
    pub weighted: f64,
}

/// Churn por archivo de los commits resueltos. `until` es el fin de la ventana.
///
/// La suma sigue el orden de los commits (del más reciente al más antiguo), por
/// lo que el resultado es reproducible.
pub fn churn_by_file(
    commits: &[ResolvedCommit<'_>],
    until: i64,
    half_life: HalfLife,
) -> BTreeMap<String, FileChurn> {
    let mut files: BTreeMap<String, FileChurn> = BTreeMap::new();
    for resolved in commits {
        let age_days =
            until.saturating_sub(resolved.commit.time).max(0) as f64 / SECONDS_PER_DAY as f64;
        let weight = (-(age_days / half_life.days())).exp2();
        for change in &resolved.changes {
            let entry = files.entry(change.path.clone()).or_insert(FileChurn {
                commits: 0,
                added: 0,
                deleted: 0,
                weighted: 0.0,
            });
            entry.commits += 1;
            entry.added += change.added;
            entry.deleted += change.deleted;
            entry.weighted += (change.added + change.deleted) as f64 * weight;
        }
    }
    for churn in files.values_mut() {
        churn.weighted = round_significant(churn.weighted);
    }
    files
}

/// Redondea a 6 decimales para que la salida no dependa de la última cifra del
/// coma flotante.
pub(crate) fn round6(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

/// Cifras significativas que se conservan en los valores que pueden ser muy
/// pequeños, como el churn de un cambio antiguo.
const SIGNIFICANT_DIGITS: i32 = 9;

/// Redondea a 9 cifras significativas. A diferencia de `round6`, no convierte en
/// cero los pesos diminutos de los cambios antiguos, por lo que sigue ordenando
/// archivos cuyo último cambio fue hace años.
pub(crate) fn round_significant(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let magnitude = value.abs().log10().floor() as i32;
    let scale = 10f64.powi(SIGNIFICANT_DIGITS - 1 - magnitude);
    let rounded = (value * scale).round() / scale;
    if rounded.is_finite() { rounded } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{Author, FileChange};
    use proptest::prelude::*;

    const DAY: i64 = SECONDS_PER_DAY;
    const END: i64 = 1_800_000_000;

    fn change(path: &str, added: u64, deleted: u64) -> FileChange {
        FileChange {
            path: path.to_string(),
            previous_path: None,
            added,
            deleted,
        }
    }

    fn rename(from: &str, to: &str) -> FileChange {
        FileChange {
            path: to.to_string(),
            previous_path: Some(from.to_string()),
            added: 0,
            deleted: 0,
        }
    }

    fn commit(id: &str, time: i64, changes: Vec<FileChange>) -> Commit {
        Commit {
            id: id.to_string(),
            time,
            author: Author {
                name: "Ana".to_string(),
                email: "ana@example.com".to_string(),
            },
            files_changed: changes.len(),
            changes,
        }
    }

    fn all(_: &str) -> bool {
        true
    }

    fn churn_of(commits: &[Commit]) -> BTreeMap<String, FileChurn> {
        let refs: Vec<&Commit> = commits.iter().collect();
        let resolved = resolve_commits(&refs, 50, &all);
        churn_by_file(&resolved.commits, END, HalfLife::default())
    }

    #[test]
    fn req_07_the_half_life_halves_the_weight_and_the_raw_churn_is_not_weighted() {
        let commits = [
            commit("new", END, vec![change("a.rs", 10, 10)]),
            commit("old", END - 90 * DAY, vec![change("a.rs", 10, 10)]),
        ];
        let churn = &churn_of(&commits)["a.rs"];
        assert_eq!(churn.weighted, 30.0);
        assert_eq!((churn.added, churn.deleted, churn.commits), (20, 20, 2));
    }

    #[test]
    fn req_07_the_weight_is_a_quarter_after_two_half_lives_and_a_commit_at_the_end_weighs_one() {
        let commits = [
            commit("a", END, vec![change("x.rs", 4, 0)]),
            commit("b", END - 180 * DAY, vec![change("y.rs", 4, 0)]),
        ];
        let churn = churn_of(&commits);
        assert_eq!(churn["x.rs"].weighted, 4.0);
        assert_eq!(churn["y.rs"].weighted, 1.0);
    }

    #[test]
    fn req_07_a_custom_half_life_changes_the_weight() {
        let commits = [commit("a", END - 30 * DAY, vec![change("x.rs", 8, 0)])];
        let refs: Vec<&Commit> = commits.iter().collect();
        let resolved = resolve_commits(&refs, 50, &all);
        let churn = churn_by_file(&resolved.commits, END, HalfLife::new(30.0).unwrap());
        assert_eq!(churn["x.rs"].weighted, 4.0);
    }

    #[test]
    fn req_07_a_commit_after_the_window_end_is_not_given_extra_weight() {
        let commits = [commit("future", END + 10 * DAY, vec![change("x.rs", 5, 0)])];
        assert_eq!(churn_of(&commits)["x.rs"].weighted, 5.0);
    }

    #[test]
    fn req_07_the_weighted_sum_keeps_nine_significant_digits() {
        let commits = [commit("a", END - 7 * DAY, vec![change("x.rs", 1, 0)])];
        let weighted = churn_of(&commits)["x.rs"].weighted;
        assert_eq!(weighted, 0.947_516_008);
    }

    #[test]
    fn req_07_old_changes_keep_a_tiny_but_ordered_weight_instead_of_zero() {
        let commits = [
            commit("a", END - 3650 * DAY, vec![change("ten_years.rs", 10, 0)]),
            commit("b", END - 3700 * DAY, vec![change("older.rs", 10, 0)]),
        ];
        let churn = churn_of(&commits);
        assert!(churn["ten_years.rs"].weighted > 0.0);
        assert!(churn["ten_years.rs"].weighted > churn["older.rs"].weighted);
        assert!(churn["older.rs"].weighted > 0.0);
    }

    #[test]
    fn req_07_significant_rounding_handles_zero_huge_tiny_and_non_finite_values() {
        assert_eq!(round_significant(0.0), 0.0);
        assert_eq!(round_significant(123_456_789_012.0), 123_456_789_000.0);
        assert_eq!(round_significant(0.000_123_456_789_01), 0.000_123_456_789);
        assert_eq!(round_significant(-2.5), -2.5);
        assert!(round_significant(f64::NAN).is_nan());
        assert_eq!(round_significant(f64::INFINITY), f64::INFINITY);
        assert_eq!(round_significant(1e-320), 1e-320);
    }

    #[test]
    fn rnf_04_extreme_commit_times_do_not_overflow_the_age() {
        let commits = [
            commit("min", i64::MIN, vec![change("a.rs", 5, 0)]),
            commit("max", i64::MAX, vec![change("b.rs", 5, 0)]),
        ];
        let refs: Vec<&Commit> = commits.iter().collect();
        let resolved = resolve_commits(&refs, 50, &all);
        let churn = churn_by_file(&resolved.commits, i64::MAX, HalfLife::default());
        assert_eq!(churn["a.rs"].weighted, 0.0);
        assert_eq!(churn["b.rs"].weighted, 5.0);
        let reversed = churn_by_file(&resolved.commits, i64::MIN, HalfLife::default());
        assert_eq!(reversed["a.rs"].weighted, 5.0);
    }

    #[test]
    fn req_07_the_half_life_must_be_a_positive_finite_number() {
        for days in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(HalfLife::new(days), Err(ParamsError::HalfLife), "{days}");
        }
        assert_eq!(HalfLife::new(0.5).unwrap().days(), 0.5);
        assert_eq!(HalfLife::default().days(), 90.0);
    }

    #[test]
    fn req_07_commits_over_the_limit_are_discarded_and_counted() {
        let big = |id: &str, files: usize| {
            commit(
                id,
                END,
                (0..files)
                    .map(|i| change(&format!("f{i}.rs"), 1, 0))
                    .collect(),
            )
        };
        let commits = [
            big("limit", 50),
            big("over", 51),
            commit("small", END, vec![change("s.rs", 1, 0)]),
        ];
        let refs: Vec<&Commit> = commits.iter().collect();
        let resolved = resolve_commits(&refs, 50, &all);
        assert_eq!(resolved.discarded_too_large, 1);
        assert_eq!(resolved.commits.len(), 2);

        let strict = resolve_commits(&refs, 10, &all);
        assert_eq!((strict.discarded_too_large, strict.commits.len()), (2, 1));
    }

    #[test]
    fn req_07_a_mass_commit_adds_no_churn_even_if_the_source_listed_its_files() {
        let mut mass = commit("mass", END, vec![change("a.rs", 100, 100)]);
        mass.files_changed = 200;
        let commits = [mass, commit("n", END, vec![change("b.rs", 1, 1)])];
        let churn = churn_of(&commits);
        assert!(!churn.contains_key("a.rs"));
        assert_eq!(churn["b.rs"].weighted, 2.0);
    }

    #[test]
    fn req_07_changes_before_a_rename_count_for_the_current_name() {
        let commits = [
            commit("1", END - 30 * DAY, vec![change("a.rs", 5, 0)]),
            commit("2", END - 20 * DAY, vec![rename("a.rs", "b.rs")]),
            commit("3", END - 10 * DAY, vec![change("b.rs", 3, 0)]),
        ];
        let churn = churn_of(&commits);
        assert_eq!(churn.keys().collect::<Vec<_>>(), ["b.rs"]);
        assert_eq!((churn["b.rs"].commits, churn["b.rs"].added), (3, 8));
    }

    #[test]
    fn req_07_chained_renames_resolve_to_the_latest_name() {
        let commits = [
            commit("1", END - 40 * DAY, vec![change("a.rs", 1, 0)]),
            commit("2", END - 30 * DAY, vec![rename("a.rs", "b.rs")]),
            commit("3", END - 20 * DAY, vec![change("b.rs", 1, 0)]),
            commit("4", END - 10 * DAY, vec![rename("b.rs", "c.rs")]),
        ];
        let churn = churn_of(&commits);
        assert_eq!(churn.keys().collect::<Vec<_>>(), ["c.rs"]);
        assert_eq!(churn["c.rs"].commits, 4);
    }

    #[test]
    fn req_07_a_new_file_created_at_an_old_name_after_a_rename_stays_separate() {
        let commits = [
            commit("1", END - 30 * DAY, vec![change("a.rs", 5, 0)]),
            commit("2", END - 20 * DAY, vec![rename("a.rs", "b.rs")]),
            commit("3", END - 10 * DAY, vec![change("a.rs", 7, 0)]),
        ];
        let churn = churn_of(&commits);
        assert_eq!((churn["a.rs"].commits, churn["a.rs"].added), (1, 7));
        assert_eq!((churn["b.rs"].commits, churn["b.rs"].added), (2, 5));
    }

    #[test]
    fn req_07_files_outside_the_tree_or_excluded_are_ignored() {
        let commits = [commit(
            "1",
            END,
            vec![
                change("a.rs", 1, 0),
                change("gone.rs", 9, 9),
                change("Cargo.lock", 50, 50),
            ],
        )];
        let refs: Vec<&Commit> = commits.iter().collect();
        let tracked = |path: &str| path == "a.rs";
        let resolved = resolve_commits(&refs, 50, &tracked);
        let churn = churn_by_file(&resolved.commits, END, HalfLife::default());
        assert_eq!(churn.keys().collect::<Vec<_>>(), ["a.rs"]);
        assert_eq!(resolved.commits.len(), 1);
    }

    #[test]
    fn req_07_two_changes_to_the_same_current_file_in_one_commit_count_once() {
        let commits = [
            commit(
                "old",
                END - 20 * DAY,
                vec![change("a.rs", 1, 0), change("b.rs", 2, 0)],
            ),
            commit("new", END - 10 * DAY, vec![rename("a.rs", "b.rs")]),
        ];
        let churn = churn_of(&commits);
        assert_eq!((churn["b.rs"].commits, churn["b.rs"].added), (2, 3));
    }

    #[test]
    fn req_07_binary_changes_count_as_a_commit_with_zero_churn() {
        let commits = [commit("1", END, vec![change("logo.png", 0, 0)])];
        let churn = &churn_of(&commits)["logo.png"];
        assert_eq!((churn.commits, churn.weighted), (1, 0.0));
    }

    proptest! {
        #[test]
        fn req_07_weighted_churn_never_exceeds_raw_churn(
            ages in proptest::collection::vec((0i64..2000, 0u64..500, 0u64..500), 1..30),
        ) {
            let commits: Vec<Commit> = ages
                .iter()
                .enumerate()
                .map(|(i, (age, added, deleted))| {
                    commit(&format!("{i:03}"), END - age * DAY, vec![change("a.rs", *added, *deleted)])
                })
                .collect();
            let churn = churn_of(&commits);
            if let Some(file) = churn.get("a.rs") {
                prop_assert!(file.weighted <= (file.added + file.deleted) as f64);
            }
        }

        #[test]
        fn req_07_adding_a_change_never_lowers_the_weighted_churn(
            ages in proptest::collection::vec((0i64..2000, 1u64..500), 1..20),
            extra_age in 0i64..2000,
            extra_lines in 1u64..500,
        ) {
            let mut commits: Vec<Commit> = ages
                .iter()
                .enumerate()
                .map(|(i, (age, lines))| commit(&format!("{i:03}"), END - age * DAY, vec![change("a.rs", *lines, 0)]))
                .collect();
            let before = churn_of(&commits)["a.rs"].weighted;
            commits.push(commit("zzz", END - extra_age * DAY, vec![change("a.rs", extra_lines, 0)]));
            let after = churn_of(&commits)["a.rs"].weighted;
            prop_assert!(after >= before);
        }

        #[test]
        fn req_07_the_result_does_not_depend_on_the_order_of_the_commits(
            ages in proptest::collection::vec((0i64..2000, 0u64..500), 1..20),
        ) {
            let commits: Vec<Commit> = ages
                .iter()
                .enumerate()
                .map(|(i, (age, lines))| commit(&format!("{i:03}"), END - age * DAY, vec![change("a.rs", *lines, 1)]))
                .collect();
            let mut reversed = commits.clone();
            reversed.reverse();
            prop_assert_eq!(churn_of(&commits), churn_of(&reversed));
        }
    }
}
