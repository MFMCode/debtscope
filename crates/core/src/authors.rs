//! Autores y propiedad del código: número de autores, proporción del principal
//! y bus factor por archivo.
//!
//! Las personas se identifican por su email en minúsculas, pero el resultado
//! **solo contiene nombres**: ningún tipo de este módulo guarda un email.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::churn::{ResolvedCommit, round6};

/// Nombres (en minúsculas) de cuentas automáticas sin `[bot]` en el nombre.
const BOT_NAMES: &[&str] = &["dependabot", "renovate", "github-actions"];

/// Si el autor es una cuenta automática.
pub fn is_bot(name: &str, email: &str) -> bool {
    let name = name.to_lowercase();
    name.contains("[bot]")
        || email.to_lowercase().contains("[bot]")
        || BOT_NAMES.contains(&name.as_str())
}

/// Propiedad de un archivo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FileAuthors {
    pub count: usize,
    /// Nombre del autor con más commits en el archivo.
    pub top: String,
    /// Commits del principal entre los commits del archivo, a 6 decimales.
    pub top_share: f64,
    /// Menor número de autores que cubre al menos el 80 % de los commits.
    pub bus_factor: usize,
}

/// Totales de un autor en la ventana.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuthorTotals {
    pub name: String,
    pub commits: u64,
    /// Archivos distintos que ha tocado.
    pub files: u64,
}

/// Propiedad de todo el repositorio.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ownership {
    /// Por ruta; solo archivos con al menos un commit de una persona.
    pub files: BTreeMap<String, FileAuthors>,
    /// Por commits descendentes y, a igualdad, por identidad.
    pub authors: Vec<AuthorTotals>,
}

#[derive(Default)]
struct IdentityStats {
    names: BTreeMap<String, u64>,
    commits: u64,
    files: BTreeSet<String>,
}

impl IdentityStats {
    /// Nombre más frecuente; a igualdad, el primero por orden alfabético.
    fn display_name(&self) -> String {
        let mut best: Option<(&String, u64)> = None;
        for (name, count) in &self.names {
            if best.is_none_or(|(_, top)| *count > top) {
                best = Some((name, *count));
            }
        }
        best.map(|(name, _)| name.clone()).unwrap_or_default()
    }
}

/// Calcula la propiedad a partir de los commits usados. Los bots no cuentan como
/// autores. Con `anonymize`, los nombres pasan a `author-N`, numerados por el
/// orden de `authors`.
pub fn compute_ownership(commits: &[ResolvedCommit<'_>], anonymize: bool) -> Ownership {
    let mut identities: BTreeMap<String, IdentityStats> = BTreeMap::new();
    let mut per_file: BTreeMap<&str, BTreeMap<String, u64>> = BTreeMap::new();

    for resolved in commits {
        let author = &resolved.commit.author;
        if is_bot(&author.name, &author.email) {
            continue;
        }
        let identity = author.email.to_lowercase();
        let stats = identities.entry(identity.clone()).or_default();
        stats.commits += 1;
        *stats.names.entry(author.name.clone()).or_default() += 1;
        for change in &resolved.changes {
            stats.files.insert(change.path.clone());
            *per_file
                .entry(change.path.as_str())
                .or_default()
                .entry(identity.clone())
                .or_default() += 1;
        }
    }

    let mut ranking: Vec<&String> = identities.keys().collect();
    ranking.sort_by(|a, b| {
        identities[*b]
            .commits
            .cmp(&identities[*a].commits)
            .then_with(|| a.cmp(b))
    });
    let names: BTreeMap<&String, String> = ranking
        .iter()
        .enumerate()
        .map(|(position, identity)| {
            let name = if anonymize {
                format!("author-{}", position + 1)
            } else {
                identities[*identity].display_name()
            };
            (*identity, name)
        })
        .collect();

    let authors = ranking
        .iter()
        .map(|identity| AuthorTotals {
            name: names[*identity].clone(),
            commits: identities[*identity].commits,
            files: identities[*identity].files.len() as u64,
        })
        .collect();

    let files = per_file
        .into_iter()
        .map(|(path, counts)| (path.to_string(), file_authors(&counts, &names)))
        .collect();

    Ownership { files, authors }
}

fn file_authors(counts: &BTreeMap<String, u64>, names: &BTreeMap<&String, String>) -> FileAuthors {
    let mut ordered: Vec<(&String, u64)> = counts.iter().map(|(who, n)| (who, *n)).collect();
    ordered.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let total: u64 = ordered.iter().map(|(_, n)| n).sum();

    let mut covered = 0;
    let mut bus_factor = 0;
    for (_, commits) in &ordered {
        covered += commits;
        bus_factor += 1;
        if covered * 10 >= total * 8 {
            break;
        }
    }

    let (top_identity, top_commits) = ordered[0];
    FileAuthors {
        count: ordered.len(),
        top: names[top_identity].clone(),
        top_share: round6(top_commits as f64 / total as f64),
        bus_factor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::churn::{ResolvedChange, ResolvedCommit};
    use crate::history::{Author, Commit};
    use proptest::prelude::*;

    fn commit(id: usize, name: &str, email: &str) -> Commit {
        Commit {
            id: format!("{id:04}"),
            time: 1_800_000_000 - id as i64,
            author: Author {
                name: name.to_string(),
                email: email.to_string(),
            },
            files_changed: 1,
            changes: Vec::new(),
        }
    }

    fn resolved<'a>(commit: &'a Commit, paths: &[&str]) -> ResolvedCommit<'a> {
        ResolvedCommit {
            commit,
            changes: paths
                .iter()
                .map(|path| ResolvedChange {
                    path: path.to_string(),
                    added: 1,
                    deleted: 0,
                })
                .collect(),
        }
    }

    /// Commits de `who` sobre `a.rs`: `(nombre, email, cantidad)`.
    fn on_a_rs(who: &[(&str, &str, usize)]) -> Vec<Commit> {
        let mut commits = Vec::new();
        for (name, email, count) in who {
            for _ in 0..*count {
                commits.push(commit(commits.len(), name, email));
            }
        }
        commits
    }

    fn ownership(commits: &[Commit], anonymize: bool) -> Ownership {
        let resolved: Vec<ResolvedCommit<'_>> =
            commits.iter().map(|c| resolved(c, &["a.rs"])).collect();
        compute_ownership(&resolved, anonymize)
    }

    #[test]
    fn req_08_a_file_reports_authors_top_share_and_bus_factor_ignoring_bots() {
        let commits = on_a_rs(&[
            ("Ana", "ana@example.com", 4),
            ("Ana G.", "Ana@Example.com", 2),
            ("Luis", "luis@example.com", 3),
            ("dependabot[bot]", "bot@users.noreply.github.com", 1),
        ]);
        let result = ownership(&commits, false);
        let file = &result.files["a.rs"];
        assert_eq!(file.count, 2);
        assert_eq!(file.top, "Ana");
        assert_eq!(file.top_share, 0.666_667);
        assert_eq!(file.bus_factor, 2);
        let names: Vec<&str> = result.authors.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Ana", "Luis"]);
        assert_eq!(result.authors[0].commits, 6);
    }

    #[test]
    fn req_08_the_bus_factor_needs_at_least_eighty_percent_of_the_commits() {
        let eight = on_a_rs(&[("A", "a@x", 8), ("B", "b@x", 1), ("C", "c@x", 1)]);
        assert_eq!(ownership(&eight, false).files["a.rs"].bus_factor, 1);
        let seven = on_a_rs(&[("A", "a@x", 7), ("B", "b@x", 2), ("C", "c@x", 1)]);
        assert_eq!(ownership(&seven, false).files["a.rs"].bus_factor, 2);
        let even = on_a_rs(&[("A", "a@x", 1), ("B", "b@x", 1), ("C", "c@x", 1)]);
        assert_eq!(ownership(&even, false).files["a.rs"].bus_factor, 3);
    }

    #[test]
    fn req_08_a_single_author_has_bus_factor_one_and_full_share() {
        let result = ownership(&on_a_rs(&[("Ana", "ana@x", 3)]), false);
        let file = &result.files["a.rs"];
        assert_eq!((file.count, file.bus_factor, file.top_share), (1, 1, 1.0));
    }

    #[test]
    fn req_08_emails_that_differ_only_in_case_are_the_same_person() {
        let commits = on_a_rs(&[("Ana", "ANA@x", 1), ("Ana", "ana@x", 1)]);
        let result = ownership(&commits, false);
        assert_eq!(result.files["a.rs"].count, 1);
        assert_eq!(result.authors.len(), 1);
    }

    #[test]
    fn req_08_the_display_name_is_the_most_frequent_and_ties_go_alphabetically() {
        let commits = on_a_rs(&[("Zoe", "z@x", 2), ("Ana", "z@x", 2), ("Bea", "z@x", 1)]);
        assert_eq!(ownership(&commits, false).authors[0].name, "Ana");
        let commits = on_a_rs(&[("Ana", "z@x", 1), ("Zoe", "z@x", 3)]);
        assert_eq!(ownership(&commits, false).authors[0].name, "Zoe");
    }

    #[test]
    fn req_08_bots_are_recognized_by_name_or_email() {
        for (name, email) in [
            (
                "dependabot[bot]",
                "49699333+dependabot[bot]@users.noreply.github.com",
            ),
            ("Renovate", "x@y"),
            ("github-actions", "a@b"),
            (
                "GitHub Actions",
                "41898282+github-actions[bot]@users.noreply.github.com",
            ),
            ("Someone", "bot[bot]@x"),
        ] {
            assert!(is_bot(name, email), "{name}");
        }
        for (name, email) in [
            ("Roberto", "robot@x"),
            ("Abbott", "abbott@x"),
            ("Ana", "ana@x"),
        ] {
            assert!(!is_bot(name, email), "{name}");
        }
    }

    #[test]
    fn req_08_a_file_with_only_bot_commits_has_no_ownership_entry() {
        let commits = on_a_rs(&[("dependabot[bot]", "d@x", 2)]);
        let result = ownership(&commits, false);
        assert!(result.files.is_empty() && result.authors.is_empty());
    }

    #[test]
    fn req_08_author_totals_count_commits_and_distinct_files() {
        let commits = [
            commit(0, "Ana", "ana@x"),
            commit(1, "Ana", "ana@x"),
            commit(2, "Luis", "luis@x"),
        ];
        let resolved = [
            resolved(&commits[0], &["a.rs", "b.rs"]),
            resolved(&commits[1], &["a.rs"]),
            resolved(&commits[2], &[]),
        ];
        let result = compute_ownership(&resolved, false);
        assert_eq!(
            result.authors,
            [
                AuthorTotals {
                    name: "Ana".into(),
                    commits: 2,
                    files: 2
                },
                AuthorTotals {
                    name: "Luis".into(),
                    commits: 1,
                    files: 0
                },
            ]
        );
        assert_eq!(result.files["a.rs"].count, 1);
    }

    #[test]
    fn req_08_anonymization_numbers_authors_by_commits_then_identity() {
        let commits = on_a_rs(&[
            ("Zed", "zed@x", 1),
            ("Ana", "ana@x", 3),
            ("Bob", "bob@x", 1),
        ]);
        let result = ownership(&commits, true);
        let names: Vec<&str> = result.authors.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["author-1", "author-2", "author-3"]);
        assert_eq!(result.authors[0].commits, 3);
        assert_eq!(result.files["a.rs"].top, "author-1");
        let text = format!("{result:?}");
        assert!(!text.contains("Ana") && !text.contains("Bob") && !text.contains("Zed"));
    }

    #[test]
    fn req_08_no_output_contains_an_email() {
        let commits = on_a_rs(&[
            ("Ana", "ana@example.com", 2),
            ("Luis", "luis@example.com", 1),
        ]);
        for anonymize in [false, true] {
            let text = format!("{:?}", ownership(&commits, anonymize));
            assert!(
                !text.contains('@') && !text.contains("example.com"),
                "{text}"
            );
        }
    }

    proptest! {
        #[test]
        fn req_08_the_result_does_not_depend_on_the_order_of_the_commits(
            picks in proptest::collection::vec((0usize..4, 0usize..3), 1..30),
            anonymize in any::<bool>(),
        ) {
            let people = [("Ana", "ana@x"), ("Luis", "luis@x"), ("Ana B", "ana@x"), ("Zoe", "zoe@x")];
            let commits: Vec<Commit> = picks
                .iter()
                .enumerate()
                .map(|(i, (who, _))| commit(i, people[*who].0, people[*who].1))
                .collect();
            let files = ["a.rs", "b.rs", "c.rs"];
            let forward: Vec<ResolvedCommit<'_>> = commits
                .iter()
                .zip(&picks)
                .map(|(c, (_, file))| resolved(c, &[files[*file]]))
                .collect();
            let mut backward = forward.clone();
            backward.reverse();
            prop_assert_eq!(compute_ownership(&forward, anonymize), compute_ownership(&backward, anonymize));
        }
    }
}
