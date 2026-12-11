//! Recorrido del repositorio.
//!
//! Respeta `.gitignore`, `.ignore` y los ignores globales de Git (también fuera
//! de un repositorio), no sigue enlaces simbólicos y nunca entra en `.git`. Los archivos
//! ocultos se recorren siempre, pero sin `--hidden` van aparte (`FileList::extra`) y solo
//! se leen para los secretos.

use std::io::ErrorKind;
use std::path::Path;

use debtscope_core::{SkipReason, SkippedFile};
use ignore::WalkBuilder;

use crate::ScanError;

/// Archivos encontrados, con rutas relativas a la raíz y separador `/`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileList {
    /// Rutas de archivos, ordenadas: los que no están ocultos o, con `--hidden`, todos.
    pub files: Vec<String>,
    /// Los archivos ocultos que no están en `files` (sin `--hidden`), ordenados. Solo se
    /// leerán para los secretos: no entran en los totales ni en las dependencias.
    pub extra: Vec<String>,
    /// Entradas que no se pudieron leer durante el recorrido, ordenadas por ruta.
    pub unreadable: Vec<SkippedFile>,
}

/// Lista los archivos de `root`. Falla si `root` no es un directorio legible.
pub fn list_files(root: &Path, include_hidden: bool) -> Result<FileList, ScanError> {
    check_root(root)?;

    // Se recorre siempre con los ocultos: sin `--hidden` los de `extra` se leen para los
    // secretos (`.env`, `.npmrc`...). Las carpetas de caché de herramientas, que pueden tener
    // miles de archivos que no son del proyecto, solo se recorren si se pide `--hidden`.
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .follow_links(false)
        .filter_entry(move |entry| {
            let name = entry.file_name();
            name != ".git" && (include_hidden || !TOOL_CACHE_DIRECTORIES.iter().any(|d| name == *d))
        })
        .build();

    let mut list = FileList::default();
    for result in walker {
        match result {
            Ok(entry) => {
                if entry.file_type().is_some_and(|kind| kind.is_file()) {
                    let relative = relative_path(root, entry.path());
                    // Un nombre que no es UTF-8 no se puede abrir desde su ruta mostrada: se
                    // informa como ilegible en vez de pasar sin dejar rastro (y sin mirar sus
                    // secretos).
                    if entry
                        .path()
                        .strip_prefix(root)
                        .ok()
                        .is_some_and(|path| path.to_str().is_none())
                    {
                        list.unreadable.push(SkippedFile {
                            path: relative,
                            reason: SkipReason::Unreadable,
                        });
                        continue;
                    }
                    if include_hidden || !is_hidden(&relative) {
                        list.files.push(relative);
                    } else {
                        list.extra.push(relative);
                    }
                }
            }
            Err(error) => {
                if let Some(path) = io_error_path(&error) {
                    list.unreadable.push(SkippedFile {
                        path: relative_path(root, path),
                        reason: SkipReason::Unreadable,
                    });
                }
            }
        }
    }
    list.files.sort();
    list.extra.sort();
    list.unreadable.sort_by(|a, b| a.path.cmp(&b.path));
    list.unreadable.dedup();
    Ok(list)
}

/// Carpetas ocultas de herramientas (entornos virtuales, cachés, editores) que no se
/// recorren sin `--hidden`.
const TOOL_CACHE_DIRECTORIES: &[&str] = &[
    ".venv",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    ".gradle",
    ".cache",
    ".next",
    ".nuxt",
    ".idea",
    ".terraform",
];

/// Si algún componente de la ruta empieza por `.`.
fn is_hidden(relative: &str) -> bool {
    relative.split('/').any(|part| part.starts_with('.'))
}

fn check_root(root: &Path) -> Result<(), ScanError> {
    match std::fs::metadata(root) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(ScanError::NotADirectory(root.to_path_buf())),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            Err(ScanError::RootNotFound(root.to_path_buf()))
        }
        Err(error) => Err(ScanError::RootUnreadable(
            root.to_path_buf(),
            error.to_string(),
        )),
    }
}

/// Ruta relativa a `root`, con `/` como separador en todos los sistemas.
fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Ruta de un error de lectura. Los errores de sintaxis de un `.gitignore` no
/// son errores de lectura de datos y se ignoran.
fn io_error_path(error: &ignore::Error) -> Option<&Path> {
    match error {
        ignore::Error::WithPath { path, err } => err.io_error().map(|_| path.as_path()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn write(root: &Path, relative: &str, content: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn listed(dir: &TempDir, include_hidden: bool) -> Vec<String> {
        list_files(dir.path(), include_hidden).unwrap().files
    }

    #[test]
    fn req_01_lists_files_sorted_and_relative_with_forward_slashes() {
        let dir = TempDir::new().unwrap();
        for file in ["b.rs", "src/util/io.rs", "src/main.rs", "README.md"] {
            write(dir.path(), file, "x");
        }
        assert_eq!(
            listed(&dir, false),
            ["README.md", "b.rs", "src/main.rs", "src/util/io.rs"]
        );
    }

    #[test]
    fn req_01_respects_gitignore_and_ignore_files_even_outside_a_git_repository() {
        let dir = TempDir::new().unwrap();
        write(dir.path(), ".gitignore", "ignorado.rs\ntarget/\n");
        write(dir.path(), ".ignore", "otro.rs\n");
        for file in ["visible.rs", "ignorado.rs", "otro.rs", "target/x.rs"] {
            write(dir.path(), file, "x");
        }
        assert_eq!(listed(&dir, false), ["visible.rs"]);
        assert_eq!(
            listed(&dir, true),
            [".gitignore", ".ignore", "visible.rs"],
            "los ignores se aplican también con --hidden"
        );
    }

    #[test]
    fn req_01_skips_hidden_files_unless_requested_and_never_enters_git() {
        let dir = TempDir::new().unwrap();
        for file in [
            "visible.rs",
            ".oculto.rs",
            ".carpeta/x.rs",
            ".git/dentro.rs",
            ".git/hooks/pre-commit.sh",
        ] {
            write(dir.path(), file, "x");
        }
        assert_eq!(listed(&dir, false), ["visible.rs"]);
        assert_eq!(
            listed(&dir, true),
            [".carpeta/x.rs", ".oculto.rs", "visible.rs"]
        );
    }

    #[test]
    fn req_01_the_root_must_be_an_existing_directory() {
        let dir = TempDir::new().unwrap();
        let missing = dir.path().join("no-existe");
        assert!(matches!(
            list_files(&missing, false),
            Err(ScanError::RootNotFound(path)) if path == missing
        ));

        write(dir.path(), "archivo.rs", "x");
        let file = dir.path().join("archivo.rs");
        assert!(matches!(
            list_files(&file, false),
            Err(ScanError::NotADirectory(path)) if path == file
        ));
    }

    #[test]
    fn req_01_an_empty_directory_has_no_files() {
        let dir = TempDir::new().unwrap();
        assert_eq!(list_files(dir.path(), false).unwrap(), FileList::default());
    }

    #[cfg(unix)]
    #[test]
    fn req_01_symbolic_links_are_not_followed_even_when_they_form_a_cycle() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        write(outside.path(), "fuera.rs", "x");
        write(dir.path(), "a/real.rs", "x");
        symlink(outside.path(), dir.path().join("a/enlace_fuera")).unwrap();
        symlink(dir.path(), dir.path().join("a/ciclo")).unwrap();
        symlink(dir.path().join("a/real.rs"), dir.path().join("a/enlace.rs")).unwrap();
        assert_eq!(listed(&dir, false), ["a/real.rs"]);
    }

    #[cfg(unix)]
    #[test]
    fn req_01_unreadable_directories_deep_in_the_tree_are_reported_with_their_full_path() {
        use debtscope_core::SkipReason;
        let dir = TempDir::new().unwrap();
        write(dir.path(), "a/b/cerrada/dentro.rs", "x");
        write(dir.path(), "a/b/ok.rs", "x");
        let closed = dir.path().join("a/b/cerrada");
        let _guard = crate::test_support::Closed::new(&closed);
        if fs::read_dir(&closed).is_ok() {
            return;
        }

        let list = list_files(dir.path(), false).unwrap();
        assert_eq!(list.files, ["a/b/ok.rs"]);
        assert_eq!(
            list.unreadable,
            [SkippedFile {
                path: "a/b/cerrada".to_string(),
                reason: SkipReason::Unreadable
            }]
        );
    }

    #[cfg(unix)]
    #[test]
    fn req_01_a_root_without_permission_is_reported_as_unreadable_not_as_missing() {
        let dir = TempDir::new().unwrap();
        write(dir.path(), "cerrada/raiz/x.rs", "x");
        let closed = dir.path().join("cerrada");
        let _guard = crate::test_support::Closed::new(&closed);
        if fs::metadata(closed.join("raiz")).is_ok() {
            return;
        }

        let result = list_files(&closed.join("raiz"), false);
        assert!(
            matches!(result, Err(ScanError::RootUnreadable(..))),
            "{result:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn req_01_unreadable_directories_are_reported_and_do_not_stop_the_walk() {
        use debtscope_core::SkipReason;
        let dir = TempDir::new().unwrap();
        write(dir.path(), "ok.rs", "x");
        write(dir.path(), "cerrada/dentro.rs", "x");
        let closed = dir.path().join("cerrada");
        let _guard = crate::test_support::Closed::new(&closed);
        if fs::read_dir(&closed).is_ok() {
            return;
        }

        let list = list_files(dir.path(), false).unwrap();
        assert_eq!(list.files, ["ok.rs"]);
        assert_eq!(
            list.unreadable,
            [SkippedFile {
                path: "cerrada".to_string(),
                reason: SkipReason::Unreadable
            }]
        );
    }

    #[cfg(unix)]
    #[test]
    fn req_15_a_file_name_that_is_not_utf8_is_reported_as_unreadable_not_dropped() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let dir = TempDir::new().unwrap();
        write(dir.path(), "ok.txt", "x");
        let odd = dir.path().join(OsStr::from_bytes(b"caf\xe9.txt"));
        // macOS (APFS) no admite nombres que no sean UTF-8: la prueba solo corre donde sí.
        if fs::write(odd, "secret").is_err() {
            return;
        }
        let list = list_files(dir.path(), false).unwrap();
        assert_eq!(list.files, ["ok.txt"]);
        assert_eq!(list.unreadable.len(), 1);
        assert_eq!(list.unreadable[0].reason, SkipReason::Unreadable);
        assert!(list.unreadable[0].path.starts_with("caf"));
    }
}
