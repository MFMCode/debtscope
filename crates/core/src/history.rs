//! Tipos de historia y el puerto `HistorySource`.
//!
//! El núcleo define el puerto; los adaptadores (`git` CLI, `gix`) viven fuera.
//!
//! # Contrato del puerto
//!
//! 1. Devuelve solo commits **sin merges**, con el tiempo del `committer`, como
//!    máximo `max_commits` (los más recientes) y dentro de `[since, until]` si
//!    se indican. No garantiza orden: `core` ordena.
//! 2. `files_changed` es el número real de archivos del commit. `changes` solo
//!    se rellena si `files_changed <= max_files_per_commit`; si no, va vacía.
//!    Así la memoria no depende de los commits masivos.
//! 3. Las rutas son relativas a la carpeta analizada y usan `/`. Un renombrado
//!    lleva `previous_path`.
//! 4. Un archivo binario cuenta como cambio con `added = deleted = 0`.
//! 5. Nombre y email del autor ya pasan por `.mailmap`. El mensaje del commit
//!    nunca se lee.
//! 6. Si no hay historia utilizable, devuelve un [`HistoryError`]. Si la lectura supera
//!    el plazo del adaptador, devuelve `TimedOut` sin ningún commit.

use std::time::Duration;

use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

/// Autor de un commit, tras aplicar `.mailmap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Author {
    pub name: String,
    pub email: String,
}

/// Cambio de un archivo en un commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    /// Ruta anterior si el archivo se renombró en este commit.
    pub previous_path: Option<String>,
    pub added: u64,
    pub deleted: u64,
}

/// Commit sin merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    /// Segundos Unix UTC del `committer`.
    pub time: i64,
    pub author: Author,
    /// Archivos que toca el commit, estén o no en `changes`.
    pub files_changed: usize,
    pub changes: Vec<FileChange>,
}

/// Clave con la que se comparan las rutas del recorrido y las de la historia.
///
/// Git guarda los nombres con la normalización Unicode NFC (en macOS, con
/// `core.precomposeunicode`), pero el sistema de archivos puede devolverlos
/// descompuestos (NFD): sin normalizar, la historia de `ü.rs` no encontraría el
/// archivo `ü.rs` del recorrido.
pub fn path_key(path: &str) -> String {
    if path.is_ascii() {
        path.to_string()
    } else {
        path.nfc().collect()
    }
}

/// Qué historia se pide a un adaptador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryQuery {
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub max_commits: usize,
    pub max_files_per_commit: usize,
}

/// Motivo por el que no hay historia utilizable.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HistoryError {
    #[error("not a git repository")]
    NotARepository,
    #[error("git executable not found")]
    GitNotFound,
    #[error("the repository has no commits")]
    NoCommits,
    #[error("the repository cannot be read: {0}")]
    Unusable(String),
    /// La lectura superó el plazo. Lo leído hasta entonces se descarta: depende de la
    /// velocidad de la máquina y daría informes distintos para el mismo repositorio.
    #[error("reading the history took longer than {} s", .0.as_secs())]
    TimedOut(Duration),
}

/// Puerto de acceso a la historia.
pub trait HistorySource {
    fn commits(&self, query: &HistoryQuery) -> Result<Vec<Commit>, HistoryError>;
}

/// Puerto de los archivos que Git versiona (para la higiene: nada versionado que no deba).
pub trait TrackedFiles {
    /// Rutas relativas a la raíz analizada, con `/`, de los archivos que el índice de Git
    /// versiona. Falla si no es un repositorio o falta `git`.
    fn tracked_files(&self) -> Result<Vec<String>, HistoryError>;
}

/// Implementación en memoria que cumple el contrato: sirve de doble de pruebas y
/// de referencia para comprobar los adaptadores reales.
#[derive(Debug, Clone, Default)]
pub struct InMemoryHistory {
    commits: Vec<Commit>,
    tracked: Option<Vec<String>>,
}

impl InMemoryHistory {
    /// Commits sin merges, con todos sus cambios.
    pub fn new(commits: Vec<Commit>) -> Self {
        Self {
            commits,
            tracked: None,
        }
    }

    /// Los archivos versionados que devolverá [`TrackedFiles`]; sin ellos, `NotARepository`.
    #[must_use]
    pub fn with_tracked_files(mut self, files: Vec<String>) -> Self {
        self.tracked = Some(files);
        self
    }
}

impl TrackedFiles for InMemoryHistory {
    fn tracked_files(&self) -> Result<Vec<String>, HistoryError> {
        self.tracked.clone().ok_or(HistoryError::NotARepository)
    }
}

impl HistorySource for InMemoryHistory {
    fn commits(&self, query: &HistoryQuery) -> Result<Vec<Commit>, HistoryError> {
        let mut selected: Vec<Commit> = self
            .commits
            .iter()
            .filter(|commit| query.since.is_none_or(|since| commit.time >= since))
            .filter(|commit| query.until.is_none_or(|until| commit.time <= until))
            .cloned()
            .collect();
        selected.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| a.id.cmp(&b.id)));
        selected.truncate(query.max_commits);
        for commit in &mut selected {
            if commit.files_changed > query.max_files_per_commit {
                commit.changes.clear();
            }
        }
        if selected.is_empty() {
            return Err(HistoryError::NoCommits);
        }
        Ok(selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_06_paths_that_differ_only_in_unicode_normalization_share_a_key() {
        let composed = "\u{fc}ber/\u{e9}.rs";
        let decomposed = "u\u{308}ber/e\u{301}.rs";
        assert_ne!(composed, decomposed);
        assert_eq!(path_key(composed), path_key(decomposed));
        assert_eq!(path_key(decomposed), composed);
        assert_eq!(path_key("plain/ascii.rs"), "plain/ascii.rs");
        assert_ne!(path_key("a.rs"), path_key("b.rs"));
    }

    fn commit(id: &str, time: i64, files: usize) -> Commit {
        Commit {
            id: id.to_string(),
            time,
            author: Author {
                name: "Ana".to_string(),
                email: "ana@example.com".to_string(),
            },
            files_changed: files,
            changes: (0..files)
                .map(|index| FileChange {
                    path: format!("f{index}.rs"),
                    previous_path: None,
                    added: 1,
                    deleted: 0,
                })
                .collect(),
        }
    }

    fn query() -> HistoryQuery {
        HistoryQuery {
            since: None,
            until: None,
            max_commits: 5000,
            max_files_per_commit: 50,
        }
    }

    fn ids(commits: &[Commit]) -> Vec<&str> {
        commits.iter().map(|c| c.id.as_str()).collect()
    }

    fn source() -> InMemoryHistory {
        InMemoryHistory::new(vec![
            commit("b", 200, 1),
            commit("a", 100, 1),
            commit("c", 300, 1),
            commit("d", 300, 1),
        ])
    }

    #[test]
    fn req_06_the_reference_source_returns_newest_first_with_id_as_tie_break() {
        let commits = source().commits(&query()).unwrap();
        assert_eq!(ids(&commits), ["c", "d", "b", "a"]);
    }

    #[test]
    fn req_06_the_reference_source_applies_inclusive_bounds() {
        let commits = source()
            .commits(&HistoryQuery {
                since: Some(200),
                until: Some(300),
                ..query()
            })
            .unwrap();
        assert_eq!(ids(&commits), ["c", "d", "b"]);
        let commits = source().commits(&HistoryQuery {
            since: Some(201),
            until: Some(299),
            ..query()
        });
        assert_eq!(commits, Err(HistoryError::NoCommits));
    }

    #[test]
    fn req_06_the_reference_source_keeps_the_newest_commits_when_capped() {
        let commits = source()
            .commits(&HistoryQuery {
                max_commits: 3,
                ..query()
            })
            .unwrap();
        assert_eq!(ids(&commits), ["c", "d", "b"]);
    }

    #[test]
    fn req_07_large_commits_keep_their_count_but_not_their_changes() {
        let source = InMemoryHistory::new(vec![commit("big", 2, 51), commit("limit", 1, 50)]);
        let commits = source.commits(&query()).unwrap();
        assert_eq!(
            (commits[0].files_changed, commits[0].changes.len()),
            (51, 0)
        );
        assert_eq!(
            (commits[1].files_changed, commits[1].changes.len()),
            (50, 50)
        );
    }

    #[test]
    fn req_06_a_source_without_commits_reports_no_commits() {
        assert_eq!(
            InMemoryHistory::default().commits(&query()),
            Err(HistoryError::NoCommits)
        );
    }

    #[test]
    fn req_16_the_in_memory_double_returns_its_tracked_files_or_says_it_is_not_a_repository() {
        let with = InMemoryHistory::new(Vec::new())
            .with_tracked_files(vec!["a.rs".to_string(), "b/c.rs".to_string()]);
        assert_eq!(with.tracked_files().unwrap(), ["a.rs", "b/c.rs"]);
        let without = InMemoryHistory::new(Vec::new());
        assert!(matches!(
            without.tracked_files(),
            Err(HistoryError::NotARepository)
        ));
    }
}
