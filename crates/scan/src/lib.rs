//! Recorrido y lectura de repositorios.
//!
//! Este crate hace la entrada/salida y la ejecución en paralelo; el análisis de
//! cada archivo es una función pura de `debtscope-core`.

#![forbid(unsafe_code)]

pub mod read;
pub mod walk;

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use debtscope_core::{
    DependencyReport, Ecosystem, FileOutcome, SecretReport, is_test_path, is_vendored_path,
};
use debtscope_deps::locks::{LockStatus, lock_status};
use debtscope_deps::{ParsedFile, assemble::assemble};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use rayon::prelude::*;
use thiserror::Error;

pub use read::{
    FileScan, FileSecrets, SecretConfig, process_file, process_file_full,
    process_file_with_secrets, scan_secrets_only,
};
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
    #[error("could not start the thread pool: {0}")]
    ThreadPool(String),
}

/// Opciones del análisis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanOptions {
    /// Los archivos más grandes se omiten.
    pub max_file_size: u64,
    /// Si se analizan también los archivos y carpetas ocultos.
    pub include_hidden: bool,
    /// Hilos de análisis; `None` usa el paralelismo disponible.
    pub jobs: Option<NonZeroUsize>,
    /// Si también se buscan secretos en los archivos de pruebas.
    pub include_tests: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            max_file_size: DEFAULT_MAX_FILE_SIZE,
            include_hidden: false,
            jobs: None,
            include_tests: false,
        }
    }
}

/// Tamaño de pila de los hilos de análisis. `toml`, `serde_json` y `saphyr` recursan hasta
/// un límite propio de profundidad: no deben depender del valor por defecto de cada sistema.
const WORKER_STACK_BYTES: usize = 4 * 1024 * 1024;

/// El `.gitignore` de la raíz con sus reglas reales (negaciones, subcarpetas, anclajes), no
/// una búsqueda de texto: lo usa la higiene para saber si se ignora el artefacto de cada
/// ecosistema.
#[derive(Debug, Clone)]
pub struct RootGitignore(Gitignore);

impl RootGitignore {
    /// Si el `.gitignore` de la raíz ignora la ruta (relativa, con `/`) o alguna de sus
    /// carpetas.
    pub fn ignores(&self, relative: &str) -> bool {
        self.0
            .matched_path_or_any_parents(relative, false)
            .is_ignore()
    }
}

/// Lo que necesita la higiene y solo el recorrido conoce.
#[derive(Debug, Clone)]
pub struct HygieneScan {
    /// Rutas de los archivos que recorre el análisis, ordenadas: ocultos incluidos, pero sin
    /// los ignorados por `.gitignore`, `.ignore` o el ignore global del usuario (lo que
    /// hace el resultado dependiente de la máquina, como el resto del recorrido), las
    /// cachés de herramientas (salvo con `--hidden`, que las recorre) ni las carpetas
    /// vendorizadas.
    pub paths: Vec<String>,
    /// Ecosistemas de los manifiestos del proyecto (sin los de carpetas de pruebas).
    pub ecosystems: Vec<Ecosystem>,
    /// Manifiestos que necesitan lockfile y los que no lo tienen.
    pub locks: LockStatus,
    pub gitignore: RootGitignore,
}

/// Lo que sale de recorrer un repositorio.
#[derive(Debug, Clone)]
pub struct ScanOutput {
    /// Resultado de cada archivo para el conteo, en el orden de las rutas; los errores de
    /// lectura del recorrido van al final.
    pub outcomes: Vec<FileOutcome>,
    /// Manifiestos y lockfiles de dependencias, ya ensamblados.
    pub dependencies: DependencyReport,
    /// Secretos de los archivos de texto que se examinan (ocultos y de cualquier extensión
    /// incluidos; no los excluidos por ruta, los de más de `max_file_size`, los que no son
    /// UTF-8, los binarios ni los que se declaran generados).
    pub secrets: SecretReport,
    pub hygiene: HygieneScan,
}

/// Recorre `root` y procesa cada archivo en paralelo.
///
/// El resultado sigue el orden de las rutas, así que no depende del número de
/// hilos.
pub fn scan(root: &Path, options: &ScanOptions) -> Result<ScanOutput, ScanError> {
    let list = list_files(root, options.include_hidden)?;
    let pool = build_pool(options.jobs)?;
    let ignore = load_secret_ignore(root);
    let config = SecretConfig {
        include_tests: options.include_tests,
        ignore: &ignore,
    };
    let (scans, extra): (Vec<FileScan>, Vec<Option<FileSecrets>>) = pool.install(|| {
        (
            list.files
                .par_iter()
                .map(|relative| {
                    process_file_with_secrets(root, relative, options.max_file_size, &config)
                })
                .collect(),
            list.extra
                .par_iter()
                .map(|relative| scan_secrets_only(root, relative, options.max_file_size, &config))
                .collect(),
        )
    });
    let mut outcomes = Vec::with_capacity(scans.len() + list.unreadable.len());
    let mut files: Vec<ParsedFile> = Vec::new();
    let mut errors = Vec::new();
    let mut findings = Vec::new();
    let (mut suppressed, mut examined) = (0u64, 0u64);
    let mut take_secrets = |secrets: Option<FileSecrets>| {
        if let Some(secrets) = secrets {
            examined += 1;
            suppressed += secrets.suppressed;
            findings.extend(secrets.findings);
        }
    };
    for scanned in scans {
        outcomes.push(scanned.outcome);
        match scanned.manifest {
            Some(Ok(file)) => files.push(file),
            Some(Err(error)) => errors.push(error),
            None => {}
        }
        take_secrets(scanned.secrets);
    }
    extra.into_iter().for_each(&mut take_secrets);
    outcomes.extend(list.unreadable.into_iter().map(FileOutcome::Skipped));
    let mut paths: Vec<String> = list
        .files
        .iter()
        .chain(&list.extra)
        .filter(|path| !is_vendored_path(path))
        .cloned()
        .collect();
    paths.sort();
    let dependencies = assemble(files, errors);
    let locks = lock_status(&dependencies, &paths);
    let mut ecosystems: Vec<Ecosystem> = dependencies
        .manifests
        .iter()
        .filter(|manifest| !is_test_path(&manifest.path))
        .map(|manifest| manifest.ecosystem)
        .collect();
    ecosystems.sort();
    ecosystems.dedup();
    Ok(ScanOutput {
        outcomes,
        dependencies,
        secrets: SecretReport::new(findings, suppressed, examined),
        hygiene: HygieneScan {
            paths,
            ecosystems,
            locks,
            gitignore: load_root_gitignore(root),
        },
    })
}

/// `.debtscope-ignore` de la raíz: patrones de ruta con la sintaxis de `.gitignore`, solo
/// para los secretos. Sin el archivo, o con líneas que no se entienden, no ignora nada.
fn load_secret_ignore(root: &Path) -> Gitignore {
    let mut builder = GitignoreBuilder::new(root);
    let _ = builder.add(root.join(".debtscope-ignore"));
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

/// El `.gitignore` de la raíz. Sin él, o con líneas que no se entienden, no ignora nada.
fn load_root_gitignore(root: &Path) -> RootGitignore {
    let mut builder = GitignoreBuilder::new(root);
    let _ = builder.add(root.join(".gitignore"));
    RootGitignore(builder.build().unwrap_or_else(|_| Gitignore::empty()))
}

/// Recorre `root` y devuelve solo el resultado de cada archivo para el conteo.
pub fn scan_repository(root: &Path, options: &ScanOptions) -> Result<Vec<FileOutcome>, ScanError> {
    scan(root, options).map(|output| output.outcomes)
}

/// Pool de hilos propio, para que `--jobs 1` sea realmente secuencial y medible.
fn build_pool(jobs: Option<NonZeroUsize>) -> Result<rayon::ThreadPool, ScanError> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(jobs.map_or(0, NonZeroUsize::get))
        .stack_size(WORKER_STACK_BYTES)
        .build()
        .map_err(|error| ScanError::ThreadPool(error.to_string()))
}

#[cfg(all(test, unix))]
pub(crate) mod test_support {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    /// Quita todos los permisos a una carpeta y los restaura al salir del ámbito,
    /// aunque la prueba entre en pánico, para que el directorio temporal siga
    /// pudiéndose borrar.
    pub(crate) struct Closed(PathBuf);

    impl Closed {
        pub(crate) fn new(path: &Path) -> Self {
            fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
            Self(path.to_path_buf())
        }
    }

    impl Drop for Closed {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::{SkipReason, ToolInfo, build_report};
    use std::fs;
    use tempfile::TempDir;

    fn write(root: &Path, relative: &str, content: &[u8]) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn jobs(count: usize) -> Option<NonZeroUsize> {
        NonZeroUsize::new(count)
    }

    fn options(count: usize) -> ScanOptions {
        ScanOptions {
            jobs: jobs(count),
            ..ScanOptions::default()
        }
    }

    fn big_tree() -> TempDir {
        let dir = TempDir::new().unwrap();
        for i in 0..240 {
            let extension = ["rs", "py", "md", "txt", "js"][i % 5];
            let path = format!("d{}/s{}/f{i}.{extension}", i % 7, i % 3);
            let content = format!("// c{i}\nfn f{i}() {{}}\n\n/* TODO {i} */\n");
            write(dir.path(), &path, content.as_bytes());
        }
        write(dir.path(), "bin.rs", b"\0\0");
        write(dir.path(), "latin1.py", &[0xff, 0xfe]);
        dir
    }

    #[test]
    fn req_05_the_pool_has_the_requested_number_of_threads() {
        assert_eq!(build_pool(jobs(1)).unwrap().current_num_threads(), 1);
        assert_eq!(build_pool(jobs(3)).unwrap().current_num_threads(), 3);
        assert!(build_pool(None).unwrap().current_num_threads() >= 1);
    }

    #[test]
    fn req_05_results_do_not_depend_on_the_number_of_threads_and_follow_path_order() {
        let dir = big_tree();
        let one = scan_repository(dir.path(), &options(1)).unwrap();
        assert_eq!(one.len(), 242);
        for count in [2, 8] {
            assert_eq!(
                scan_repository(dir.path(), &options(count)).unwrap(),
                one,
                "jobs = {count}"
            );
        }
        let paths: Vec<_> = one
            .iter()
            .filter_map(|outcome| match outcome {
                FileOutcome::Analyzed { path, .. } => Some(path.clone()),
                _ => None,
            })
            .collect();
        let mut sorted = paths.clone();
        sorted.sort();
        assert_eq!(paths, sorted);
    }

    #[test]
    fn req_18_problem_files_do_not_stop_the_analysis_and_are_reported_with_their_reason() {
        let dir = TempDir::new().unwrap();
        write(dir.path(), "ok.rs", b"fn a() {}\n// c\n");
        write(dir.path(), "bin.rs", b"fn a() {}\0");
        write(dir.path(), "grande.rs", &[b'a'; 200]);
        write(dir.path(), "latin1.rs", &[b'a', 0xff]);
        write(dir.path(), "datos.xyz", b"x");
        let options = ScanOptions {
            max_file_size: 100,
            ..ScanOptions::default()
        };

        let outcomes = scan_repository(dir.path(), &options).unwrap();
        let report = build_report(
            outcomes,
            ToolInfo {
                name: "debtscope".to_string(),
                version: "test".to_string(),
            },
        );
        assert_eq!(report.summary.files, 1);
        assert_eq!(report.summary.unrecognized_files, 1);
        let skipped: Vec<_> = report
            .skipped
            .iter()
            .map(|s| (s.path.as_str(), s.reason))
            .collect();
        assert_eq!(
            skipped,
            [
                ("bin.rs", SkipReason::Binary),
                ("grande.rs", SkipReason::TooLarge),
                ("latin1.rs", SkipReason::NotUtf8),
            ]
        );
        assert_eq!(report.summary.counts.code, 1);
        assert_eq!(report.summary.counts.comments, 1);
    }

    #[test]
    fn req_01_options_reach_the_walk_and_the_reader() {
        let dir = TempDir::new().unwrap();
        write(dir.path(), ".oculto.rs", b"fn a() {}\n");
        write(dir.path(), "visible.rs", b"fn a() {}\n");
        let analyzed = |options: &ScanOptions| {
            scan_repository(dir.path(), options)
                .unwrap()
                .iter()
                .filter(|outcome| matches!(outcome, FileOutcome::Analyzed { .. }))
                .count()
        };
        assert_eq!(analyzed(&ScanOptions::default()), 1);
        assert_eq!(
            analyzed(&ScanOptions {
                include_hidden: true,
                ..ScanOptions::default()
            }),
            2
        );
        assert_eq!(
            analyzed(&ScanOptions {
                max_file_size: 3,
                ..ScanOptions::default()
            }),
            0
        );
    }

    #[test]
    fn req_01_default_options_use_a_one_mebibyte_limit_and_skip_hidden_files() {
        let defaults = ScanOptions::default();
        assert_eq!(defaults.max_file_size, 1_048_576);
        assert_eq!(DEFAULT_MAX_FILE_SIZE, 1_048_576);
        assert!(!defaults.include_hidden);
        assert_eq!(defaults.jobs, None);
    }

    #[test]
    fn req_01_a_missing_root_is_a_fatal_error() {
        let dir = TempDir::new().unwrap();
        let result = scan_repository(&dir.path().join("no-existe"), &ScanOptions::default());
        assert!(matches!(result, Err(ScanError::RootNotFound(_))));
    }

    #[cfg(unix)]
    #[test]
    fn req_18_unreadable_files_and_directories_are_reported_and_the_rest_is_analyzed() {
        use debtscope_core::SkippedFile;
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        write(dir.path(), "ok.rs", b"fn a() {}\n");
        write(dir.path(), "cerrado.rs", b"fn a() {}\n");
        write(dir.path(), "carpeta/x.rs", b"fn a() {}\n");
        let file = dir.path().join("cerrado.rs");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        let _guard = crate::test_support::Closed::new(&dir.path().join("carpeta"));
        if fs::read(&file).is_ok() {
            return;
        }

        let outcomes = scan_repository(dir.path(), &ScanOptions::default()).unwrap();
        let skipped: Vec<_> = outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                FileOutcome::Skipped(SkippedFile { path, reason }) => {
                    Some((path.as_str(), *reason))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            skipped,
            [
                ("cerrado.rs", SkipReason::Unreadable),
                ("carpeta", SkipReason::Unreadable)
            ]
        );
        assert_eq!(outcomes.len(), 3);
    }

    #[test]
    fn req_13_the_worker_threads_have_room_for_a_large_stack_frame() {
        // Con el tamaño por defecto de un hilo (2 MiB) esto desbordaría la pila.
        let pool = build_pool(NonZeroUsize::new(2)).unwrap();
        let sum = pool.install(|| {
            let frame = [1u8; 3 * 1024 * 1024];
            std::hint::black_box(&frame)
                .iter()
                .step_by(1024 * 1024)
                .map(|byte| u32::from(*byte))
                .sum::<u32>()
        });
        assert_eq!(sum, 3);
    }
}
