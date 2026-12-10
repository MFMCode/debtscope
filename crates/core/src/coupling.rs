//! Acoplamiento temporal: archivos que cambian juntos con frecuencia.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::churn::{ResolvedCommit, round6};

/// Commits compartidos mínimos para considerar una pareja.
pub const DEFAULT_MIN_SHARED: u64 = 5;

/// Grado mínimo para considerar una pareja.
pub const DEFAULT_MIN_DEGREE: f64 = 0.30;

/// Parejas que se incluyen en el informe.
pub const MAX_PAIRS_LISTED: usize = 100;

/// Umbrales del acoplamiento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CouplingParams {
    pub min_shared: u64,
    pub min_degree: f64,
}

impl Default for CouplingParams {
    fn default() -> Self {
        Self {
            min_shared: DEFAULT_MIN_SHARED,
            min_degree: DEFAULT_MIN_DEGREE,
        }
    }
}

/// Pareja de archivos acoplados, con `a < b` por orden de ruta.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoupledPair {
    pub a: String,
    pub b: String,
    pub shared: u64,
    pub commits_a: u64,
    pub commits_b: u64,
    pub degree: f64,
    /// Si los archivos están en carpetas distintas.
    pub cross_directory: bool,
}

/// Resultado del acoplamiento.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Coupling {
    /// Parejas que cumplen los umbrales, antes de recortar la lista.
    pub pairs_total: usize,
    /// Las primeras [`MAX_PAIRS_LISTED`], por grado, commits compartidos y rutas.
    pub pairs: Vec<CoupledPair>,
}

/// `grado = compartidos / media(commits_a, commits_b)`. Simétrico en `a` y `b`.
pub fn coupling_degree(shared: u64, commits_a: u64, commits_b: u64) -> f64 {
    let total = commits_a + commits_b;
    if total == 0 {
        return 0.0;
    }
    2.0 * shared as f64 / total as f64
}

fn parent_directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// Calcula el acoplamiento temporal de los commits usados.
///
/// Solo se forman parejas entre archivos con al menos `min_shared` commits,
/// porque una pareja no puede compartir más de lo que tiene cada archivo; así el
/// número de parejas no crece con los archivos de pocos cambios.
pub fn compute_coupling(commits: &[ResolvedCommit<'_>], params: &CouplingParams) -> Coupling {
    let mut commit_counts: BTreeMap<&str, u64> = BTreeMap::new();
    for resolved in commits {
        for change in &resolved.changes {
            *commit_counts.entry(change.path.as_str()).or_default() += 1;
        }
    }

    let candidates: Vec<&str> = commit_counts
        .iter()
        .filter(|(_, count)| **count >= params.min_shared)
        .map(|(path, _)| *path)
        .collect();
    let ids: HashMap<&str, u32> = candidates
        .iter()
        .enumerate()
        .map(|(id, path)| (*path, id as u32))
        .collect();

    let mut shared: HashMap<(u32, u32), u64> = HashMap::new();
    for resolved in commits {
        let mut present: Vec<u32> = resolved
            .changes
            .iter()
            .filter_map(|change| ids.get(change.path.as_str()).copied())
            .collect();
        present.sort_unstable();
        present.dedup();
        for (position, first) in present.iter().enumerate() {
            for second in &present[position + 1..] {
                *shared.entry((*first, *second)).or_default() += 1;
            }
        }
    }

    let mut pairs: Vec<CoupledPair> = shared
        .into_iter()
        .filter(|(_, count)| *count >= params.min_shared)
        .filter_map(|((first, second), count)| {
            let a = candidates[first as usize];
            let b = candidates[second as usize];
            let (commits_a, commits_b) = (commit_counts[a], commit_counts[b]);
            let degree = round6(coupling_degree(count, commits_a, commits_b));
            (degree >= params.min_degree).then(|| CoupledPair {
                a: a.to_string(),
                b: b.to_string(),
                shared: count,
                commits_a,
                commits_b,
                degree,
                cross_directory: parent_directory(a) != parent_directory(b),
            })
        })
        .collect();

    pairs.sort_by(|x, y| {
        y.degree
            .total_cmp(&x.degree)
            .then_with(|| y.shared.cmp(&x.shared))
            .then_with(|| x.a.cmp(&y.a))
            .then_with(|| x.b.cmp(&y.b))
    });
    let pairs_total = pairs.len();
    pairs.truncate(MAX_PAIRS_LISTED);
    Coupling { pairs_total, pairs }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::churn::ResolvedChange;
    use crate::history::{Author, Commit};
    use proptest::prelude::*;

    fn commit(id: usize) -> Commit {
        Commit {
            id: format!("{id:05}"),
            time: 1_800_000_000 - id as i64,
            author: Author {
                name: "Ana".to_string(),
                email: "ana@example.com".to_string(),
            },
            files_changed: 0,
            changes: Vec::new(),
        }
    }

    /// Cada elemento de `touched` es la lista de archivos de un commit.
    fn compute(touched: &[Vec<&str>], params: &CouplingParams) -> Coupling {
        let commits: Vec<Commit> = (0..touched.len()).map(commit).collect();
        let resolved: Vec<ResolvedCommit<'_>> = commits
            .iter()
            .zip(touched)
            .map(|(commit, paths)| ResolvedCommit {
                commit,
                changes: paths
                    .iter()
                    .map(|path| ResolvedChange {
                        path: path.to_string(),
                        added: 1,
                        deleted: 0,
                    })
                    .collect(),
            })
            .collect();
        compute_coupling(&resolved, params)
    }

    fn repeat<'a>(count: usize, files: &[&'a str]) -> Vec<Vec<&'a str>> {
        vec![files.to_vec(); count]
    }

    fn synthetic_history() -> Vec<Vec<&'static str>> {
        let mut touched = repeat(8, &["a.rs", "b.rs"]);
        touched.extend(repeat(2, &["a.rs"]));
        touched.extend(repeat(1, &["b.rs"]));
        touched.extend(repeat(3, &["a.rs", "c.rs"]));
        touched.extend(repeat(6, &["x/d.rs", "y/e.rs"]));
        touched
    }

    #[test]
    fn req_09_the_synthetic_history_yields_exactly_the_expected_pairs() {
        let coupling = compute(&synthetic_history(), &CouplingParams::default());
        // a.rs tiene 8 + 2 + 3 = 13 commits; b.rs, 9; c.rs, 3.
        assert_eq!(coupling.pairs_total, 2);
        let by_degree = &coupling.pairs;
        assert_eq!(
            by_degree[0],
            CoupledPair {
                a: "x/d.rs".to_string(),
                b: "y/e.rs".to_string(),
                shared: 6,
                commits_a: 6,
                commits_b: 6,
                degree: 1.0,
                cross_directory: true,
            }
        );
        assert_eq!(
            by_degree[1],
            CoupledPair {
                a: "a.rs".to_string(),
                b: "b.rs".to_string(),
                shared: 8,
                commits_a: 13,
                commits_b: 9,
                degree: 0.727_273,
                cross_directory: false,
            }
        );
    }

    #[test]
    fn req_09_the_degree_is_shared_over_the_mean_of_the_two_commit_counts() {
        assert_eq!(coupling_degree(8, 10, 9), 8.0 / 9.5);
        assert_eq!(coupling_degree(6, 6, 6), 1.0);
        assert_eq!(coupling_degree(0, 0, 0), 0.0);
    }

    #[test]
    fn req_09_a_pair_with_fewer_than_five_shared_commits_is_not_reported() {
        let mut touched = repeat(4, &["a.rs", "b.rs"]);
        touched.extend(repeat(6, &["a.rs"]));
        touched.extend(repeat(6, &["b.rs"]));
        assert_eq!(compute(&touched, &CouplingParams::default()).pairs_total, 0);

        touched.push(vec!["a.rs", "b.rs"]);
        assert_eq!(compute(&touched, &CouplingParams::default()).pairs_total, 1);
    }

    #[test]
    fn req_09_the_minimum_degree_is_inclusive() {
        // 6 compartidos y 14 + 14 propios: 12 / 40 = 0,30.
        let mut at = repeat(6, &["a.rs", "b.rs"]);
        at.extend(repeat(14, &["a.rs"]));
        at.extend(repeat(14, &["b.rs"]));
        assert_eq!(compute(&at, &CouplingParams::default()).pairs_total, 1);

        // 5 compartidos con 15 propios cada uno: 10 / 40 = 0,25.
        let mut below = repeat(5, &["a.rs", "b.rs"]);
        below.extend(repeat(15, &["a.rs"]));
        below.extend(repeat(15, &["b.rs"]));
        assert_eq!(compute(&below, &CouplingParams::default()).pairs_total, 0);
    }

    #[test]
    fn req_09_files_that_never_change_together_are_never_paired() {
        let mut touched = repeat(10, &["a.rs"]);
        touched.extend(repeat(10, &["b.rs"]));
        assert_eq!(compute(&touched, &CouplingParams::default()).pairs_total, 0);
    }

    #[test]
    fn req_09_cross_directory_pairs_are_flagged() {
        let touched = [
            repeat(5, &["src/a.rs", "src/b.rs"]),
            repeat(5, &["src/a.rs", "tests/a.rs"]),
            repeat(5, &["top.rs", "src/z.rs"]),
        ]
        .concat();
        let coupling = compute(&touched, &CouplingParams::default());
        let flag = |a: &str, b: &str| {
            coupling
                .pairs
                .iter()
                .find(|p| p.a == a && p.b == b)
                .map(|p| p.cross_directory)
        };
        assert_eq!(flag("src/a.rs", "src/b.rs"), Some(false));
        assert_eq!(flag("src/a.rs", "tests/a.rs"), Some(true));
        assert_eq!(flag("src/z.rs", "top.rs"), Some(true));
    }

    #[test]
    fn req_09_the_pair_is_ordered_by_path_and_listed_by_degree_then_shared_then_paths() {
        let mut touched = repeat(5, &["z.rs", "a.rs"]);
        touched.extend(repeat(5, &["m.rs", "k.rs"]));
        touched.extend(repeat(6, &["p.rs", "q.rs"]));
        let coupling = compute(&touched, &CouplingParams::default());
        let order: Vec<(&str, &str)> = coupling
            .pairs
            .iter()
            .map(|p| (p.a.as_str(), p.b.as_str()))
            .collect();
        assert_eq!(
            order,
            [("p.rs", "q.rs"), ("a.rs", "z.rs"), ("k.rs", "m.rs")]
        );
    }

    #[test]
    fn req_09_the_list_is_capped_but_the_total_is_not() {
        let touched: Vec<Vec<String>> = (0..150)
            .flat_map(|pair| {
                (0..5).map(move |_| vec![format!("a{pair:03}.rs"), format!("b{pair:03}.rs")])
            })
            .collect();
        let borrowed: Vec<Vec<&str>> = touched
            .iter()
            .map(|files| files.iter().map(String::as_str).collect())
            .collect();
        let coupling = compute(&borrowed, &CouplingParams::default());
        assert_eq!(coupling.pairs_total, 150);
        assert_eq!(coupling.pairs.len(), MAX_PAIRS_LISTED);
        assert_eq!(coupling.pairs[0].a, "a000.rs");
    }

    #[test]
    fn req_09_custom_thresholds_are_honored() {
        let touched = repeat(3, &["a.rs", "b.rs"]);
        let params = CouplingParams {
            min_shared: 3,
            min_degree: 0.9,
        };
        assert_eq!(compute(&touched, &params).pairs_total, 1);
        assert_eq!(compute(&touched, &CouplingParams::default()).pairs_total, 0);
    }

    /// Referencia sin poda ni identificadores: todas las parejas de cada commit.
    fn brute_force(touched: &[Vec<&str>], params: &CouplingParams) -> Vec<(String, String, u64)> {
        let mut singles: BTreeMap<&str, u64> = BTreeMap::new();
        let mut pairs: BTreeMap<(&str, &str), u64> = BTreeMap::new();
        for files in touched {
            let mut unique: Vec<&str> = files.clone();
            unique.sort_unstable();
            unique.dedup();
            for file in &unique {
                *singles.entry(file).or_default() += 1;
            }
            for (i, a) in unique.iter().enumerate() {
                for b in &unique[i + 1..] {
                    *pairs.entry((a, b)).or_default() += 1;
                }
            }
        }
        pairs
            .into_iter()
            .filter(|((a, b), shared)| {
                *shared >= params.min_shared
                    && round6(coupling_degree(*shared, singles[a], singles[b])) >= params.min_degree
            })
            .map(|((a, b), shared)| (a.to_string(), b.to_string(), shared))
            .collect()
    }

    fn history_strategy() -> impl Strategy<Value = Vec<Vec<usize>>> {
        proptest::collection::vec(proptest::collection::vec(0usize..6, 0..5), 0..40)
    }

    proptest! {
        #[test]
        fn req_09_pruning_does_not_change_the_result_compared_with_the_exhaustive_count(
            history in history_strategy(),
            min_shared in 1u64..5,
        ) {
            let names = ["a.rs", "b.rs", "c.rs", "d/e.rs", "d/f.rs", "g.rs"];
            let touched: Vec<Vec<&str>> = history
                .iter()
                .map(|files| {
                    let mut unique: Vec<usize> = files.clone();
                    unique.sort_unstable();
                    unique.dedup();
                    unique.iter().map(|i| names[*i]).collect()
                })
                .collect();
            let params = CouplingParams { min_shared, min_degree: 0.3 };
            let mut actual: Vec<(String, String, u64)> = compute(&touched, &params)
                .pairs
                .into_iter()
                .map(|p| (p.a, p.b, p.shared))
                .collect();
            actual.sort();
            prop_assert_eq!(actual, brute_force(&touched, &params));
        }

        #[test]
        fn req_09_the_result_is_symmetric_and_independent_of_the_order_of_files_and_commits(
            history in history_strategy(),
        ) {
            let names = ["a.rs", "b.rs", "c.rs", "d/e.rs", "d/f.rs", "g.rs"];
            let touched: Vec<Vec<&str>> = history
                .iter()
                .map(|files| {
                    let mut unique: Vec<usize> = files.clone();
                    unique.sort_unstable();
                    unique.dedup();
                    unique.iter().map(|i| names[*i]).collect()
                })
                .collect();
            let params = CouplingParams { min_shared: 2, min_degree: 0.0 };
            let forward = compute(&touched, &params);
            let mut reversed: Vec<Vec<&str>> = touched.clone();
            reversed.reverse();
            for files in &mut reversed {
                files.reverse();
            }
            prop_assert_eq!(forward, compute(&reversed, &params));
        }

        #[test]
        fn req_09_the_degree_is_symmetric(shared in 0u64..100, a in 0u64..100, b in 0u64..100) {
            prop_assert_eq!(coupling_degree(shared, a, b), coupling_degree(shared, b, a));
        }
    }
}
