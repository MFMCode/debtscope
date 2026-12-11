//! Une lo que se ha leído de cada archivo: empareja manifiestos y lockfiles, resuelve
//! las versiones y detecta los duplicados.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use debtscope_core::{
    DepError, DepSource, Dependency, DependencyReport, Duplicate, Ecosystem, Lockfile, Manifest,
    Pin, find_duplicates,
};

use crate::{
    CatalogEntry, FileKind, LockedProject, Parsed, ParsedFile, ParsedLock, ParsedManifest, is_lock,
};

fn ecosystem(kind: FileKind) -> Ecosystem {
    match kind {
        FileKind::CargoToml | FileKind::CargoLock => Ecosystem::Rust,
        FileKind::PackageJson | FileKind::PackageLock | FileKind::PnpmLock => Ecosystem::Node,
        FileKind::RequirementsTxt | FileKind::PyprojectToml => Ecosystem::Python,
        FileKind::GradleCatalog | FileKind::GradleBuild => Ecosystem::Gradle,
        FileKind::PackageSwift | FileKind::PackageResolved => Ecosystem::Swift,
    }
}

/// La carpeta de un archivo, vacía si está en la raíz.
fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// La carpeta que contiene a `dir`, o `None` si es la raíz.
fn parent_of(dir: &str) -> Option<&str> {
    (!dir.is_empty()).then(|| dir.rsplit_once('/').map_or("", |(parent, _)| parent))
}

/// Un lockfile con lo que se necesita de él, calculado una sola vez aunque lo usen
/// miles de manifiestos.
struct LockInfo<'a> {
    file: &'a ParsedFile,
    packages: u64,
    duplicates: Vec<Duplicate>,
    projects: BTreeMap<&'a str, &'a LockedProject>,
}

impl<'a> LockInfo<'a> {
    fn new(file: &'a ParsedFile, lock: &'a ParsedLock) -> Self {
        Self {
            file,
            packages: lock.packages.len() as u64,
            duplicates: find_duplicates(
                lock.packages
                    .iter()
                    .map(|package| (package.name.as_str(), package.version.as_str())),
            ),
            projects: lock
                .projects
                .iter()
                .map(|project| (project.key.as_str(), project))
                .collect(),
        }
    }
}

/// Lockfiles por ecosistema y carpeta.
type Locks<'a> = BTreeMap<Ecosystem, BTreeMap<&'a str, LockInfo<'a>>>;

/// Empareja los manifiestos con sus lockfiles, resuelve las versiones y detecta los
/// duplicados. El resultado no depende del orden de `files`.
pub fn assemble(mut files: Vec<ParsedFile>, errors: Vec<DepError>) -> DependencyReport {
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let mut locks: Locks = BTreeMap::new();
    let mut workspaces: BTreeMap<&str, &ParsedManifest> = BTreeMap::new();
    for file in &files {
        match &file.parsed {
            Parsed::Lock(lock) if is_lock(file.kind) => {
                // Con `package-lock.json` y `pnpm-lock.yaml` en la misma carpeta se usa el
                // primero: los archivos van ordenados por ruta y «package» va antes que «pnpm».
                locks
                    .entry(ecosystem(file.kind))
                    .or_default()
                    .entry(dir_of(&file.path))
                    .or_insert_with(|| LockInfo::new(file, lock));
            }
            Parsed::Manifest(manifest)
                if file.kind == FileKind::CargoToml && !manifest.workspace.is_empty() =>
            {
                workspaces.insert(dir_of(&file.path), manifest);
            }
            _ => {}
        }
    }

    let mut catalogs: Catalogs = BTreeMap::new();
    for file in &files {
        if let (FileKind::GradleCatalog, Parsed::Manifest(catalog)) = (file.kind, &file.parsed) {
            catalogs
                .entry(catalog_root(&file.path))
                .or_insert_with(|| aliases(catalog));
        }
    }

    let mut used: BTreeSet<(Ecosystem, &str)> = BTreeSet::new();
    let manifests = files
        .iter()
        .filter(|file| !is_lock(file.kind) && file.kind != FileKind::GradleCatalog)
        .filter_map(|file| match &file.parsed {
            Parsed::Manifest(manifest) => Some(build(
                file,
                manifest,
                &Context {
                    locks: &locks,
                    workspaces: &workspaces,
                    catalogs: &catalogs,
                },
                &mut used,
            )),
            Parsed::Lock(_) => None,
        })
        .collect();
    let lockfiles = used
        .into_iter()
        .filter_map(|(ecosystem, dir)| {
            let info = locks.get(&ecosystem)?.get(dir)?;
            Some(Lockfile {
                path: info.file.path.clone(),
                ecosystem,
                packages: info.packages,
                duplicates: info.duplicates.clone(),
            })
        })
        .collect();
    DependencyReport::new(manifests, lockfiles, errors)
}

/// Lo que se necesita de los demás archivos para completar un manifiesto.
struct Context<'c, 'a> {
    locks: &'c Locks<'a>,
    workspaces: &'c BTreeMap<&'a str, &'a ParsedManifest>,
    catalogs: &'c Catalogs<'a>,
}

/// Las bibliotecas de cada catálogo de Gradle por su alias normalizado, para resolver
/// cada referencia sin recorrer el catálogo.
type Catalogs<'a> = BTreeMap<&'a str, HashMap<String, &'a CatalogEntry>>;

/// Gradle trata `-`, `_` y `.` como el mismo separador en un alias. Gana la primera.
fn aliases(catalog: &ParsedManifest) -> HashMap<String, &CatalogEntry> {
    let mut map = HashMap::new();
    for entry in &catalog.catalog {
        let alias = entry.alias.replace(['-', '_'], ".");
        map.entry(alias).or_insert(entry);
    }
    map
}

/// La carpeta a la que sirve un catálogo de Gradle: la que contiene a su carpeta
/// `gradle/` (`gradle/libs.versions.toml`), o la suya si está suelto.
fn catalog_root(path: &str) -> &str {
    let dir = dir_of(path);
    match dir.rsplit_once('/') {
        Some((parent, "gradle")) => parent,
        None if dir == "gradle" => "",
        _ => dir,
    }
}

/// Sustituye las referencias `libs.x.y` por la biblioteca del catálogo más cercano. Las
/// que no se resuelven se descartan: no se inventa un nombre.
fn resolve_catalog(declared: Vec<Dependency>, dir: &str, catalogs: &Catalogs) -> Vec<Dependency> {
    let mut current = Some(dir);
    let catalog = loop {
        let Some(candidate) = current else {
            break None;
        };
        if let Some(catalog) = catalogs.get(candidate) {
            break Some(catalog);
        }
        current = parent_of(candidate);
    };
    declared
        .into_iter()
        .filter_map(|mut dependency| {
            // Una coordenada Maven (`libs.acme:foo`) lleva `:`; una referencia al catálogo no.
            let Some(alias) = dependency
                .name
                .strip_prefix("libs.")
                .filter(|_| !dependency.name.contains(':'))
            else {
                return Some(dependency);
            };
            let entry = catalog?.get(alias)?;
            dependency.name.clone_from(&entry.name);
            dependency.requirement.clone_from(&entry.requirement);
            dependency.pin = entry.pin;
            dependency.resolved = entry
                .requirement
                .clone()
                .filter(|_| entry.pin == Some(Pin::Exact));
            Some(dependency)
        })
        .collect()
}

fn build<'a>(
    file: &ParsedFile,
    parsed: &ParsedManifest,
    context: &Context<'_, 'a>,
    used: &mut BTreeSet<(Ecosystem, &'a str)>,
) -> Manifest {
    let Context {
        locks,
        workspaces,
        catalogs,
    } = context;
    let ecosystem = ecosystem(file.kind);
    let dir = dir_of(&file.path);
    let mut declared = parsed.declared.clone();
    if file.kind == FileKind::CargoToml {
        inherit(&mut declared, &parsed.inherited, dir, workspaces);
    }
    if file.kind == FileKind::GradleBuild {
        declared = resolve_catalog(declared, dir, catalogs);
    }

    let mut manifest = Manifest {
        path: file.path.clone(),
        ecosystem,
        partial: matches!(ecosystem, Ecosystem::Gradle | Ecosystem::Swift),
        lockfile: None,
        declared,
    };
    if let Some((lock_dir, info)) = nearest_lock(locks, ecosystem, dir) {
        let project_key = match ecosystem {
            // Un manifiesto de Rust sin `[package]` (un *workspace* virtual) no es un
            // proyecto del lockfile.
            Ecosystem::Rust => parsed.package.as_deref(),
            _ => Some(
                dir.strip_prefix(lock_dir)
                    .map_or("", |rest| rest.trim_start_matches('/')),
            ),
        };
        let project = project_key.and_then(|key| info.projects.get(key));
        for dependency in &mut manifest.declared {
            if dependency.source != DepSource::Path {
                dependency.resolved = project
                    .and_then(|project| project.resolved.get(&dependency.name))
                    .cloned();
            }
        }
        manifest.lockfile = Some(info.file.path.clone());
        used.insert((ecosystem, lock_dir));
    }
    manifest
}

/// El lockfile del ecosistema en la carpeta `dir` o en la más cercana por encima, con
/// la carpeta en la que está (un prefijo de `dir`).
fn nearest_lock<'l, 'a>(
    locks: &'l Locks<'a>,
    ecosystem: Ecosystem,
    dir: &str,
) -> Option<(&'a str, &'l LockInfo<'a>)> {
    let in_ecosystem = locks.get(&ecosystem)?;
    let mut current = Some(dir);
    while let Some(candidate) = current {
        if let Some((lock_dir, info)) = in_ecosystem.get_key_value(candidate) {
            return Some((lock_dir, info));
        }
        current = parent_of(candidate);
    }
    None
}

/// Las dependencias con `workspace = true` toman requisito, origen y `pin` del
/// `workspace.dependencies` del manifiesto más cercano que lo tenga (el propio incluido).
fn inherit(
    declared: &mut [Dependency],
    inherited: &[usize],
    dir: &str,
    workspaces: &BTreeMap<&str, &ParsedManifest>,
) {
    let mut current = Some(dir);
    let root = loop {
        let Some(candidate) = current else { return };
        if let Some(root) = workspaces.get(candidate) {
            break root;
        }
        current = parent_of(candidate);
    };
    for &at in inherited {
        let Some(dependency) = declared.get_mut(at) else {
            continue;
        };
        if let Some(shared) = root.workspace.get(&dependency.name) {
            dependency.name.clone_from(&shared.name);
            dependency.requirement.clone_from(&shared.requirement);
            dependency.source = shared.source;
            dependency.pin = shared.pin;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileKind, parse};
    use debtscope_core::{
        DepErrorReason, DepKind, DepSource, Dependency, Ecosystem, Manifest, Pin,
    };

    fn file(path: &str, text: &str) -> ParsedFile {
        let kind = crate::classify(path).unwrap_or_else(|| panic!("{path}"));
        ParsedFile {
            path: path.to_string(),
            kind,
            parsed: parse(kind, text).unwrap_or_else(|e| panic!("{path}: {e:?}")),
        }
    }

    fn report(files: Vec<ParsedFile>) -> DependencyReport {
        assemble(files, Vec::new())
    }

    fn manifest<'a>(report: &'a DependencyReport, path: &str) -> &'a Manifest {
        report
            .manifests
            .iter()
            .find(|m| m.path == path)
            .unwrap_or_else(|| {
                panic!(
                    "falta {path}: {:?}",
                    report.manifests.iter().map(|m| &m.path).collect::<Vec<_>>()
                )
            })
    }

    fn lockfile<'a>(report: &'a DependencyReport, path: &str) -> &'a Lockfile {
        report
            .lockfiles
            .iter()
            .find(|l| l.path == path)
            .unwrap_or_else(|| panic!("falta el lockfile {path}"))
    }

    fn dep<'a>(manifest: &'a Manifest, name: &str) -> &'a Dependency {
        manifest
            .declared
            .iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("falta {name} en {:?}", manifest.declared))
    }

    const CARGO_LOCK: &str = r#"
version = 4
[[package]]
name = "app"
version = "0.1.0"
dependencies = ["rand", "serde", "syn 1.0.109", "tempfile"]
[[package]]
name = "rand"
version = "0.8.5"
source = "registry+https://github.com/rust-lang/crates.io-index"
[[package]]
name = "serde"
version = "1.0.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
[[package]]
name = "syn"
version = "1.0.109"
source = "registry+https://github.com/rust-lang/crates.io-index"
[[package]]
name = "syn"
version = "2.0.50"
source = "registry+https://github.com/rust-lang/crates.io-index"
[[package]]
name = "tempfile"
version = "3.1.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;

    #[test]
    fn req_13_a_cargo_manifest_is_resolved_with_the_lockfile_next_to_it() {
        let report = report(vec![
            file(
                "Cargo.toml",
                "[package]\nname = \"app\"\n[dependencies]\nserde = \"1\"\nrand = { version = \"=0.8.5\" }\nlocal = { path = \"../local\" }\nrenamed = { package = \"syn\", version = \"1\" }\nmissing = \"1\"\n[dev-dependencies]\ntempfile = \"3\"\n",
            ),
            file("Cargo.lock", CARGO_LOCK),
        ]);
        let m = manifest(&report, "Cargo.toml");
        assert_eq!(
            (m.ecosystem, m.partial, m.lockfile.as_deref()),
            (Ecosystem::Rust, false, Some("Cargo.lock"))
        );
        assert_eq!(dep(m, "serde").resolved.as_deref(), Some("1.0.1"));
        assert_eq!(dep(m, "serde").pin, Some(Pin::Range));
        assert_eq!(dep(m, "rand").resolved.as_deref(), Some("0.8.5"));
        assert_eq!(dep(m, "tempfile").resolved.as_deref(), Some("3.1.0"));
        // Una ruta local no se resuelve, y la renombrada se busca con su nombre real.
        assert_eq!(dep(m, "local").resolved, None);
        assert_eq!(dep(m, "local").source, DepSource::Path);
        assert_eq!(dep(m, "syn").resolved.as_deref(), Some("1.0.109"));
        assert_eq!(dep(m, "missing").resolved, None);
        let lock = lockfile(&report, "Cargo.lock");
        assert_eq!((lock.ecosystem, lock.packages), (Ecosystem::Rust, 6));
        assert_eq!(lock.duplicates.len(), 1);
        assert_eq!(
            (
                lock.duplicates[0].name.as_str(),
                lock.duplicates[0].versions.clone()
            ),
            ("syn", vec!["1.0.109".to_string(), "2.0.50".to_string()])
        );
        let rust = &report.summary.ecosystems[0];
        assert_eq!((rust.declared, rust.unpinned_without_lock), (6, 1));
    }

    #[test]
    fn req_13_a_manifest_without_a_lockfile_keeps_its_requirements_unresolved() {
        let report = report(vec![file(
            "Cargo.toml",
            "[package]\nname = \"app\"\n[dependencies]\nserde = \"1\"\n",
        )]);
        let m = manifest(&report, "Cargo.toml");
        assert_eq!(m.lockfile, None);
        assert!(report.lockfiles.is_empty());
        assert_eq!(dep(m, "serde").resolved, None);
        assert_eq!(report.summary.ecosystems[0].unpinned_without_lock, 1);
    }

    #[test]
    fn req_13_a_lockfile_without_a_manifest_is_not_reported() {
        let report = report(vec![file("Cargo.lock", CARGO_LOCK)]);
        assert!(report.manifests.is_empty() && report.errors.is_empty());
    }

    #[test]
    fn req_13_a_manifest_whose_package_is_not_in_the_lockfile_is_left_unresolved() {
        let report = report(vec![
            file(
                "Cargo.toml",
                "[package]\nname = \"other\"\n[dependencies]\nserde = \"1\"\n",
            ),
            file("Cargo.lock", CARGO_LOCK),
        ]);
        let m = manifest(&report, "Cargo.toml");
        assert_eq!(m.lockfile.as_deref(), Some("Cargo.lock"));
        assert_eq!(dep(m, "serde").resolved, None);
        assert_eq!(lockfile(&report, "Cargo.lock").packages, 6);
    }

    const WORKSPACE_LOCK: &str = r#"
version = 4
[[package]]
name = "a"
version = "0.1.0"
dependencies = ["rand", "serde"]
[[package]]
name = "b"
version = "0.1.0"
dependencies = ["serde"]
[[package]]
name = "rand"
version = "0.8.5"
source = "registry+x"
[[package]]
name = "serde"
version = "1.0.1"
source = "registry+x"
"#;

    fn workspace() -> Vec<ParsedFile> {
        vec![
            file(
                "Cargo.toml",
                "[workspace]\nmembers = [\"a\", \"b\"]\n[workspace.dependencies]\nserde = \"1\"\nrand = { version = \"=0.8.5\" }\nunused = \"2\"\n",
            ),
            file(
                "a/Cargo.toml",
                "[package]\nname = \"a\"\n[dependencies]\nserde = { workspace = true }\nown = \"3\"\n[dev-dependencies]\nrand = { workspace = true }\n",
            ),
            file(
                "b/Cargo.toml",
                "[package]\nname = \"b\"\n[dependencies]\nserde = { workspace = true, optional = true }\n",
            ),
            file("Cargo.lock", WORKSPACE_LOCK),
        ]
    }

    #[test]
    fn req_13_workspace_members_inherit_requirements_and_resolve_with_the_root_lockfile() {
        let report = report(workspace());
        let a = manifest(&report, "a/Cargo.toml");
        let serde = dep(a, "serde");
        assert_eq!(
            (
                serde.requirement.as_deref(),
                serde.pin,
                serde.source,
                serde.resolved.as_deref()
            ),
            (
                Some("1"),
                Some(Pin::Range),
                DepSource::Registry,
                Some("1.0.1")
            )
        );
        let rand = dep(a, "rand");
        assert_eq!(
            (rand.kind, rand.pin, rand.resolved.as_deref()),
            (DepKind::Dev, Some(Pin::Exact), Some("0.8.5"))
        );
        assert_eq!(dep(a, "own").resolved, None);
        let b = manifest(&report, "b/Cargo.toml");
        assert_eq!(dep(b, "serde").kind, DepKind::Optional);
        assert_eq!(dep(b, "serde").resolved.as_deref(), Some("1.0.1"));
        assert_eq!(a.lockfile.as_deref(), Some("Cargo.lock"));
        assert_eq!(b.lockfile.as_deref(), Some("Cargo.lock"));
    }

    #[test]
    fn req_13_a_virtual_workspace_root_has_no_direct_dependencies_of_its_own() {
        let report = report(workspace());
        let root = manifest(&report, "Cargo.toml");
        assert!(root.declared.is_empty());
        assert_eq!(root.lockfile.as_deref(), Some("Cargo.lock"));
        // Los tres manifiestos comparten el lockfile: sus paquetes cuentan una vez.
        let rust = &report.summary.ecosystems[0];
        assert_eq!((rust.manifests, rust.locked_packages), (3, 4));
    }

    #[test]
    fn req_13_an_inherited_dependency_without_a_workspace_root_stays_without_requirement() {
        let report = report(vec![file(
            "a/Cargo.toml",
            "[package]\nname = \"a\"\n[dependencies]\nserde = { workspace = true }\n",
        )]);
        let serde = dep(manifest(&report, "a/Cargo.toml"), "serde");
        assert_eq!(
            (&serde.requirement, serde.pin, serde.resolved.as_deref()),
            (&None, None, None)
        );
    }

    #[test]
    fn req_13_a_root_package_inherits_from_its_own_workspace_table() {
        let report = report(vec![file(
            "Cargo.toml",
            "[package]\nname = \"root\"\n[workspace.dependencies]\nserde = \"1\"\n[dependencies]\nserde = { workspace = true }\n",
        )]);
        let serde = dep(manifest(&report, "Cargo.toml"), "serde");
        assert_eq!(
            (serde.requirement.as_deref(), serde.pin),
            (Some("1"), Some(Pin::Range))
        );
    }

    const NPM_LOCK: &str = r#"{"lockfileVersion": 3, "packages": {
      "": {"dependencies": {"react": "^18"}, "devDependencies": {"jest": "^29"}},
      "node_modules/react": {"version": "18.2.0"},
      "node_modules/jest": {"version": "29.0.0"},
      "node_modules/semver": {"version": "7.5.0"},
      "node_modules/jest/node_modules/semver": {"version": "5.7.2"},
      "packages/web": {"name": "web", "dependencies": {"react": "^17"}},
      "packages/web/node_modules/react": {"version": "17.0.2"}
    }}"#;

    #[test]
    fn req_13_node_manifests_are_resolved_by_their_folder_in_the_lockfile() {
        let report = report(vec![
            file(
                "package.json",
                r#"{"name": "root", "dependencies": {"react": "^18"}, "devDependencies": {"jest": "^29"}}"#,
            ),
            file(
                "packages/web/package.json",
                r#"{"name": "web", "dependencies": {"react": "^17"}}"#,
            ),
            file("package-lock.json", NPM_LOCK),
        ]);
        let root = manifest(&report, "package.json");
        assert_eq!(dep(root, "react").resolved.as_deref(), Some("18.2.0"));
        assert_eq!(dep(root, "jest").resolved.as_deref(), Some("29.0.0"));
        let web = manifest(&report, "packages/web/package.json");
        assert_eq!(dep(web, "react").resolved.as_deref(), Some("17.0.2"));
        assert_eq!(web.lockfile.as_deref(), Some("package-lock.json"));
        let lock = lockfile(&report, "package-lock.json");
        assert_eq!(lock.packages, 5);
        assert_eq!(lock.duplicates.len(), 2);
        let names: Vec<_> = lock.duplicates.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["react", "semver"]);
        let node = &report.summary.ecosystems[0];
        assert_eq!(
            (node.manifests, node.locked_packages, node.duplicates),
            (2, 5, 2)
        );
    }

    #[test]
    fn req_13_a_node_manifest_with_a_lockfile_in_a_parent_folder_finds_it() {
        let report = report(vec![
            file(
                "apps/web/package.json",
                r#"{"dependencies": {"react": "^18"}}"#,
            ),
            file(
                "package-lock.json",
                r#"{"lockfileVersion": 3, "packages": {"": {}, "node_modules/react": {"version": "18.2.0"}}}"#,
            ),
        ]);
        let m = manifest(&report, "apps/web/package.json");
        assert_eq!(m.lockfile.as_deref(), Some("package-lock.json"));
        // El lockfile no conoce esa carpeta como proyecto: sin versión resuelta.
        assert_eq!(dep(m, "react").resolved, None);
    }

    #[test]
    fn req_13_the_closest_lockfile_wins_over_one_further_up() {
        let near = r#"{"lockfileVersion": 3, "packages": {"": {"dependencies": {"a": "*"}}, "node_modules/a": {"version": "2.0.0"}}}"#;
        let far = r#"{"lockfileVersion": 3, "packages": {"": {"dependencies": {"a": "*"}}, "node_modules/a": {"version": "1.0.0"}}}"#;
        let report = report(vec![
            file("package-lock.json", far),
            file("app/package-lock.json", near),
            file("app/package.json", r#"{"dependencies": {"a": "*"}}"#),
            file("other/package.json", r#"{"dependencies": {"a": "*"}}"#),
        ]);
        assert_eq!(
            manifest(&report, "app/package.json").lockfile.as_deref(),
            Some("app/package-lock.json")
        );
        assert_eq!(
            dep(manifest(&report, "app/package.json"), "a")
                .resolved
                .as_deref(),
            Some("2.0.0")
        );
        assert_eq!(
            manifest(&report, "other/package.json").lockfile.as_deref(),
            Some("package-lock.json")
        );
    }

    #[test]
    fn req_13_a_pnpm_lockfile_resolves_by_importer() {
        let pnpm = "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      react:\n        specifier: ^18\n        version: 18.2.0\n  packages/web:\n    dependencies:\n      react:\n        specifier: ^17\n        version: 17.0.2\npackages:\n  react@17.0.2:\n    resolution: {}\n  react@18.2.0:\n    resolution: {}\n";
        let report = report(vec![
            file("package.json", r#"{"dependencies": {"react": "^18"}}"#),
            file(
                "packages/web/package.json",
                r#"{"dependencies": {"react": "^17"}}"#,
            ),
            file("pnpm-lock.yaml", pnpm),
        ]);
        assert_eq!(
            dep(manifest(&report, "package.json"), "react")
                .resolved
                .as_deref(),
            Some("18.2.0")
        );
        let web = manifest(&report, "packages/web/package.json");
        assert_eq!(dep(web, "react").resolved.as_deref(), Some("17.0.2"));
        assert_eq!(web.lockfile.as_deref(), Some("pnpm-lock.yaml"));
        assert_eq!(
            lockfile(&report, "pnpm-lock.yaml").duplicates[0].name,
            "react"
        );
    }

    #[test]
    fn req_13_when_npm_and_pnpm_lockfiles_share_a_folder_the_npm_one_is_used() {
        let report = report(vec![
            file("package.json", r#"{"dependencies": {"a": "*"}}"#),
            file(
                "package-lock.json",
                r#"{"lockfileVersion": 3, "packages": {"": {"dependencies": {"a": "*"}}, "node_modules/a": {"version": "1.0.0"}}}"#,
            ),
            file(
                "pnpm-lock.yaml",
                "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      a:\n        specifier: '*'\n        version: 2.0.0\n",
            ),
        ]);
        let m = manifest(&report, "package.json");
        assert_eq!(m.lockfile.as_deref(), Some("package-lock.json"));
        assert_eq!(dep(m, "a").resolved.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn req_13_a_cargo_lockfile_is_never_used_for_node_and_the_other_way_round() {
        let report = report(vec![
            file("package.json", r#"{"dependencies": {"a": "*"}}"#),
            file("Cargo.lock", CARGO_LOCK),
            file("Cargo.toml", "[package]\nname = \"app\"\n"),
            file(
                "package-lock.json",
                r#"{"lockfileVersion": 3, "packages": {}}"#,
            ),
        ]);
        assert_eq!(
            manifest(&report, "package.json").lockfile.as_deref(),
            Some("package-lock.json")
        );
        assert_eq!(
            manifest(&report, "Cargo.toml").lockfile.as_deref(),
            Some("Cargo.lock")
        );
    }

    #[test]
    fn req_13_python_manifests_keep_the_version_they_pin_and_have_no_lockfile() {
        let report = report(vec![
            file("requirements.txt", "flask==2.3.1\nrequests>=2\n"),
            file(
                "pyproject.toml",
                "[project]\nname = \"p\"\ndependencies = [\"numpy==1.0\"]\n",
            ),
        ]);
        let req = manifest(&report, "requirements.txt");
        assert_eq!(
            (req.ecosystem, req.lockfile.as_deref()),
            (Ecosystem::Python, None)
        );
        assert!(report.lockfiles.is_empty());
        assert_eq!(dep(req, "flask").resolved.as_deref(), Some("2.3.1"));
        assert_eq!(dep(req, "requests").resolved, None);
        assert_eq!(
            dep(manifest(&report, "pyproject.toml"), "numpy")
                .resolved
                .as_deref(),
            Some("1.0")
        );
        assert_eq!(report.summary.ecosystems[0].unpinned_without_lock, 1);
    }

    #[test]
    fn req_13_the_errors_are_kept_and_sorted_with_the_manifests() {
        let errors = vec![
            DepError {
                path: "z/package.json".into(),
                reason: DepErrorReason::Malformed,
                detail: None,
            },
            DepError {
                path: "a/Cargo.toml".into(),
                reason: DepErrorReason::TooLarge,
                detail: None,
            },
        ];
        let report = assemble(
            vec![file("Cargo.toml", "[package]\nname = \"x\"\n")],
            errors,
        );
        let paths: Vec<_> = report.errors.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["a/Cargo.toml", "z/package.json"]);
        assert_eq!(report.summary.errors, 2);
        assert_eq!(report.manifests.len(), 1);
    }

    #[test]
    fn req_13_a_manifest_whose_lockfile_failed_is_reported_without_a_lockfile() {
        let errors = vec![DepError {
            path: "package-lock.json".into(),
            reason: DepErrorReason::Malformed,
            detail: Some("line 1, column 1".into()),
        }];
        let report = assemble(
            vec![file("package.json", r#"{"dependencies": {"a": "^1"}}"#)],
            errors,
        );
        let m = manifest(&report, "package.json");
        assert_eq!((m.lockfile.as_deref(), m.declared.len()), (None, 1));
        assert_eq!(report.errors.len(), 1);
    }

    #[test]
    fn req_13_the_report_does_not_depend_on_the_order_of_the_files() {
        let mut files = workspace();
        files.push(file("requirements.txt", "flask==2.3.1\n"));
        files.push(file("package.json", r#"{"dependencies": {"a": "*"}}"#));
        files.push(file("package-lock.json", r#"{"lockfileVersion": 3, "packages": {"": {"dependencies": {"a": "*"}}, "node_modules/a": {"version": "1.0.0"}}}"#));
        let forward = assemble(files.clone(), Vec::new());
        files.reverse();
        assert_eq!(forward, assemble(files.clone(), Vec::new()));
        files.rotate_left(3);
        assert_eq!(forward, assemble(files, Vec::new()));
    }

    #[test]
    fn req_13_thousands_of_manifests_and_lockfiles_are_assembled_quickly() {
        let mut files = Vec::new();
        for i in 0..3_000 {
            files.push(file(
                &format!("crates/c{i}/Cargo.toml"),
                &format!("[package]\nname = \"c{i}\"\n[dependencies]\nserde = \"1\"\n"),
            ));
            files.push(file(&format!("crates/c{i}/Cargo.lock"), &format!("[[package]]\nname = \"c{i}\"\nversion = \"1.0.0\"\ndependencies = [\"serde\"]\n[[package]]\nname = \"serde\"\nversion = \"1.0.1\"\nsource = \"x\"\n")));
            files.push(file(
                &format!("web/w{i}/package.json"),
                r#"{"dependencies": {"a": "*"}}"#,
            ));
        }
        files.push(file("package-lock.json", r#"{"lockfileVersion": 3, "packages": {"": {}, "node_modules/a": {"version": "1.0.0"}}}"#));
        let started = std::time::Instant::now();
        let report = assemble(files, Vec::new());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(report.manifests.len(), 6_000);
    }

    #[test]
    fn req_13_a_file_whose_content_does_not_match_its_kind_is_ignored() {
        let lock_as_manifest = ParsedFile {
            path: "Cargo.toml".to_string(),
            kind: FileKind::CargoToml,
            parsed: parse(
                FileKind::CargoLock,
                "[[package]]\nname = \"x\"\nversion = \"1.0.0\"\n",
            )
            .unwrap(),
        };
        let manifest_as_lock = ParsedFile {
            path: "b/Cargo.lock".to_string(),
            kind: FileKind::CargoLock,
            parsed: parse(FileKind::CargoToml, "[package]\nname = \"x\"\n").unwrap(),
        };
        let report = report(vec![
            lock_as_manifest,
            manifest_as_lock,
            file("a/Cargo.toml", "[package]\nname = \"a\"\n"),
            file("b/Cargo.toml", "[package]\nname = \"b\"\n"),
        ]);
        // Ni la «Cargo.toml» que es un lockfile hace de manifiesto o de lockfile de `a`.
        assert_eq!(report.manifests.len(), 2);
        assert_eq!(manifest(&report, "a/Cargo.toml").lockfile, None);
        assert_eq!(manifest(&report, "b/Cargo.toml").lockfile, None);
    }

    #[test]
    fn req_13_a_gradle_build_uses_the_nearest_catalog_and_its_aliases_with_any_separator() {
        let catalog = "[versions]\nv = \"1.5\"\n[libraries]\nsome-lib = { module = \"g:a\", version.ref = \"v\" }\nother_lib = \"g:b:2.+\"\n";
        let nested = "[libraries]\nsome-lib = \"g:nested:9\"\n";
        let build = "dependencies {\n implementation(libs.some.lib)\n implementation(libs.other.lib)\n implementation(libs.missing)\n}\n";
        let report = report(vec![
            file("gradle/libs.versions.toml", catalog),
            file("app/build.gradle", build),
            file("tools/gradle/libs.versions.toml", nested),
            file("tools/x/build.gradle.kts", build),
        ]);
        assert_eq!(report.manifests.len(), 2, "el catálogo no es un manifiesto");
        let app = manifest(&report, "app/build.gradle");
        assert!(app.partial && app.lockfile.is_none());
        let mut names: Vec<_> = app.declared.iter().map(|d| d.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["g:a", "g:b"], "lo no resoluble se descarta");
        assert_eq!(dep(app, "g:a").resolved.as_deref(), Some("1.5"));
        assert_eq!(dep(app, "g:a").pin, Some(Pin::Exact));
        assert_eq!(dep(app, "g:b").pin, Some(Pin::Range));
        assert_eq!(dep(app, "g:b").resolved, None);
        let tools = manifest(&report, "tools/x/build.gradle.kts");
        assert_eq!(dep(tools, "g:nested").resolved.as_deref(), Some("9"));
    }

    #[test]
    fn req_13_a_swift_package_is_resolved_with_the_package_resolved_next_to_it() {
        let resolved =
            "{\"version\":2,\"pins\":[{\"identity\":\"vapor\",\"state\":{\"version\":\"4.1.0\"}}]}";
        let package = ".package(url: \"https://github.com/vapor/vapor\", from: \"4.0.0\")";
        let report = report(vec![
            file("app/Package.swift", package),
            file("app/Package.resolved", resolved),
            file("lib/Package.swift", package),
        ]);
        let app = manifest(&report, "app/Package.swift");
        assert!(app.partial);
        assert_eq!(app.lockfile.as_deref(), Some("app/Package.resolved"));
        assert_eq!(dep(app, "vapor").resolved.as_deref(), Some("4.1.0"));
        assert_eq!(manifest(&report, "lib/Package.swift").lockfile, None);
        assert_eq!(report.lockfiles.len(), 1);
        assert_eq!(report.lockfiles[0].ecosystem, Ecosystem::Swift);
    }

    #[test]
    fn req_13_a_catalog_beside_a_build_file_serves_only_its_own_folder() {
        let catalog = "[libraries]\nlib = \"g:a:1\"\n";
        let build = "dependencies { implementation(libs.lib) }\n";
        let report = report(vec![
            file("app/libs.versions.toml", catalog),
            file("app/build.gradle", build),
            file("other/build.gradle", build),
        ]);
        assert_eq!(
            dep(manifest(&report, "app/build.gradle"), "g:a").pin,
            Some(Pin::Exact)
        );
        assert!(manifest(&report, "other/build.gradle").declared.is_empty());
    }

    #[test]
    fn req_13_a_maven_group_that_starts_with_libs_is_a_coordinate_not_a_catalog_reference() {
        let report = report(vec![file(
            "build.gradle",
            "dependencies { implementation 'libs.acme:foo:1.0' }\n",
        )]);
        let build = manifest(&report, "build.gradle");
        assert_eq!(dep(build, "libs.acme:foo").resolved.as_deref(), Some("1.0"));
    }
}
