//! `pnpm-lock.yaml` (formatos 6.x y 9.0).

use std::collections::{BTreeMap, BTreeSet};

use saphyr::{LoadableYamlNode, Yaml};

use crate::{LockedPackage, LockedProject, ParseError, ParsedLock, is_registry_version};

/// Secciones de dependencias de un proyecto.
const SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

/// Carga el primer documento. `saphyr` limita la recursión y los alias; un error
/// conserva solo su posición, porque su mensaje podría citar el archivo.
fn load(text: &str) -> Result<Yaml<'_>, ParseError> {
    let documents = Yaml::load_from_str(text).map_err(|error| ParseError {
        line: u32::try_from(error.marker().line()).ok(),
        column: u32::try_from(error.marker().col().saturating_add(1)).ok(),
        ..ParseError::malformed()
    })?;
    documents
        .into_iter()
        .next()
        .ok_or_else(ParseError::malformed)
}

/// El formato del lockfile: 6.x o 9.x, escrito como cadena, entero o decimal.
fn check_version(value: &Yaml<'_>) -> Result<(), ParseError> {
    let text = if let Some(text) = value.as_str() {
        text.to_string()
    } else if let Some(integer) = value.as_integer() {
        integer.to_string()
    } else if let Some(float) = value.as_floating_point() {
        float.to_string()
    } else {
        return Err(ParseError::malformed());
    };
    let (major, minor) = match text.split_once('.') {
        Some((major, minor)) => (major, Some(minor)),
        None => (text.as_str(), None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if matches!(major, "6" | "9") && minor.is_none_or(digits) {
        Ok(())
    } else {
        Err(ParseError::unsupported_version())
    }
}

pub fn parse_lock(text: &str) -> Result<ParsedLock, ParseError> {
    let root = load(text)?;
    if root.as_mapping().is_none() {
        return Err(ParseError::malformed());
    }
    check_version(
        root.as_mapping_get("lockfileVersion")
            .ok_or_else(ParseError::malformed)?,
    )?;

    let mut projects = BTreeMap::new();
    match root.as_mapping_get("importers") {
        Some(importers) => {
            let importers = importers.as_mapping().ok_or_else(ParseError::malformed)?;
            for (path, importer) in importers {
                let path = path.as_str().ok_or_else(ParseError::malformed)?;
                if importer.as_mapping().is_none() {
                    return Err(ParseError::malformed());
                }
                let key = if path == "." { "" } else { path };
                projects.insert(
                    key.to_string(),
                    LockedProject {
                        key: key.to_string(),
                        resolved: resolved(importer),
                    },
                );
            }
        }
        // Un solo proyecto: sus dependencias están en la raíz del archivo.
        None => {
            projects.insert(
                String::new(),
                LockedProject {
                    key: String::new(),
                    resolved: resolved(&root),
                },
            );
        }
    }

    let mut packages: BTreeSet<(String, String)> = BTreeSet::new();
    if let Some(section) = root.as_mapping_get("packages") {
        for key in section
            .as_mapping()
            .ok_or_else(ParseError::malformed)?
            .keys()
        {
            if let Some(package) = key.as_str().and_then(package_from_key) {
                packages.insert(package);
            }
        }
    }
    Ok(ParsedLock {
        packages: packages
            .into_iter()
            .map(|(name, version)| LockedPackage { name, version })
            .collect(),
        projects: projects.into_values().collect(),
    })
}

/// Las versiones que fija un proyecto a sus dependencias directas.
fn resolved(project: &Yaml<'_>) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for section in SECTIONS {
        let Some(table) = project.as_mapping_get(section).and_then(Yaml::as_mapping) else {
            continue;
        };
        for (name, entry) in table {
            let version = entry
                .as_mapping_get("version")
                .and_then(Yaml::as_str)
                .or_else(|| entry.as_str());
            if let (Some(name), Some(version)) = (name.as_str(), version)
                && let Some(version) = clean_version(version)
            {
                found.insert(name.to_string(), version.to_string());
            }
        }
    }
    found
}

/// La versión sin el sufijo de dependencias *peer* (`18.2.0(react@18.2.0)`), o `None`
/// si no es la de un paquete del registro (un enlace, una ruta o una URL).
fn clean_version(version: &str) -> Option<&str> {
    let version = version.split('(').next()?.trim();
    is_registry_version(version).then_some(version)
}

/// Nombre y versión de una clave de `packages`: `nombre@versión` en el formato 9 y
/// `/nombre@versión(peers)` en el 6. El `@` inicial de un nombre con ámbito no separa.
fn package_from_key(key: &str) -> Option<(String, String)> {
    let key = key.strip_prefix('/').unwrap_or(key);
    let at = key.get(1..)?.find('@')? + 1;
    let (name, version) = (&key[..at], clean_version(&key[at + 1..])?);
    Some((name.to_string(), version.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::DepErrorReason;

    fn lock(text: &str) -> ParsedLock {
        parse_lock(text).unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn listed(lock: &ParsedLock) -> Vec<(&str, &str)> {
        lock.packages
            .iter()
            .map(|p| (p.name.as_str(), p.version.as_str()))
            .collect()
    }

    fn resolved<'a>(lock: &'a ParsedLock, key: &str, name: &str) -> Option<&'a str> {
        lock.projects
            .iter()
            .find(|p| p.key == key)
            .and_then(|p| p.resolved.get(name))
            .map(String::as_str)
    }

    const V9: &str = r#"
lockfileVersion: '9.0'

settings:
  autoInstallPeers: true

importers:

  .:
    dependencies:
      react:
        specifier: ^18.2.0
        version: 18.2.0
      react-dom:
        specifier: ^18.2.0
        version: 18.2.0(react@18.2.0)
      local-lib:
        specifier: workspace:*
        version: link:packages/lib
    devDependencies:
      '@types/node':
        specifier: ^20
        version: 20.1.0
      jest:
        specifier: ^29
        version: 29.0.0(@types/node@20.1.0)

  packages/a:
    dependencies:
      react:
        specifier: ^17
        version: 17.0.2

packages:

  '@types/node@20.1.0':
    resolution: {integrity: sha512-x}

  jest@29.0.0:
    resolution: {integrity: sha512-y}
    peerDependencies:
      '@types/node': '*'

  react-dom@18.2.0:
    resolution: {integrity: sha512-z}
    peerDependencies:
      react: ^18.2.0

  react@17.0.2:
    resolution: {integrity: sha512-a}

  react@18.2.0:
    resolution: {integrity: sha512-b}

snapshots:

  react@18.2.0: {}

  react-dom@18.2.0(react@18.2.0):
    dependencies:
      react: 18.2.0

  jest@29.0.0(@types/node@20.1.0):
    dependencies:
      '@types/node': 20.1.0
"#;

    #[test]
    fn req_13_a_version_9_lockfile_lists_its_packages_once_per_name_and_version() {
        let lock = lock(V9);
        assert_eq!(
            listed(&lock),
            [
                ("@types/node", "20.1.0"),
                ("jest", "29.0.0"),
                ("react", "17.0.2"),
                ("react", "18.2.0"),
                ("react-dom", "18.2.0"),
            ]
        );
    }

    #[test]
    fn req_13_the_importers_of_a_version_9_lockfile_are_resolved_without_the_peer_suffix() {
        let lock = lock(V9);
        assert_eq!(lock.projects.len(), 2);
        assert_eq!(resolved(&lock, "", "react"), Some("18.2.0"));
        assert_eq!(resolved(&lock, "", "react-dom"), Some("18.2.0"));
        assert_eq!(resolved(&lock, "", "jest"), Some("29.0.0"));
        assert_eq!(resolved(&lock, "", "@types/node"), Some("20.1.0"));
        assert_eq!(resolved(&lock, "packages/a", "react"), Some("17.0.2"));
        // Un enlace a un miembro del *workspace* no tiene versión.
        assert_eq!(resolved(&lock, "", "local-lib"), None);
    }

    const V6: &str = r#"
lockfileVersion: '6.0'

settings:
  autoInstallPeers: true

dependencies:
  react:
    specifier: ^18.2.0
    version: 18.2.0
  react-dom:
    specifier: ^18.2.0
    version: 18.2.0(react@18.2.0)

devDependencies:
  '@types/node':
    specifier: ^20
    version: 20.1.0

optionalDependencies:
  fsevents:
    specifier: ^2
    version: 2.3.3

packages:

  /@types/node@20.1.0:
    resolution: {integrity: sha512-x}
    dev: true

  /fsevents@2.3.3:
    resolution: {integrity: sha512-f}
    optional: true

  /react-dom@18.2.0(react@18.2.0):
    resolution: {integrity: sha512-z}
    peerDependencies:
      react: ^18.2.0

  /react@18.2.0:
    resolution: {integrity: sha512-b}
"#;

    #[test]
    fn req_13_a_version_6_lockfile_without_importers_is_one_project_at_the_root() {
        let lock = lock(V6);
        assert_eq!(lock.projects.len(), 1);
        assert_eq!(resolved(&lock, "", "react"), Some("18.2.0"));
        assert_eq!(resolved(&lock, "", "react-dom"), Some("18.2.0"));
        assert_eq!(resolved(&lock, "", "@types/node"), Some("20.1.0"));
        assert_eq!(resolved(&lock, "", "fsevents"), Some("2.3.3"));
        assert_eq!(
            listed(&lock),
            [
                ("@types/node", "20.1.0"),
                ("fsevents", "2.3.3"),
                ("react", "18.2.0"),
                ("react-dom", "18.2.0"),
            ]
        );
    }

    #[test]
    fn req_13_the_peer_variants_of_one_package_are_not_duplicates() {
        let lock = lock(
            r#"
lockfileVersion: '6.0'
packages:
  /react-dom@18.2.0(react@18.2.0):
    resolution: {}
  /react-dom@18.2.0(react@18.2.0)(x@1.0.0):
    resolution: {}
  /react-dom@18.2.0:
    resolution: {}
"#,
        );
        assert_eq!(listed(&lock), [("react-dom", "18.2.0")]);
    }

    #[test]
    fn req_13_a_version_6_lockfile_with_importers_is_read_like_a_version_9_one() {
        let lock = lock(
            r#"
lockfileVersion: '6.0'
importers:
  .:
    dependencies:
      a:
        specifier: ^1
        version: 1.0.0
  web:
    devDependencies:
      b:
        specifier: ^2
        version: 2.0.0
packages:
  /a@1.0.0:
    resolution: {}
"#,
        );
        assert_eq!(resolved(&lock, "", "a"), Some("1.0.0"));
        assert_eq!(resolved(&lock, "web", "b"), Some("2.0.0"));
        assert_eq!(listed(&lock), [("a", "1.0.0")]);
    }

    #[test]
    fn req_13_versions_that_are_urls_or_paths_are_not_packages_or_resolutions() {
        let lock = lock(
            r#"
lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      g:
        specifier: github:u/g
        version: https://user:SECRETTOKEN12@example.invalid/g/tarball/abc
      f:
        specifier: file:../f
        version: file:../f
      ok:
        specifier: ^1
        version: 1.0.0
packages:
  ok@1.0.0:
    resolution: {}
  g@https://user:SECRETTOKEN12@example.invalid/g/tarball/abc:
    resolution: {}
"#,
        );
        assert_eq!(listed(&lock), [("ok", "1.0.0")]);
        assert_eq!(resolved(&lock, "", "g"), None);
        assert_eq!(resolved(&lock, "", "f"), None);
        assert_eq!(resolved(&lock, "", "ok"), Some("1.0.0"));
        assert!(!format!("{lock:?}").contains("SECRETTOKEN12"));
    }

    #[test]
    fn req_13_the_lockfile_version_may_be_a_string_a_float_or_an_integer() {
        for version in ["'9.0'", "9.0", "9", "'9'", "'6.0'", "6.0", "'6.1'", "6"] {
            let text = format!(
                "lockfileVersion: {version}
"
            );
            assert!(parse_lock(&text).is_ok(), "{version}");
        }
        for version in ["'5.4'", "5.4", "'10.0'", "'7.0'", "'abc'", "8.0", "'9.x'"] {
            let text = format!(
                "lockfileVersion: {version}
"
            );
            let result = parse_lock(&text);
            assert_eq!(
                result.unwrap_err().reason,
                DepErrorReason::UnsupportedVersion,
                "{version}"
            );
        }
    }

    #[test]
    fn req_13_a_lockfile_without_a_usable_version_or_structure_is_malformed() {
        for text in [
            "",
            "{}",
            "- a
- b
",
            "just text",
            "lockfileVersion: [9]
",
            "lockfileVersion: true
",
            "---
",
            "null
",
        ] {
            assert_eq!(
                parse_lock(text).unwrap_err().reason,
                DepErrorReason::Malformed,
                "{text:?}"
            );
        }
        for text in [
            "lockfileVersion: '9.0'
importers: 5
",
            "lockfileVersion: '9.0'
packages: [a]
",
            "lockfileVersion: '9.0'
importers:
  .: 5
",
        ] {
            assert_eq!(
                parse_lock(text).unwrap_err().reason,
                DepErrorReason::Malformed,
                "{text:?}"
            );
        }
    }

    #[test]
    fn req_13_a_broken_yaml_is_malformed_with_its_position_and_no_text() {
        let secret = "ZXCVBNMASDFGHJKL";
        let text = format!(
            "lockfileVersion: '9.0'
importers:
  .:
    dependencies: [{secret}
  : bad: bad
"
        );
        let error = parse_lock(&text).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert!(error.line.is_some() && error.column.is_some());
        assert!(!format!("{error:?}").contains(secret));
    }

    #[test]
    fn req_13_an_empty_packages_section_and_no_importers_give_an_empty_project() {
        let lock = lock(
            "lockfileVersion: '9.0'
packages: {}
",
        );
        assert!(lock.packages.is_empty());
        assert_eq!(lock.projects.len(), 1);
        assert!(lock.projects[0].resolved.is_empty());
        let lock = parse_lock(
            "lockfileVersion: '9.0'
importers: {}
",
        )
        .unwrap();
        assert!(lock.projects.is_empty());
    }

    #[test]
    fn req_13_a_billion_laughs_document_is_malformed_and_fast() {
        let mut text = String::from(
            "lockfileVersion: '9.0'
a: &a [\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\"]\n",
        );
        let mut previous = 'a';
        for level in 0..9u8 {
            let name = char::from(b'b' + level);
            text.push_str(&format!(
                "{name}: &{name} [{}]\n",
                format!("*{previous},").repeat(9)
            ));
            previous = name;
        }
        let started = std::time::Instant::now();
        let result = parse_lock(&text);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(result.unwrap_err().reason, DepErrorReason::Malformed);
    }

    #[test]
    fn req_13_extreme_nesting_and_width_do_not_overflow_the_stack_or_hang() {
        let deep = format!(
            "lockfileVersion: '9.0'\nx: {}1{}\n",
            "[".repeat(100_000),
            "]".repeat(100_000)
        );
        assert_eq!(
            parse_lock(&deep).unwrap_err().reason,
            DepErrorReason::Malformed
        );
        let wide: String = std::iter::once("lockfileVersion: '9.0'\npackages:\n".to_string())
            .chain((0..50_000).map(|i| format!("  p{i}@1.0.0:\n    resolution: {{}}\n")))
            .collect();
        assert_eq!(parse_lock(&wide).unwrap().packages.len(), 50_000);
    }

    proptest::proptest! {
        #[test]
        fn req_13_the_pnpm_reader_never_panics_on_arbitrary_text(text in "\\PC{0,300}") {
            let _ = parse_lock(&text);
        }

        #[test]
        fn req_13_the_pnpm_reader_never_panics_on_text_that_looks_like_yaml(
            text in "(lockfileVersion|importers|packages|dependencies|version|specifier|[a-z@/.()0-9' \\-]|:|\\n|  |\\[|\\]|\\{|\\}|&a|\\*a){0,150}",
        ) {
            let _ = parse_lock(&text);
        }
    }
}
