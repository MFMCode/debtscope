//! Qué manifiestos deberían tener un lockfile y cuáles no lo tienen (higiene, REQ-16).

use debtscope_core::{DependencyReport, Ecosystem, Pin, is_test_path};

/// Lockfiles de Python que se reconocen al lado de un manifiesto, aunque no se lean.
const PYTHON_LOCKS: &[&str] = &["poetry.lock", "uv.lock", "pdm.lock", "Pipfile.lock"];

/// Lockfiles de Node que `debtscope` no lee pero que cuentan como lockfile.
const NODE_LOCKS: &[&str] = &["yarn.lock", "bun.lockb", "bun.lock", "npm-shrinkwrap.json"];

/// Los manifiestos que necesitan lockfile y los que no lo tienen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LockStatus {
    /// Manifiestos de Rust, Node, Python y Swift (Gradle no tiene lockfile que leer).
    pub lockable: usize,
    /// Rutas de los que no lo tienen, ordenadas.
    pub lockless: Vec<String>,
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// Si alguno de `names` está en la carpeta `dir`, o, con `ancestors`, en una de sus
/// carpetas superiores.
fn has_any(paths: &[String], dir: &str, names: &[&str], ancestors: bool) -> bool {
    let mut current = Some(dir);
    while let Some(candidate) = current {
        if names
            .iter()
            .any(|name| paths.binary_search(&join(candidate, name)).is_ok())
        {
            return true;
        }
        current = (ancestors && !candidate.is_empty())
            .then(|| candidate.rsplit_once('/').map_or("", |(parent, _)| parent));
    }
    false
}

/// Calcula qué manifiestos de `report` tienen lockfile; los que están en carpetas de pruebas
/// (`tests/`, `fixtures/`…) no cuentan. `paths` son las rutas del
/// repositorio, ordenadas.
///
/// - Rust, Node y Swift: el lockfile que `deps` emparejó, y en Node también `yarn.lock`,
///   `bun.lockb`, `bun.lock` o `npm-shrinkwrap.json` en la carpeta o en una superior.
/// - Python: un `requirements.txt` con todo fijado con `==`, o un lockfile de Python en la
///   misma carpeta (`poetry.lock`, `uv.lock`, `pdm.lock` o `Pipfile.lock`).
pub fn lock_status(report: &DependencyReport, paths: &[String]) -> LockStatus {
    let mut status = LockStatus::default();
    for manifest in &report.manifests {
        // Los manifiestos de pruebas y de datos de prueba no son del proyecto.
        if is_test_path(&manifest.path) {
            continue;
        }
        let dir = dir_of(&manifest.path);
        let has_lock = match manifest.ecosystem {
            Ecosystem::Gradle => continue,
            Ecosystem::Rust | Ecosystem::Swift => manifest.lockfile.is_some(),
            Ecosystem::Node => manifest.lockfile.is_some() || has_any(paths, dir, NODE_LOCKS, true),
            Ecosystem::Python => {
                // Un `requirements.txt` sin nada declarado (o solo con `-r otro.txt`, cuyas
                // dependencias no se ven aquí) no demuestra que todo esté fijado.
                let all_exact = file_name(&manifest.path) == "requirements.txt"
                    && !manifest.declared.is_empty()
                    && manifest.declared.iter().all(|dependency| {
                        dependency.pin.is_none() || dependency.pin == Some(Pin::Exact)
                    });
                all_exact || has_any(paths, dir, PYTHON_LOCKS, false)
            }
        };
        status.lockable += 1;
        if !has_lock {
            status.lockless.push(manifest.path.clone());
        }
    }
    status.lockless.sort();
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::{DepKind, DepSource, Dependency, Manifest};

    fn dependency(pin: Option<Pin>) -> Dependency {
        Dependency {
            name: "a".to_string(),
            requirement: None,
            kind: DepKind::Runtime,
            source: if pin.is_some() {
                DepSource::Registry
            } else {
                DepSource::Path
            },
            pin,
            resolved: None,
        }
    }

    fn manifest(
        path: &str,
        ecosystem: Ecosystem,
        lockfile: Option<&str>,
        pins: &[Option<Pin>],
    ) -> Manifest {
        Manifest {
            path: path.to_string(),
            ecosystem,
            partial: false,
            lockfile: lockfile.map(String::from),
            declared: pins.iter().map(|pin| dependency(*pin)).collect(),
        }
    }

    fn status(manifests: Vec<Manifest>, files: &[&str]) -> LockStatus {
        let mut paths: Vec<String> = files.iter().map(|f| (*f).to_string()).collect();
        paths.sort();
        lock_status(
            &DependencyReport::new(manifests, Vec::new(), Vec::new()),
            &paths,
        )
    }

    #[test]
    fn req_16_rust_node_and_swift_need_the_lockfile_deps_paired() {
        let result = status(
            vec![
                manifest("Cargo.toml", Ecosystem::Rust, Some("Cargo.lock"), &[]),
                manifest("web/package.json", Ecosystem::Node, None, &[]),
                manifest("ios/Package.swift", Ecosystem::Swift, None, &[]),
                manifest("tools/Cargo.toml", Ecosystem::Rust, None, &[]),
            ],
            &[],
        );
        assert_eq!(result.lockable, 4);
        assert_eq!(
            result.lockless,
            ["ios/Package.swift", "tools/Cargo.toml", "web/package.json"]
        );
    }

    #[test]
    fn req_16_gradle_is_not_lockable() {
        let result = status(
            vec![manifest("build.gradle", Ecosystem::Gradle, None, &[])],
            &[],
        );
        assert_eq!(result, LockStatus::default());
    }

    #[test]
    fn req_16_a_node_lockfile_deps_does_not_read_still_counts() {
        for lock in [
            "web/yarn.lock",
            "yarn.lock",
            "web/bun.lockb",
            "bun.lock",
            "web/npm-shrinkwrap.json",
        ] {
            let result = status(
                vec![manifest("web/package.json", Ecosystem::Node, None, &[])],
                &[lock],
            );
            assert!(result.lockless.is_empty(), "{lock}");
        }
        let elsewhere = status(
            vec![manifest("web/package.json", Ecosystem::Node, None, &[])],
            &["api/yarn.lock", "web/sub/yarn.lock"],
        );
        assert_eq!(elsewhere.lockless, ["web/package.json"]);
    }

    #[test]
    fn req_16_a_requirements_file_with_everything_pinned_needs_no_lockfile() {
        let pinned = status(
            vec![manifest(
                "requirements.txt",
                Ecosystem::Python,
                None,
                &[Some(Pin::Exact), Some(Pin::Exact), None],
            )],
            &[],
        );
        assert!(pinned.lockless.is_empty());
        for loose in [Pin::Range, Pin::Any] {
            let result = status(
                vec![manifest(
                    "requirements.txt",
                    Ecosystem::Python,
                    None,
                    &[Some(Pin::Exact), Some(loose)],
                )],
                &[],
            );
            assert_eq!(result.lockless, ["requirements.txt"], "{loose:?}");
        }
        let empty = status(
            vec![manifest("requirements.txt", Ecosystem::Python, None, &[])],
            &[],
        );
        assert_eq!(empty.lockless, ["requirements.txt"]);
    }

    #[test]
    fn req_16_a_python_lockfile_beside_the_manifest_counts_and_one_elsewhere_does_not() {
        for lock in ["poetry.lock", "uv.lock", "pdm.lock", "Pipfile.lock"] {
            let beside = status(
                vec![manifest(
                    "svc/pyproject.toml",
                    Ecosystem::Python,
                    None,
                    &[Some(Pin::Range)],
                )],
                &[&format!("svc/{lock}")],
            );
            assert!(beside.lockless.is_empty(), "{lock}");
            let far = status(
                vec![manifest(
                    "svc/pyproject.toml",
                    Ecosystem::Python,
                    None,
                    &[Some(Pin::Range)],
                )],
                &[lock],
            );
            assert_eq!(far.lockless, ["svc/pyproject.toml"], "{lock}");
        }
        // Un `pyproject.toml` nunca se salva por tener todo fijado.
        let pinned_pyproject = status(
            vec![manifest(
                "pyproject.toml",
                Ecosystem::Python,
                None,
                &[Some(Pin::Exact)],
            )],
            &[],
        );
        assert_eq!(pinned_pyproject.lockless, ["pyproject.toml"]);
    }

    #[test]
    fn req_16_manifests_in_test_folders_are_not_the_projects_and_do_not_count() {
        let result = status(
            vec![
                manifest("tests/corpus/pkg/package.json", Ecosystem::Node, None, &[]),
                manifest(
                    "crates/x/tests/fixtures/Cargo.toml",
                    Ecosystem::Rust,
                    None,
                    &[],
                ),
                manifest("web/package.json", Ecosystem::Node, None, &[]),
            ],
            &[],
        );
        assert_eq!(result.lockable, 1);
        assert_eq!(result.lockless, ["web/package.json"]);
    }
}
