//! `Cargo.toml` y `Cargo.lock`.

use std::collections::{BTreeMap, HashSet};

use debtscope_core::{DepKind, DepSource, Dependency, Pin};
use toml::{Table, Value};

use crate::location::line_column;
use crate::pin::cargo_requirement;
use crate::{LockedPackage, LockedProject, ParseError, ParsedLock, ParsedManifest};

/// Versiones de `Cargo.lock` que se conocen. Sin `version` es el formato 1.
const MAX_LOCK_VERSION: i64 = 4;

/// Error de `toml` sin su mensaje: cita la línea del archivo, que podría contener un
/// secreto. Solo se conserva dónde falló.
fn toml_error(text: &str, error: &toml::de::Error) -> ParseError {
    let (line, column) = match error.span() {
        Some(span) => {
            let (line, column) = line_column(text, span.start);
            (Some(line), Some(column))
        }
        None => (None, None),
    };
    ParseError {
        line,
        column,
        ..ParseError::malformed()
    }
}

pub(crate) fn parse_table(text: &str) -> Result<Table, ParseError> {
    toml::from_str::<Table>(text).map_err(|error| toml_error(text, &error))
}

/// Secciones de dependencias, en el orden del resultado.
const SECTIONS: [(&[&str], DepKind); 3] = [
    (&["dependencies"], DepKind::Runtime),
    (&["dev-dependencies", "dev_dependencies"], DepKind::Dev),
    (
        &["build-dependencies", "build_dependencies"],
        DepKind::Build,
    ),
];

pub fn parse_manifest(text: &str) -> Result<ParsedManifest, ParseError> {
    let root = parse_table(text)?;
    let package = root
        .get("package")
        .and_then(Value::as_table)
        .and_then(|package| package.get("name"))
        .and_then(Value::as_str)
        .map(String::from);

    let mut found: Vec<(usize, Entry)> = Vec::new();
    for (rank, (names, kind)) in SECTIONS.iter().enumerate() {
        let mut tables: Vec<&Value> = names.iter().filter_map(|name| root.get(*name)).collect();
        if let Some(targets) = root.get("target").and_then(Value::as_table) {
            for target in targets.values().filter_map(Value::as_table) {
                tables.extend(names.iter().filter_map(|name| target.get(*name)));
            }
        }
        for table in tables {
            let table = table.as_table().ok_or_else(ParseError::malformed)?;
            for (key, value) in table {
                if let Some(entry) = entry(key, value, *kind) {
                    found.push((rank, entry));
                }
            }
        }
    }
    // Por sección y nombre; la primera aparición de (nombre, tipo) gana.
    found.sort_by(|(a_rank, a), (b_rank, b)| {
        a_rank
            .cmp(b_rank)
            .then_with(|| a.dependency.name.cmp(&b.dependency.name))
    });
    let mut declared: Vec<Dependency> = Vec::new();
    let mut inherited = Vec::new();
    let mut seen: HashSet<(DepKind, String)> = HashSet::new();
    for (_, entry) in found {
        if !seen.insert((entry.dependency.kind, entry.dependency.name.clone())) {
            continue;
        }
        if entry.inherits {
            inherited.push(declared.len());
        }
        declared.push(entry.dependency);
    }

    let mut workspace = BTreeMap::new();
    if let Some(table) = root
        .get("workspace")
        .and_then(Value::as_table)
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(Value::as_table)
    {
        for (key, value) in table {
            if let Some(entry) = entry(key, value, DepKind::Runtime) {
                workspace.insert(key.clone(), entry.dependency);
            }
        }
    }
    Ok(ParsedManifest {
        package,
        declared,
        inherited,
        workspace,
        catalog: Vec::new(),
    })
}

struct Entry {
    dependency: Dependency,
    /// El requisito se hereda del `workspace.dependencies` de un ancestro.
    inherits: bool,
}

/// Una dependencia declarada, o `None` si no es una (sin versión, ruta ni git).
fn entry(key: &str, value: &Value, kind: DepKind) -> Option<Entry> {
    let registry = |requirement: &str, name: &str, kind: DepKind| Dependency {
        name: name.to_string(),
        requirement: Some(requirement.to_string()),
        kind,
        source: DepSource::Registry,
        pin: Some(cargo_requirement(requirement)),
        resolved: None,
    };
    let table = match value {
        Value::String(requirement) => {
            return Some(Entry {
                dependency: registry(requirement, key, kind),
                inherits: false,
            });
        }
        Value::Table(table) => table,
        _ => return None,
    };
    let name = table.get("package").and_then(Value::as_str).unwrap_or(key);
    let kind = if kind == DepKind::Runtime && table.get("optional") == Some(&Value::Boolean(true)) {
        DepKind::Optional
    } else {
        kind
    };
    if table.get("workspace") == Some(&Value::Boolean(true)) {
        return Some(Entry {
            dependency: Dependency {
                name: key.to_string(),
                requirement: None,
                kind,
                source: DepSource::Registry,
                pin: None,
                resolved: None,
            },
            inherits: true,
        });
    }
    let text = |field: &str| table.get(field).and_then(Value::as_str);
    let dependency = if table.contains_key("path") {
        Dependency {
            name: name.to_string(),
            requirement: None,
            kind,
            source: DepSource::Path,
            pin: None,
            resolved: None,
        }
    } else if table.contains_key("git") {
        // La URL puede llevar credenciales: solo se conserva a qué punto apunta.
        let (requirement, pin) = if let Some(rev) = text("rev") {
            (Some(format!("rev:{rev}")), Pin::Exact)
        } else if let Some(tag) = text("tag") {
            (Some(format!("tag:{tag}")), Pin::Exact)
        } else if let Some(branch) = text("branch") {
            (Some(format!("branch:{branch}")), Pin::Any)
        } else {
            (None, Pin::Any)
        };
        Dependency {
            name: name.to_string(),
            requirement,
            kind,
            source: DepSource::Git,
            pin: Some(pin),
            resolved: None,
        }
    } else {
        registry(text("version")?, name, kind)
    };
    Some(Entry {
        dependency,
        inherits: false,
    })
}

pub fn parse_lock(text: &str) -> Result<ParsedLock, ParseError> {
    let root = parse_table(text)?;
    if let Some(version) = root.get("version") {
        match version.as_integer() {
            Some(1..=MAX_LOCK_VERSION) => {}
            Some(_) => return Err(ParseError::unsupported_version()),
            None => return Err(ParseError::malformed()),
        }
    }
    let Some(entries) = root.get("package") else {
        return Ok(ParsedLock::default());
    };
    let entries = entries.as_array().ok_or_else(ParseError::malformed)?;

    struct Raw<'a> {
        name: &'a str,
        version: &'a str,
        local: bool,
        dependencies: Vec<&'a str>,
    }
    let mut raw: Vec<Raw> = Vec::with_capacity(entries.len());
    for entry in entries {
        let table = entry.as_table().ok_or_else(ParseError::malformed)?;
        let field = |name: &str| {
            table
                .get(name)
                .and_then(Value::as_str)
                .ok_or_else(ParseError::malformed)
        };
        let dependencies = match table.get("dependencies") {
            None => Vec::new(),
            Some(list) => list
                .as_array()
                .ok_or_else(ParseError::malformed)?
                .iter()
                .map(|item| item.as_str().ok_or_else(ParseError::malformed))
                .collect::<Result<_, _>>()?,
        };
        raw.push(Raw {
            name: field("name")?,
            version: field("version")?,
            local: !table.contains_key("source"),
            dependencies,
        });
    }

    let mut versions: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for package in &raw {
        versions
            .entry(package.name)
            .or_default()
            .push(package.version);
    }
    let projects = raw
        .iter()
        .filter(|package| package.local)
        .map(|package| {
            let mut wanted: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            for dependency in &package.dependencies {
                // «nombre», «nombre versión» o «nombre versión (origen)».
                let mut parts = dependency.split_whitespace();
                let Some(name) = parts.next() else { continue };
                let version = parts.next().or_else(|| match versions.get(name) {
                    Some(all) if all.len() == 1 => all.first().copied(),
                    _ => None,
                });
                if let Some(version) = version {
                    wanted.entry(name).or_default().push(version);
                }
            }
            let resolved = wanted
                .into_iter()
                .filter_map(|(name, mut found)| {
                    found.sort_unstable();
                    found.dedup();
                    match found.as_slice() {
                        [only] => Some((name.to_string(), (*only).to_string())),
                        _ => None,
                    }
                })
                .collect();
            LockedProject {
                key: package.name.to_string(),
                resolved,
            }
        })
        .collect();
    let packages = raw
        .iter()
        .map(|package| LockedPackage {
            name: package.name.to_string(),
            version: package.version.to_string(),
        })
        .collect();
    Ok(ParsedLock { packages, projects })
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::{DepErrorReason, DepKind, DepSource, Dependency, Pin};

    fn manifest(text: &str) -> ParsedManifest {
        parse_manifest(text).unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn find<'a>(declared: &'a [Dependency], name: &str, kind: DepKind) -> &'a Dependency {
        declared
            .iter()
            .find(|d| d.name == name && d.kind == kind)
            .unwrap_or_else(|| panic!("falta {name} {kind:?} en {declared:?}"))
    }

    #[test]
    fn req_13_the_sections_of_the_spec_example_are_read_with_their_kind_source_and_pin() {
        let parsed = manifest(
            r#"
[package]
name = "app"
version = "0.1.0"

[dependencies]
serde = "1"
rand = { version = "=0.8.5" }
local = { path = "../local" }

[dev-dependencies]
tempfile = "3"
"#,
        );
        assert_eq!(parsed.package.as_deref(), Some("app"));
        assert_eq!(parsed.declared.len(), 4);
        let serde = find(&parsed.declared, "serde", DepKind::Runtime);
        assert_eq!(
            (
                serde.requirement.as_deref(),
                serde.source,
                serde.pin,
                &serde.resolved
            ),
            (Some("1"), DepSource::Registry, Some(Pin::Range), &None)
        );
        let rand = find(&parsed.declared, "rand", DepKind::Runtime);
        assert_eq!(
            (rand.requirement.as_deref(), rand.pin),
            (Some("=0.8.5"), Some(Pin::Exact))
        );
        let local = find(&parsed.declared, "local", DepKind::Runtime);
        assert_eq!(
            (local.source, local.pin, local.requirement.as_deref()),
            (DepSource::Path, None, None)
        );
        let tempfile = find(&parsed.declared, "tempfile", DepKind::Dev);
        assert_eq!(tempfile.pin, Some(Pin::Range));
        assert!(parsed.inherited.is_empty());
        assert!(parsed.workspace.is_empty());
    }

    #[test]
    fn req_13_build_dependencies_target_tables_and_underscored_names_are_read() {
        let parsed = manifest(
            r#"
[build-dependencies]
cc = "1"

[dev_dependencies]
proptest = "1"

[target.'cfg(windows)'.dependencies]
winapi = "0.3"

[target.'cfg(unix)'.dev-dependencies]
nix = "0.27"

[target.'cfg(unix)'.build_dependencies]
pkg-config = "0.3"
"#,
        );
        let kinds: Vec<_> = parsed
            .declared
            .iter()
            .map(|d| (d.name.as_str(), d.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("winapi", DepKind::Runtime),
                ("nix", DepKind::Dev),
                ("proptest", DepKind::Dev),
                ("cc", DepKind::Build),
                ("pkg-config", DepKind::Build),
            ]
        );
    }

    #[test]
    fn req_13_a_renamed_dependency_is_reported_with_its_real_name() {
        let parsed =
            manifest("[dependencies]\nold = { package = \"real-name\", version = \"2\" }\n");
        assert_eq!(parsed.declared[0].name, "real-name");
    }

    #[test]
    fn req_13_an_optional_runtime_dependency_is_optional_and_a_dev_one_keeps_its_kind() {
        let parsed = manifest(
            "[dependencies]\nfeat = { version = \"1\", optional = true }\nplain = { version = \"1\", optional = false }\n\
             [dev-dependencies]\nd = { version = \"1\", optional = true }\n",
        );
        assert_eq!(
            find(&parsed.declared, "feat", DepKind::Optional).pin,
            Some(Pin::Range)
        );
        assert_eq!(
            find(&parsed.declared, "plain", DepKind::Runtime).pin,
            Some(Pin::Range)
        );
        assert_eq!(
            find(&parsed.declared, "d", DepKind::Dev).pin,
            Some(Pin::Range)
        );
    }

    #[test]
    fn req_13_git_dependencies_are_exact_with_a_rev_or_tag_and_any_otherwise() {
        let parsed = manifest(
            r#"
[dependencies]
by-rev = { git = "https://example.invalid/a", rev = "abc1234" }
by-tag = { git = "https://example.invalid/b", tag = "v1.0" }
by-branch = { git = "https://example.invalid/c", branch = "main" }
bare = { git = "https://example.invalid/d" }
"#,
        );
        let check = |name: &str, requirement: Option<&str>, pin: Pin| {
            let dep = find(&parsed.declared, name, DepKind::Runtime);
            assert_eq!(dep.source, DepSource::Git, "{name}");
            assert_eq!(dep.requirement.as_deref(), requirement, "{name}");
            assert_eq!(dep.pin, Some(pin), "{name}");
        };
        check("by-rev", Some("rev:abc1234"), Pin::Exact);
        check("by-tag", Some("tag:v1.0"), Pin::Exact);
        check("by-branch", Some("branch:main"), Pin::Any);
        check("bare", None, Pin::Any);
    }

    #[test]
    fn req_13_the_url_of_a_git_dependency_never_reaches_the_result() {
        // Una URL puede llevar credenciales: no se copia a ningún campo.
        let parsed = manifest(
            "[dependencies]\nprivate = { git = \"https://user:hunter2hunter2@example.invalid/a\", rev = \"abc\" }\n",
        );
        assert!(!format!("{parsed:?}").contains("hunter2"));
    }

    #[test]
    fn req_13_a_path_dependency_with_a_version_is_still_local() {
        let parsed = manifest("[dependencies]\nboth = { path = \"../both\", version = \"1\" }\n");
        let dep = &parsed.declared[0];
        assert_eq!((dep.source, dep.pin), (DepSource::Path, None));
    }

    #[test]
    fn req_13_workspace_dependencies_and_inheriting_members_are_recorded() {
        let root = manifest(
            r#"
[workspace]
members = ["a"]

[workspace.dependencies]
serde = "1"
rand = { version = "=0.8.5" }
local = { path = "crates/local" }
"#,
        );
        assert_eq!(root.package, None);
        assert!(root.declared.is_empty());
        assert_eq!(root.workspace.len(), 3);
        assert_eq!(root.workspace["serde"].pin, Some(Pin::Range));
        assert_eq!(root.workspace["rand"].pin, Some(Pin::Exact));
        assert_eq!(root.workspace["local"].source, DepSource::Path);

        let member = manifest(
            "[package]\nname = \"a\"\n[dependencies]\nserde = { workspace = true }\nown = \"2\"\n\
             [dev-dependencies]\nrand = { workspace = true }\n",
        );
        let names: Vec<_> = member.declared.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["own", "serde", "rand"]);
        assert_eq!(member.inherited, [1, 2]);
        // El requisito y el `pin` los pone el ensamblado con el del *workspace*.
        assert_eq!(member.declared[1].requirement, None);
        assert_eq!(member.declared[1].pin, None);
        assert_eq!(member.declared[2].kind, DepKind::Dev);
    }

    #[test]
    fn req_13_the_same_dependency_with_the_same_kind_is_reported_once() {
        let parsed = manifest(
            "[dependencies]\na = \"1\"\n[target.'cfg(unix)'.dependencies]\na = \"2\"\n[dev-dependencies]\na = \"3\"\n",
        );
        assert_eq!(parsed.declared.len(), 2);
        assert_eq!(
            find(&parsed.declared, "a", DepKind::Runtime)
                .requirement
                .as_deref(),
            Some("1")
        );
        assert_eq!(
            find(&parsed.declared, "a", DepKind::Dev)
                .requirement
                .as_deref(),
            Some("3")
        );
    }

    #[test]
    fn req_13_an_entry_without_version_path_or_git_is_not_a_dependency() {
        let parsed = manifest(
            "[dependencies]\nfeatures-only = { features = [\"x\"] }\nweird = 5\nok = \"1\"\n",
        );
        let names: Vec<_> = parsed.declared.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["ok"]);
    }

    #[test]
    fn req_13_a_manifest_without_dependencies_is_valid() {
        let parsed = manifest("[package]\nname = \"empty\"\n");
        assert_eq!(parsed.package.as_deref(), Some("empty"));
        assert!(parsed.declared.is_empty());
        assert_eq!(manifest("").package, None);
    }

    #[test]
    fn req_13_a_truncated_manifest_is_malformed_with_its_position_and_no_text() {
        let canary = "ZXCVBNMASDFGHJKL";
        let text = format!("[package]\nname = \"{canary}\nversion = \"1\"\n");
        let error = parse_manifest(&text).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert!(matches!(error.line, Some(line) if line >= 2), "{error:?}");
        assert!(error.column.is_some());
        assert!(!format!("{error:?}").contains(canary));
        assert!(!format!("{:?}", error.into_dep_error("Cargo.toml")).contains(canary));
    }

    #[test]
    fn req_13_a_manifest_whose_tables_have_the_wrong_type_is_malformed_without_a_position() {
        let error = parse_manifest("dependencies = 5\n").unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        let error = parse_manifest("[dependencies]\n").map(|m| m.declared.len());
        assert_eq!(error, Ok(0));
    }

    const LOCK: &str = r#"
# Generado
version = 4

[[package]]
name = "app"
version = "0.1.0"
dependencies = [
 "serde",
 "syn 1.0.109",
 "twice 1.0.0",
 "twice 2.0.0 (registry+https://github.com/rust-lang/crates.io-index)",
 "missing",
]

[[package]]
name = "serde"
version = "1.0.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "00"

[[package]]
name = "syn"
version = "1.0.109"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "syn"
version = "2.0.50"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "twice"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "twice"
version = "2.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;

    #[test]
    fn req_13_every_package_of_the_lockfile_is_listed() {
        let lock = parse_lock(LOCK).unwrap();
        let listed: Vec<_> = lock
            .packages
            .iter()
            .map(|p| (p.name.as_str(), p.version.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                ("app", "0.1.0"),
                ("serde", "1.0.1"),
                ("syn", "1.0.109"),
                ("syn", "2.0.50"),
                ("twice", "1.0.0"),
                ("twice", "2.0.0"),
            ]
        );
    }

    #[test]
    fn req_13_the_dependencies_of_a_member_are_resolved_by_version_or_when_unique() {
        let lock = parse_lock(LOCK).unwrap();
        // Solo los paquetes sin `source` son proyectos (miembros o rutas locales).
        assert_eq!(lock.projects.len(), 1);
        let app = &lock.projects[0];
        assert_eq!(app.key, "app");
        // `serde` (sin versión) es única; `syn 1.0.109` trae su versión; `twice` aparece
        // con dos versiones: ambigua, no se resuelve; `missing` no está en el lockfile.
        assert_eq!(app.resolved.get("serde").map(String::as_str), Some("1.0.1"));
        assert_eq!(app.resolved.get("syn").map(String::as_str), Some("1.0.109"));
        assert!(!app.resolved.contains_key("twice"));
        assert!(!app.resolved.contains_key("missing"));
    }

    #[test]
    fn req_13_a_bare_dependency_with_several_versions_in_the_lockfile_is_not_resolved() {
        let lock = parse_lock(
            "version = 3\n[[package]]\nname = \"app\"\nversion = \"1.0.0\"\ndependencies = [\"syn\"]\n\
             [[package]]\nname = \"syn\"\nversion = \"1.0.0\"\n[[package]]\nname = \"syn\"\nversion = \"2.0.0\"\n",
        )
        .unwrap();
        assert!(lock.projects[0].resolved.is_empty());
    }

    #[test]
    fn req_13_an_old_lockfile_without_a_version_and_an_empty_one_are_valid() {
        let old = parse_lock("[[package]]\nname = \"a\"\nversion = \"1.0.0\"\n\n[metadata]\n\"checksum a 1.0.0\" = \"00\"\n")
            .unwrap();
        assert_eq!(old.packages.len(), 1);
        assert!(parse_lock("").unwrap().packages.is_empty());
    }

    #[test]
    fn req_13_a_lockfile_version_from_the_future_is_unsupported() {
        let error = parse_lock("version = 5\n").unwrap_err();
        assert_eq!(error.reason, DepErrorReason::UnsupportedVersion);
        assert_eq!(parse_lock("version = 1\n").map(|l| l.packages.len()), Ok(0));
        assert_eq!(parse_lock("version = 4\n").map(|l| l.packages.len()), Ok(0));
        assert_eq!(
            parse_lock("version = 0\n").unwrap_err().reason,
            DepErrorReason::UnsupportedVersion
        );
    }

    #[test]
    fn req_13_a_broken_lockfile_is_malformed_without_text() {
        let canary = "QWERTYUIOPASDFGH";
        let error =
            parse_lock(&format!("version = 4\n[[package]]\nname = \"{canary}\n")).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert!(!format!("{error:?}").contains(canary));
        // Un paquete sin versión o con tipos equivocados también.
        assert_eq!(
            parse_lock("[[package]]\nname = \"a\"\n")
                .unwrap_err()
                .reason,
            DepErrorReason::Malformed
        );
        assert_eq!(
            parse_lock("package = 5\n").unwrap_err().reason,
            DepErrorReason::Malformed
        );
    }

    proptest::proptest! {
        #[test]
        fn req_13_the_cargo_readers_never_panic_on_arbitrary_text(text in "\\PC{0,300}") {
            let _ = parse_manifest(&text);
            let _ = parse_lock(&text);
        }

        #[test]
        fn req_13_the_cargo_readers_never_panic_on_text_that_looks_like_toml(
            text in "([\\[\\]a-z0-9_.\"'= \\-,{}\\n#]|true|false){0,200}",
        ) {
            let _ = parse_manifest(&text);
            let _ = parse_lock(&text);
        }
    }
}
