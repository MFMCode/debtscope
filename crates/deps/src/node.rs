//! `package.json` y `package-lock.json`.

use std::collections::{BTreeMap, BTreeSet};

use debtscope_core::{DepKind, Dependency};
use serde_json::{Map, Value};

use crate::pin::node_spec;
use crate::{
    LockedPackage, LockedProject, ParseError, ParsedLock, ParsedManifest, is_registry_version,
};

/// Formatos de `package-lock.json` que se conocen. Sin `lockfileVersion` es el 1.
const MAX_LOCK_VERSION: i64 = 3;

/// Secciones de dependencias de un `package.json`, en el orden del resultado.
const SECTIONS: [(&str, DepKind); 4] = [
    ("dependencies", DepKind::Runtime),
    ("devDependencies", DepKind::Dev),
    ("optionalDependencies", DepKind::Optional),
    ("peerDependencies", DepKind::Peer),
];

/// JSON sin el mensaje del error: solo dónde falló.
pub(crate) fn parse_json(text: &str) -> Result<Value, ParseError> {
    serde_json::from_str::<Value>(text).map_err(|error| ParseError {
        line: u32::try_from(error.line()).ok(),
        column: u32::try_from(error.column()).ok(),
        ..ParseError::malformed()
    })
}

fn object(value: &Value) -> Result<&Map<String, Value>, ParseError> {
    value.as_object().ok_or_else(ParseError::malformed)
}

pub fn parse_manifest(text: &str) -> Result<ParsedManifest, ParseError> {
    let root = parse_json(text)?;
    let root = object(&root)?;
    let package = root.get("name").and_then(Value::as_str).map(String::from);
    let mut declared = Vec::new();
    for (section, kind) in SECTIONS {
        let table = match root.get(section) {
            None | Some(Value::Null) => continue,
            Some(value) => object(value)?,
        };
        let mut found: Vec<Dependency> = table
            .iter()
            .filter_map(|(name, spec)| {
                let spec = node_spec(spec.as_str()?);
                Some(Dependency {
                    name: name.clone(),
                    requirement: spec.requirement,
                    kind,
                    source: spec.source,
                    pin: spec.pin,
                    resolved: None,
                })
            })
            .collect();
        found.sort_by(|a, b| a.name.cmp(&b.name));
        declared.extend(found);
    }
    Ok(ParsedManifest {
        package,
        declared,
        ..ParsedManifest::default()
    })
}

pub fn parse_lock(text: &str) -> Result<ParsedLock, ParseError> {
    let root = parse_json(text)?;
    let root = object(&root)?;
    let version = match root.get("lockfileVersion") {
        None => 1,
        Some(value) => match value.as_i64() {
            Some(version @ 1..=MAX_LOCK_VERSION) => version,
            Some(_) => return Err(ParseError::unsupported_version()),
            None => return Err(ParseError::malformed()),
        },
    };
    let packages = root.get("packages").map(object).transpose()?;
    let tree = root.get("dependencies").map(object).transpose()?;
    match (version, packages, tree) {
        (2.., Some(packages), _) => Ok(from_packages(packages)),
        (_, _, Some(tree)) => Ok(from_tree(tree)),
        _ => Ok(ParsedLock::default()),
    }
}

fn text<'a>(entry: &'a Map<String, Value>, field: &str) -> Option<&'a str> {
    entry.get(field).and_then(Value::as_str)
}

/// La versión de una entrada del lockfile, si es la de un paquete del registro: una URL,
/// una ruta o una referencia de Git podrían llevar credenciales.
fn version_of(entry: &Map<String, Value>) -> Option<&str> {
    text(entry, "version").filter(|version| is_registry_version(version))
}

/// Nombres de las dependencias que declara una entrada del lockfile.
fn declared_names(entry: &Map<String, Value>) -> BTreeSet<&str> {
    SECTIONS
        .iter()
        .filter_map(|(section, _)| entry.get(*section).and_then(Value::as_object))
        .flat_map(|table| table.keys().map(String::as_str))
        .collect()
}

/// Formatos 2 y 3: un mapa plano de rutas (`node_modules/a/node_modules/b`).
fn from_packages(map: &Map<String, Value>) -> ParsedLock {
    let mut packages: BTreeSet<(String, String)> = BTreeSet::new();
    let mut projects = BTreeMap::new();
    for (key, entry) in map {
        let Some(entry) = entry.as_object() else {
            continue;
        };
        let components: Vec<&str> = key.split('/').collect();
        match components.iter().rposition(|part| *part == "node_modules") {
            Some(at) => {
                if entry.get("link") == Some(&Value::Bool(true)) {
                    continue;
                }
                let name = components[at + 1..].join("/");
                if let (false, Some(version)) = (name.is_empty(), version_of(entry)) {
                    packages.insert((name, version.to_string()));
                }
            }
            None => {
                // La raíz (`""`) y los miembros de un *workspace*.
                let resolved = declared_names(entry)
                    .into_iter()
                    .filter_map(|name| {
                        resolve(map, key, name).map(|version| (name.to_string(), version))
                    })
                    .collect();
                projects.insert(
                    key.clone(),
                    LockedProject {
                        key: key.clone(),
                        resolved,
                    },
                );
            }
        }
    }
    ParsedLock {
        packages: to_packages(packages),
        projects: projects.into_values().collect(),
    }
}

/// Longitud máxima, en bytes, de la carpeta de un proyecto en un lockfile de npm.
const MAX_DIR: usize = 4096;

/// Versión instalada de `name` para el proyecto de la carpeta `dir`: la de su propio
/// `node_modules` o, si no está, la del más cercano por encima.
fn resolve(map: &Map<String, Value>, dir: &str, name: &str) -> Option<String> {
    // Una carpeta de miles de bytes no es un proyecto real y subirla segmento a segmento
    // costaría tiempo cuadrático.
    if dir.len() > MAX_DIR {
        return None;
    }
    let mut dir = dir;
    loop {
        let path = if dir.is_empty() {
            format!("node_modules/{name}")
        } else {
            format!("{dir}/node_modules/{name}")
        };
        if let Some(entry) = map.get(&path).and_then(Value::as_object) {
            let entry = if entry.get("link") == Some(&Value::Bool(true)) {
                text(entry, "resolved")
                    .and_then(|target| map.get(target))
                    .and_then(Value::as_object)?
            } else {
                entry
            };
            return version_of(entry).map(String::from);
        }
        if dir.is_empty() {
            return None;
        }
        dir = dir.rsplit_once('/').map_or("", |(parent, _)| parent);
    }
}

/// Formato 1: el árbol anidado `dependencies`, recorrido con una pila propia.
fn from_tree(tree: &Map<String, Value>) -> ParsedLock {
    let mut packages: BTreeSet<(String, String)> = BTreeSet::new();
    let mut direct = BTreeMap::new();
    let mut pending: Vec<(&Map<String, Value>, bool)> = vec![(tree, true)];
    while let Some((level, top)) = pending.pop() {
        for (name, entry) in level {
            let Some(entry) = entry.as_object() else {
                continue;
            };
            let Some(version) = version_of(entry) else {
                continue;
            };
            packages.insert((name.clone(), version.to_string()));
            if top {
                direct.insert(name.clone(), version.to_string());
            }
            if let Some(nested) = entry.get("dependencies").and_then(Value::as_object) {
                pending.push((nested, false));
            }
        }
    }
    ParsedLock {
        packages: to_packages(packages),
        projects: vec![LockedProject {
            key: String::new(),
            resolved: direct,
        }],
    }
}

fn to_packages(set: BTreeSet<(String, String)>) -> Vec<LockedPackage> {
    set.into_iter()
        .map(|(name, version)| LockedPackage { name, version })
        .collect()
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
    fn req_13_the_five_sections_of_a_package_json_are_read_with_their_kind() {
        let parsed = manifest(
            r#"{
  "name": "web",
  "version": "1.0.0",
  "scripts": { "postinstall": "touch pwned" },
  "dependencies": { "react": "^18.2.0", "left-pad": "1.3.0" },
  "devDependencies": { "jest": "~29.0.0" },
  "optionalDependencies": { "fsevents": "*" },
  "peerDependencies": { "react-dom": ">=17" }
}"#,
        );
        assert_eq!(parsed.package.as_deref(), Some("web"));
        let order: Vec<_> = parsed
            .declared
            .iter()
            .map(|d| (d.name.as_str(), d.kind))
            .collect();
        assert_eq!(
            order,
            [
                ("left-pad", DepKind::Runtime),
                ("react", DepKind::Runtime),
                ("jest", DepKind::Dev),
                ("fsevents", DepKind::Optional),
                ("react-dom", DepKind::Peer),
            ]
        );
        let react = find(&parsed.declared, "react", DepKind::Runtime);
        assert_eq!(
            (react.requirement.as_deref(), react.source, react.pin),
            (Some("^18.2.0"), DepSource::Registry, Some(Pin::Range))
        );
        assert_eq!(
            find(&parsed.declared, "left-pad", DepKind::Runtime).pin,
            Some(Pin::Exact)
        );
        assert_eq!(
            find(&parsed.declared, "fsevents", DepKind::Optional).pin,
            Some(Pin::Any)
        );
        assert!(parsed.inherited.is_empty() && parsed.workspace.is_empty());
    }

    #[test]
    fn req_13_a_package_json_without_dependencies_or_a_name_is_valid() {
        let parsed = manifest("{}");
        assert_eq!(parsed.package, None);
        assert!(parsed.declared.is_empty());
        let parsed = manifest(r#"{"dependencies": {}, "devDependencies": null, "name": 5}"#);
        assert!(parsed.declared.is_empty());
        assert_eq!(parsed.package, None);
    }

    #[test]
    fn req_13_a_dependency_with_a_value_that_is_not_text_is_ignored() {
        let parsed = manifest(r#"{"dependencies": {"a": 1, "b": null, "c": "1.0.0", "d": ["x"]}}"#);
        let names: Vec<_> = parsed.declared.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["c"]);
    }

    #[test]
    fn req_13_a_package_json_whose_sections_have_the_wrong_type_is_malformed() {
        assert_eq!(
            parse_manifest("[]").unwrap_err().reason,
            DepErrorReason::Malformed
        );
        assert_eq!(
            parse_manifest("5").unwrap_err().reason,
            DepErrorReason::Malformed
        );
        assert_eq!(
            parse_manifest(r#"{"dependencies": ["a"]}"#)
                .unwrap_err()
                .reason,
            DepErrorReason::Malformed
        );
    }

    #[test]
    fn req_13_a_package_json_that_is_not_json_is_malformed_with_its_position_and_no_text() {
        let canary = "ZXCVBNMASDFGHJKL";
        let text = format!("{{\n  \"name\": \"{canary}\",\n  oops\n}}");
        let error = parse_manifest(&text).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert_eq!(error.line, Some(3));
        assert!(error.column.is_some());
        assert!(!format!("{error:?}").contains(canary));
        assert_eq!(
            parse_manifest("").unwrap_err().reason,
            DepErrorReason::Malformed
        );
    }

    #[test]
    fn req_13_the_same_name_in_two_sections_is_reported_once_per_kind() {
        let parsed = manifest(
            r#"{"dependencies": {"a": "1.0.0"}, "devDependencies": {"a": "2.0.0"}, "optionalDependencies": {"a": "3.0.0"}}"#,
        );
        assert_eq!(parsed.declared.len(), 3);
        assert_eq!(
            find(&parsed.declared, "a", DepKind::Dev)
                .requirement
                .as_deref(),
            Some("2.0.0")
        );
    }

    #[test]
    fn req_13_local_git_and_url_requirements_have_their_own_source() {
        let parsed = manifest(
            r#"{"dependencies": {
  "a": "file:../a", "b": "link:../b", "c": "workspace:*", "d": "./d",
  "e": "git+https://user:SECRETTOKEN12@example.invalid/e.git#0123456789abcdef0123456789abcdef01234567",
  "f": "github:user/f#semver:^1.0.0",
  "g": "user/g",
  "h": "git+ssh://git@example.invalid/h.git#main",
  "i": "https://user:SECRETPASS12@example.invalid/i.tgz",
  "j": "npm:other@^2.0.0"
}}"#,
        );
        let get = |name: &str| find(&parsed.declared, name, DepKind::Runtime).clone();
        for name in ["a", "b", "c", "d"] {
            let dep = get(name);
            assert_eq!(
                (dep.source, dep.pin, dep.requirement),
                (DepSource::Path, None, None),
                "{name}"
            );
        }
        let e = get("e");
        assert_eq!(
            (e.source, e.pin, e.requirement.as_deref()),
            (
                DepSource::Git,
                Some(Pin::Exact),
                Some("ref:0123456789abcdef0123456789abcdef01234567")
            )
        );
        let f = get("f");
        assert_eq!(
            (f.source, f.pin, f.requirement.as_deref()),
            (DepSource::Git, Some(Pin::Range), Some("ref:semver:^1.0.0"))
        );
        let g = get("g");
        assert_eq!(
            (g.source, g.pin, g.requirement),
            (DepSource::Git, Some(Pin::Any), None)
        );
        let h = get("h");
        assert_eq!(
            (h.source, h.pin, h.requirement.as_deref()),
            (DepSource::Git, Some(Pin::Any), Some("ref:main"))
        );
        let i = get("i");
        assert_eq!(
            (i.source, i.pin, i.requirement),
            (DepSource::Registry, Some(Pin::Exact), None)
        );
        let j = get("j");
        assert_eq!(
            (j.source, j.pin, j.requirement.as_deref()),
            (
                DepSource::Registry,
                Some(Pin::Range),
                Some("npm:other@^2.0.0")
            )
        );
        // Ni las credenciales de una URL ni la URL misma llegan al resultado.
        let shown = format!("{parsed:?}");
        assert!(!shown.contains("SECRETTOKEN12") && !shown.contains("SECRETPASS12"));
        assert!(!shown.contains("example.invalid"));
    }

    fn lock(text: &str) -> ParsedLock {
        parse_lock(text).unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn listed(lock: &ParsedLock) -> Vec<(&str, &str)> {
        lock.packages
            .iter()
            .map(|p| (p.name.as_str(), p.version.as_str()))
            .collect()
    }

    const V3: &str = r#"{
  "name": "web", "version": "1.0.0", "lockfileVersion": 3, "requires": true,
  "packages": {
    "": { "name": "web", "dependencies": { "react": "^18.2.0", "@types/node": "^20" },
          "devDependencies": { "jest": "^29", "a": "*" }, "peerDependencies": {"missing": "1"} },
    "node_modules/react": { "version": "18.2.0", "resolved": "https://registry.invalid/react", "integrity": "sha512-x" },
    "node_modules/@types/node": { "version": "20.1.0" },
    "node_modules/jest": { "version": "29.0.0", "dev": true },
    "node_modules/a": { "version": "1.0.0" },
    "node_modules/jest/node_modules/a": { "version": "2.0.0" },
    "node_modules/jest/node_modules/@scope/deep": { "version": "0.0.1" },
    "node_modules/pkg-link": { "resolved": "packages/pkg", "link": true },
    "packages/pkg": { "name": "pkg", "version": "3.0.0", "dependencies": { "a": "^2", "react": "*" } },
    "packages/pkg/node_modules/a": { "version": "2.5.0" }
  }
}"#;

    #[test]
    fn req_13_a_version_3_lockfile_lists_its_packages_once_per_name_and_version() {
        let lock = lock(V3);
        assert_eq!(
            listed(&lock),
            [
                ("@scope/deep", "0.0.1"),
                ("@types/node", "20.1.0"),
                ("a", "1.0.0"),
                ("a", "2.0.0"),
                ("a", "2.5.0"),
                ("jest", "29.0.0"),
                ("react", "18.2.0"),
            ]
        );
    }

    #[test]
    fn req_13_the_root_project_is_resolved_with_the_hoisted_packages() {
        let lock = lock(V3);
        let root = lock.projects.iter().find(|p| p.key.is_empty()).unwrap();
        let resolved: Vec<_> = root
            .resolved
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .collect();
        // `missing` no está instalada: sin versión.
        assert_eq!(
            resolved,
            [
                ("@types/node", "20.1.0"),
                ("a", "1.0.0"),
                ("jest", "29.0.0"),
                ("react", "18.2.0")
            ]
        );
    }

    #[test]
    fn req_13_a_workspace_member_resolves_with_its_own_node_modules_before_the_root_ones() {
        let lock = lock(V3);
        let member = lock
            .projects
            .iter()
            .find(|p| p.key == "packages/pkg")
            .unwrap();
        // `a` está en `packages/pkg/node_modules` (2.5.0) y en la raíz (1.0.0).
        assert_eq!(member.resolved.get("a").map(String::as_str), Some("2.5.0"));
        assert_eq!(
            member.resolved.get("react").map(String::as_str),
            Some("18.2.0")
        );
        assert_eq!(lock.projects.len(), 2);
    }

    #[test]
    fn req_13_a_link_entry_is_not_a_package_but_resolves_to_its_member_version() {
        let lock = parse_lock(
            r#"{"lockfileVersion": 3, "packages": {
              "": {"dependencies": {"pkg-link": "*"}},
              "node_modules/pkg-link": {"resolved": "packages/pkg", "link": true},
              "packages/pkg": {"version": "3.0.0"}}}"#,
        )
        .unwrap();
        assert!(lock.packages.is_empty());
        let root = lock.projects.iter().find(|p| p.key.is_empty()).unwrap();
        assert_eq!(
            root.resolved.get("pkg-link").map(String::as_str),
            Some("3.0.0")
        );
    }

    #[test]
    fn req_13_a_version_2_lockfile_uses_its_packages_section_and_ignores_the_legacy_tree() {
        let lock = lock(
            r#"{"lockfileVersion": 2,
                "packages": {"": {"dependencies": {"a": "1"}}, "node_modules/a": {"version": "1.2.3"}},
                "dependencies": {"a": {"version": "9.9.9"}}}"#,
        );
        assert_eq!(listed(&lock), [("a", "1.2.3")]);
    }

    #[test]
    fn req_13_a_version_1_lockfile_is_read_from_its_nested_dependency_tree() {
        let lock = lock(
            r#"{"name": "old", "lockfileVersion": 1, "requires": true, "dependencies": {
                "a": {"version": "1.0.0", "dependencies": {"b": {"version": "2.0.0"}, "c": {"version": "3.0.0"}}},
                "b": {"version": "1.5.0"},
                "@s/p": {"version": "0.1.0", "dev": true},
                "local": {"version": "file:../local"}
            }}"#,
        );
        assert_eq!(
            listed(&lock),
            [
                ("@s/p", "0.1.0"),
                ("a", "1.0.0"),
                ("b", "1.5.0"),
                ("b", "2.0.0"),
                ("c", "3.0.0"),
            ]
        );
        assert_eq!(lock.projects.len(), 1);
        let root = &lock.projects[0];
        assert_eq!(root.key, "");
        // Solo los del primer nivel: los anidados no son directos.
        let names: Vec<_> = root.resolved.keys().map(String::as_str).collect();
        assert_eq!(names, ["@s/p", "a", "b"]);
        assert_eq!(root.resolved["b"], "1.5.0");
    }

    #[test]
    fn req_13_versions_that_are_urls_or_paths_are_neither_packages_nor_resolutions() {
        let v1 = lock(
            r#"{"lockfileVersion": 1, "dependencies": {
                "g": {"version": "git+https://user:SECRETTOKEN12@example.invalid/g.git#abc"},
                "f": {"version": "file:../f"},
                "ok": {"version": "1.0.0"}}}"#,
        );
        assert_eq!(listed(&v1), [("ok", "1.0.0")]);
        assert_eq!(v1.projects[0].resolved.len(), 1);
        let v3 = lock(
            r#"{"lockfileVersion": 3, "packages": {
                "": {"dependencies": {"g": "*", "ok": "*"}},
                "node_modules/g": {"version": "https://user:SECRETTOKEN12@example.invalid/g.tgz"},
                "node_modules/ok": {"version": "1.0.0"}}}"#,
        );
        assert_eq!(listed(&v3), [("ok", "1.0.0")]);
        let root = &v3.projects[0];
        assert_eq!(
            root.resolved.keys().map(String::as_str).collect::<Vec<_>>(),
            ["ok"]
        );
        assert!(!format!("{v1:?}{v3:?}").contains("SECRETTOKEN12"));
    }

    #[test]
    fn req_13_a_lockfile_without_version_number_is_read_as_the_oldest_format() {
        let lock = lock(r#"{"dependencies": {"a": {"version": "1.0.0"}}}"#);
        assert_eq!(listed(&lock), [("a", "1.0.0")]);
    }

    #[test]
    fn req_13_an_unknown_lockfile_version_is_unsupported() {
        for version in ["0", "4", "99"] {
            let error = parse_lock(&format!(
                r#"{{"lockfileVersion": {version}, "packages": {{}}}}"#
            ))
            .unwrap_err();
            assert_eq!(
                error.reason,
                DepErrorReason::UnsupportedVersion,
                "{version}"
            );
        }
        for version in ["1", "2", "3"] {
            assert!(
                parse_lock(&format!(r#"{{"lockfileVersion": {version}}}"#)).is_ok(),
                "{version}"
            );
        }
        assert_eq!(
            parse_lock(r#"{"lockfileVersion": "3"}"#)
                .unwrap_err()
                .reason,
            DepErrorReason::Malformed
        );
    }

    #[test]
    fn req_13_entries_without_a_version_are_not_packages() {
        let lock = lock(
            r#"{"lockfileVersion": 3, "packages": {"": {}, "node_modules/a": {}, "node_modules/b": {"version": 5},
               "node_modules/c": {"version": "1.0.0"}}}"#,
        );
        assert_eq!(listed(&lock), [("c", "1.0.0")]);
    }

    #[test]
    fn req_13_a_broken_lockfile_is_malformed_with_no_text() {
        let canary = "QWERTYUIOPASDFGH";
        let error = parse_lock(&format!("{{\"packages\": {{\"x\": \"{canary}\" ")).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert!(!format!("{error:?}").contains(canary));
        assert_eq!(
            parse_lock("[]").unwrap_err().reason,
            DepErrorReason::Malformed
        );
        assert_eq!(
            parse_lock(r#"{"packages": []}"#).unwrap_err().reason,
            DepErrorReason::Malformed
        );
        assert_eq!(
            parse_lock(r#"{"dependencies": 3}"#).unwrap_err().reason,
            DepErrorReason::Malformed
        );
    }

    #[test]
    fn req_13_extreme_nesting_is_malformed_and_does_not_overflow_the_stack() {
        let deep = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
        assert_eq!(
            parse_manifest(&deep).unwrap_err().reason,
            DepErrorReason::Malformed
        );
        assert_eq!(
            parse_lock(&deep).unwrap_err().reason,
            DepErrorReason::Malformed
        );
        let nested = format!(
            r#"{{"lockfileVersion": 1, "dependencies": {}{}}}"#,
            r#"{"a": {"version": "1.0.0", "dependencies": "#.repeat(5_000),
            "{}}".repeat(5_000)
        );
        // Dentro del límite de profundidad de JSON o fuera de él: nunca entra en pánico.
        let _ = parse_lock(&nested);
    }

    proptest::proptest! {
        #[test]
        fn req_13_the_node_readers_never_panic_on_arbitrary_text(text in "\\PC{0,300}") {
            let _ = parse_manifest(&text);
            let _ = parse_lock(&text);
        }

        #[test]
        fn req_13_the_node_readers_never_panic_on_text_that_looks_like_json(
            text in "([\\[\\]{}:,\" a-z0-9._/@\\-]|true|false|null|node_modules|version|packages|dependencies|link){0,200}",
        ) {
            let _ = parse_manifest(&text);
            let _ = parse_lock(&text);
        }
    }

    #[test]
    fn req_13_a_workspace_folder_of_thousands_of_segments_is_read_in_linear_time() {
        let folder = "a/".repeat(1_000_000);
        let lock = format!(
            "{{\"lockfileVersion\":3,\"packages\":{{\"\":{{}},\"{folder}x\":{{\"dependencies\":{{\"d\":\"1\"}}}}}}}}"
        );
        let started = std::time::Instant::now();
        assert!(parse_lock(&lock).is_ok());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn req_13_a_project_folder_of_exactly_the_limit_is_resolved_and_one_byte_more_is_not() {
        let resolved = |length: usize| {
            let dir = "d".repeat(length);
            let lock = format!(
                "{{\"lockfileVersion\":3,\"packages\":{{\"\":{{}},\"node_modules/x\":{{\"version\":\"1.2.3\"}},\"{dir}\":{{\"dependencies\":{{\"x\":\"1\"}}}}}}}}"
            );
            let parsed = parse_lock(&lock).unwrap();
            parsed
                .projects
                .iter()
                .find(|project| project.key == dir)
                .and_then(|project| project.resolved.get("x").cloned())
        };
        assert_eq!(resolved(MAX_DIR).as_deref(), Some("1.2.3"));
        assert_eq!(resolved(MAX_DIR + 1), None);
    }
}
