//! Adaptador `gix`: la misma historia que [`GitCli`](crate::GitCli) leída con la
//! biblioteca `gix`, sin lanzar ningún programa.
//!
//! Cumple el contrato del puerto (ver `debtscope_core::history`). Los recuentos de
//! líneas salen de comparar los blobs con el algoritmo de Myers, como `git`.

use std::path::{Path, PathBuf};

use debtscope_core::{Author, Commit, FileChange, HistoryError, HistoryQuery, HistorySource};
use gix::bstr::ByteSlice;
use gix::diff::blob::{Algorithm, Diff, InternedInput, sources::byte_lines};
use gix::object::tree::EntryMode;
use gix::object::tree::diff::ChangeDetached;

/// Bytes iniciales que se examinan para decidir si un archivo es binario (igual que `git`).
const BINARY_SNIFF_BYTES: usize = 8000;

/// Adaptador que obtiene la historia con la biblioteca `gix`.
#[derive(Debug, Clone)]
pub struct Gix {
    root: PathBuf,
}

impl Gix {
    /// Adaptador para la carpeta `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

/// Un lado de un cambio: el modo y el id del objeto.
type Side = Option<(EntryMode, gix::ObjectId)>;

/// Cambio de un archivo antes de contar sus líneas.
struct Pending {
    path: String,
    previous_path: Option<String>,
    before: Side,
    after: Side,
}

fn unusable(error: impl std::fmt::Display) -> HistoryError {
    HistoryError::Unusable(crate::one_line(&error.to_string()))
}

fn discover_error(error: impl std::fmt::Display) -> HistoryError {
    let message = error.to_string();
    if message
        .to_lowercase()
        .contains("could not find a git repository")
    {
        HistoryError::NotARepository
    } else {
        unusable(message)
    }
}

impl HistorySource for Gix {
    fn commits(&self, query: &HistoryQuery) -> Result<Vec<Commit>, HistoryError> {
        // Sin configuración global, de sistema ni del entorno: solo la del repositorio.
        let repo = gix::discover_opts(
            &self.root,
            gix::discover::upwards::Options::default(),
            gix::open::Options::isolated(),
        )
        .map_err(discover_error)?;

        let prefix = prefix_of(&repo, &self.root)?;
        let head = repo.head().map_err(unusable)?;
        if head.is_unborn() {
            return Err(HistoryError::NoCommits);
        }
        let head_id = repo.head_id().map_err(unusable)?;

        // En un clon superficial (`--depth`), los commits del borde conservan el id de
        // sus padres, que no están en el repositorio: `git` los trata como raíces.
        let shallow = repo.shallow_commits().map_err(unusable)?;
        let is_boundary = |id: &gix::ObjectId| {
            shallow
                .as_ref()
                .is_some_and(|boundary| boundary.iter().any(|known| known == id))
        };

        let mailmap = repo.open_mailmap();
        let sorting = gix::revision::walk::Sorting::ByCommitTime(
            gix::traverse::commit::simple::CommitTimeOrder::NewestFirst,
        );
        let walk = repo
            .rev_walk([head_id.detach()])
            .sorting(sorting)
            .all()
            .map_err(unusable)?;

        let mut commits = Vec::new();
        for info in walk {
            if commits.len() >= query.max_commits {
                break;
            }
            let info = info.map_err(unusable)?;
            let commit = info.object().map_err(unusable)?;
            let parents: Vec<_> = if is_boundary(&commit.id) {
                Vec::new()
            } else {
                commit.parent_ids().collect()
            };
            if parents.len() > 1 {
                continue;
            }
            let time = commit
                .committer()
                .map_err(unusable)?
                .time()
                .map_err(unusable)?
                .seconds;
            if query.since.is_some_and(|since| time < since)
                || query.until.is_some_and(|until| time > until)
            {
                continue;
            }

            let pending = changes_of(&repo, &commit, parents.first().copied(), &prefix)?;
            if pending.is_empty() {
                continue;
            }
            let files_changed = pending.len();
            let changes = if files_changed > query.max_files_per_commit {
                Vec::new()
            } else {
                pending
                    .into_iter()
                    .map(|change| count_lines(&repo, change))
                    .collect::<Result<Vec<_>, _>>()?
            };

            let author = mailmap.resolve(commit.author().map_err(unusable)?);
            commits.push(Commit {
                id: commit.id.to_string(),
                time,
                author: Author {
                    name: author.name.to_str_lossy().into_owned(),
                    email: author.email.to_str_lossy().into_owned(),
                },
                files_changed,
                changes,
            });
        }
        if commits.is_empty() {
            return Err(HistoryError::NoCommits);
        }
        Ok(commits)
    }
}

/// Carpeta analizada relativa a la raíz del árbol de trabajo, con `/` final
/// (o vacía si es la raíz).
fn prefix_of(repo: &gix::Repository, root: &Path) -> Result<String, HistoryError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| HistoryError::Unusable("bare repository".to_string()))?
        .canonicalize()
        .map_err(unusable)?;
    let root = root.canonicalize().map_err(unusable)?;
    let relative = root
        .strip_prefix(&workdir)
        .map_err(|_| HistoryError::Unusable("folder outside the work tree".to_string()))?;
    let relative = relative.to_string_lossy().replace('\\', "/");
    Ok(if relative.is_empty() {
        String::new()
    } else {
        format!("{relative}/")
    })
}

/// Cambios de archivos del commit frente a su primer padre (o frente al árbol
/// vacío si no tiene), con detección de renombrados al 50 %, como `git log -M`.
fn changes_of(
    repo: &gix::Repository,
    commit: &gix::Commit<'_>,
    parent: Option<gix::Id<'_>>,
    prefix: &str,
) -> Result<Vec<Pending>, HistoryError> {
    let tree = commit.tree().map_err(unusable)?;
    let parent_tree = match parent {
        Some(id) => Some(
            repo.find_commit(id.detach())
                .map_err(unusable)?
                .tree()
                .map_err(unusable)?,
        ),
        None => None,
    };
    let rewrites = gix::diff::Rewrites {
        copies: None,
        percentage: Some(0.5),
        limit: 1000,
        track_empty: true,
    };
    let changes = repo
        .diff_tree_to_tree(
            parent_tree.as_ref(),
            Some(&tree),
            gix::diff::Options::default().with_rewrites(Some(rewrites)),
        )
        .map_err(unusable)?;

    let mut pending = Vec::new();
    for change in changes {
        let (location, source, before, after) = match change {
            ChangeDetached::Addition {
                location,
                entry_mode,
                id,
                ..
            } if is_file_like(entry_mode) => (location, None, None, Some((entry_mode, id))),
            ChangeDetached::Deletion {
                location,
                entry_mode,
                id,
                ..
            } if is_file_like(entry_mode) => (location, None, Some((entry_mode, id)), None),
            ChangeDetached::Modification {
                location,
                previous_entry_mode,
                entry_mode,
                previous_id,
                id,
                ..
            } if is_file_like(entry_mode) => (
                location,
                None,
                Some((previous_entry_mode, previous_id)),
                Some((entry_mode, id)),
            ),
            ChangeDetached::Rewrite {
                source_location,
                location,
                source_entry_mode,
                entry_mode,
                source_id,
                id,
                ..
            } if is_file_like(entry_mode) => (
                location,
                Some(source_location),
                Some((source_entry_mode, source_id)),
                Some((entry_mode, id)),
            ),
            _ => continue,
        };
        let path = location.to_str_lossy().into_owned();
        let Some(relative) = path.strip_prefix(prefix) else {
            continue;
        };
        let previous_path = source
            .map(|source| source.to_str_lossy().into_owned())
            .and_then(|source| source.strip_prefix(prefix).map(String::from));
        pending.push(Pending {
            path: relative.to_string(),
            previous_path,
            before,
            after,
        });
    }
    Ok(pending)
}

/// Archivos, enlaces simbólicos y submódulos cuentan como archivos; las carpetas no.
fn is_file_like(mode: EntryMode) -> bool {
    mode.is_blob() || mode.is_link() || mode.is_commit()
}

fn count_lines(repo: &gix::Repository, change: Pending) -> Result<FileChange, HistoryError> {
    let (before, after) = (content(repo, change.before)?, content(repo, change.after)?);
    let (added, deleted) = if is_binary(&before) || is_binary(&after) {
        (0, 0)
    } else {
        let input = InternedInput::new(byte_lines(&before), byte_lines(&after));
        let diff = Diff::compute(Algorithm::Myers, &input);
        (
            u64::from(diff.count_additions()),
            u64::from(diff.count_removals()),
        )
    };
    Ok(FileChange {
        path: change.path,
        previous_path: change.previous_path,
        added,
        deleted,
    })
}

fn content(repo: &gix::Repository, side: Side) -> Result<Vec<u8>, HistoryError> {
    Ok(match side {
        // Git muestra un submódulo como la línea `Subproject commit <id>`.
        Some((mode, id)) if mode.is_commit() => format!("Subproject commit {id}\n").into_bytes(),
        Some((_, id)) => repo.find_object(id).map_err(unusable)?.data.clone(),
        None => Vec::new(),
    })
}

fn is_binary(data: &[u8]) -> bool {
    data.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_06_only_a_missing_repository_is_reported_as_not_a_repository() {
        assert_eq!(
            discover_error("Could not find a git repository in \"/x\" or in any of its parents"),
            HistoryError::NotARepository
        );
        for other in [
            "The git repository at \"/x\" is owned by someone else",
            "Failed to access a directory, or path is not a directory: \"/x\"",
            "not a git repository, but with a parent",
        ] {
            assert_eq!(
                discover_error(other),
                HistoryError::Unusable(other.to_string()),
                "{other}"
            );
        }
    }

    #[test]
    fn req_06_a_submodule_entry_reads_as_the_line_git_shows_for_it() {
        let repo = crate::testing::TestRepo::init();
        let opened = gix::open(repo.path()).unwrap();
        let id = gix::ObjectId::from_hex(b"1234567890123456789012345678901234567890").unwrap();
        let submodule = EntryMode::from(gix::object::tree::EntryKind::Commit);
        assert_eq!(
            content(&opened, Some((submodule, id))).unwrap(),
            b"Subproject commit 1234567890123456789012345678901234567890\n"
        );
        assert_eq!(content(&opened, None).unwrap(), b"");
        let blob = EntryMode::from(gix::object::tree::EntryKind::Blob);
        assert!(content(&opened, Some((blob, id))).is_err());
    }

    #[test]
    fn req_06_a_message_from_gix_is_cut_to_one_short_line() {
        match unusable(format!("first line\n{}", "x".repeat(400))) {
            HistoryError::Unusable(message) => assert_eq!(message, "first line"),
            other => panic!("{other:?}"),
        }
    }
}
