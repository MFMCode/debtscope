//! Recorrido y lectura de repositorios.
//!
//! Este crate hace la entrada/salida y la ejecución en paralelo; el análisis de
//! cada archivo es una función pura de `debtscope-core`.

#![forbid(unsafe_code)]

pub mod read;
pub mod walk;

use std::path::PathBuf;

use thiserror::Error;

pub use read::process_file;
pub use walk::{FileList, list_files};

/// Tamaño máximo de archivo analizado por defecto: 1 MiB.
pub const DEFAULT_MAX_FILE_SIZE: u64 = 1024 * 1024;

/// Errores fatales del análisis: no se puede ni empezar.
#[derive(Debug, Error)]
pub enum ScanError {
    #[error("{}: no such file or directory", .0.display())]
    RootNotFound(PathBuf),
    #[error("{}: not a directory", .0.display())]
    NotADirectory(PathBuf),
    #[error("{}: {}", .0.display(), .1)]
    RootUnreadable(PathBuf, String),
}
