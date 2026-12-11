//! Modelo de las dependencias de un repositorio y su agregación.
//!
//! Los lectores de manifiestos viven en `debtscope-deps`; aquí está solo el
//! resultado, que es puro y no depende de ningún formato.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

/// Ecosistema de un manifiesto. El orden es el del informe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ecosystem {
    Rust,
    Node,
    Python,
    Gradle,
    Swift,
}

/// Para qué sirve una dependencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DepKind {
    Runtime,
    Dev,
    Build,
    Optional,
    Peer,
}

/// De dónde viene una dependencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DepSource {
    Registry,
    Path,
    Git,
}

/// Qué admite el requisito de una dependencia; no lo que diga el lockfile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pin {
    /// Una sola versión posible.
    Exact,
    /// Varias versiones posibles.
    Range,
    /// Cualquiera.
    Any,
}

/// Una dependencia directa declarada en un manifiesto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependency {
    pub name: String,
    /// El texto declarado, tal cual.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
    pub kind: DepKind,
    pub source: DepSource,
    /// Ausente en las dependencias de ruta local.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
    /// Versión que fija el lockfile, si lo hay y la dependencia figura en él.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved: Option<String>,
}

impl Dependency {
    /// Sin fijar y sin lockfile que la resuelva: el caso grave de REQ-13.3.
    pub fn is_unpinned_without_lock(&self) -> bool {
        matches!(self.pin, Some(Pin::Range | Pin::Any)) && self.resolved.is_none()
    }
}

/// Un paquete con varias versiones en el mismo lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Duplicate {
    pub name: String,
    /// Versiones distintas, de menor a mayor, sin repetir.
    pub versions: Vec<String>,
}

/// Un manifiesto con lo que se ha leído de él y de su lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Manifest {
    pub path: String,
    pub ecosystem: Ecosystem,
    /// Gradle y Swift se leen por mejor esfuerzo (REQ-13.2).
    pub partial: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lockfile: Option<String>,
    pub declared: Vec<Dependency>,
    /// Paquetes del lockfile, directos y transitivos.
    pub locked_packages: u64,
    pub duplicates: Vec<Duplicate>,
}

/// Por qué no se pudo leer un manifiesto. Un conjunto cerrado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DepErrorReason {
    Malformed,
    UnsupportedVersion,
    TooLarge,
    Unreadable,
}

/// Un manifiesto que no se pudo leer. No detiene el análisis (REQ-13.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DepError {
    pub path: String,
    pub reason: DepErrorReason,
    /// Como mucho la línea y la columna del fallo; nunca un fragmento del
    /// archivo, que podría contener un secreto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Totales de un ecosistema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EcosystemSummary {
    pub ecosystem: Ecosystem,
    pub manifests: u64,
    pub declared: u64,
    pub exact: u64,
    pub range: u64,
    pub any: u64,
    /// Declaradas con una versión en el lockfile.
    pub locked: u64,
    /// Sin fijar y sin versión en el lockfile.
    pub unpinned_without_lock: u64,
    pub locked_packages: u64,
    pub duplicates: u64,
}

/// Totales de todo el bloque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DepSummary {
    /// Solo los ecosistemas con algún manifiesto, en el orden de [`Ecosystem`].
    pub ecosystems: Vec<EcosystemSummary>,
    pub errors: u64,
}

/// Dependencias de todo el repositorio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DependencyReport {
    /// Ordenados por ruta.
    pub manifests: Vec<Manifest>,
    /// Ordenados por ruta.
    pub errors: Vec<DepError>,
    pub summary: DepSummary,
}

impl DependencyReport {
    /// Ordena y resume. El resultado no depende del orden de entrada.
    pub fn new(mut manifests: Vec<Manifest>, mut errors: Vec<DepError>) -> Self {
        manifests.sort_by(|a, b| a.path.cmp(&b.path).then(a.ecosystem.cmp(&b.ecosystem)));
        errors.sort_by(|a, b| {
            a.path
                .cmp(&b.path)
                .then(a.reason.cmp(&b.reason))
                .then_with(|| a.detail.cmp(&b.detail))
        });
        let summary = summarize(&manifests, &errors);
        Self {
            manifests,
            errors,
            summary,
        }
    }
}

fn summarize(manifests: &[Manifest], errors: &[DepError]) -> DepSummary {
    let mut by_ecosystem: BTreeMap<Ecosystem, EcosystemSummary> = BTreeMap::new();
    let mut counted_lockfiles: BTreeSet<(Ecosystem, &str)> = BTreeSet::new();
    for manifest in manifests {
        let total = by_ecosystem
            .entry(manifest.ecosystem)
            .or_insert_with(|| EcosystemSummary {
                ecosystem: manifest.ecosystem,
                manifests: 0,
                declared: 0,
                exact: 0,
                range: 0,
                any: 0,
                locked: 0,
                unpinned_without_lock: 0,
                locked_packages: 0,
                duplicates: 0,
            });
        total.manifests += 1;
        total.declared += manifest.declared.len() as u64;
        // Varios manifiestos de un mismo *workspace* comparten el lockfile: sus paquetes
        // y duplicados se cuentan una vez.
        let first_use = manifest
            .lockfile
            .as_deref()
            .is_none_or(|lockfile| counted_lockfiles.insert((manifest.ecosystem, lockfile)));
        if first_use {
            total.locked_packages = total
                .locked_packages
                .saturating_add(manifest.locked_packages);
            total.duplicates += manifest.duplicates.len() as u64;
        }
        for dependency in &manifest.declared {
            match dependency.pin {
                Some(Pin::Exact) => total.exact += 1,
                Some(Pin::Range) => total.range += 1,
                Some(Pin::Any) => total.any += 1,
                None => {}
            }
            if dependency.resolved.is_some() {
                total.locked += 1;
            }
            if dependency.is_unpinned_without_lock() {
                total.unpinned_without_lock += 1;
            }
        }
    }
    DepSummary {
        ecosystems: by_ecosystem.into_values().collect(),
        errors: errors.len() as u64,
    }
}

/// Orden «natural» de versiones, no el de semver: los tramos numéricos se comparan como
/// números (`1.9.0` < `1.10.0`), un tramo numérico va antes que uno con letras y los
/// demás se comparan como texto. Es un orden total y estable, suficiente para listar
/// las versiones de un duplicado.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let mut left = segments(a);
    let mut right = segments(b);
    loop {
        match (left.next(), right.next()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u128>(), y.parse::<u128>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

fn segments(version: &str) -> impl Iterator<Item = &str> {
    version
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|segment| !segment.is_empty())
}

/// Los paquetes con dos o más versiones **distintas** entre `packages`
/// (pares `(nombre, versión)` de un mismo lockfile). Salen ordenados por nombre,
/// con sus versiones de menor a mayor y sin repetir.
pub fn find_duplicates<'a>(
    packages: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<Duplicate> {
    let mut versions: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, version) in packages {
        versions.entry(name).or_default().push(version);
    }
    versions
        .into_iter()
        .filter_map(|(name, mut versions)| {
            versions.sort_by(|a, b| compare_versions(a, b));
            versions.dedup();
            (versions.len() > 1).then(|| Duplicate {
                name: name.to_string(),
                versions: versions.into_iter().map(String::from).collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn dep(name: &str, pin: Option<Pin>, resolved: Option<&str>) -> Dependency {
        Dependency {
            name: name.to_string(),
            requirement: Some("x".to_string()),
            kind: DepKind::Runtime,
            source: if pin.is_some() {
                DepSource::Registry
            } else {
                DepSource::Path
            },
            pin,
            resolved: resolved.map(String::from),
        }
    }

    fn manifest(path: &str, ecosystem: Ecosystem, declared: Vec<Dependency>) -> Manifest {
        Manifest {
            path: path.to_string(),
            ecosystem,
            partial: false,
            lockfile: None,
            declared,
            locked_packages: 0,
            duplicates: Vec::new(),
        }
    }

    fn error(path: &str, reason: DepErrorReason) -> DepError {
        DepError {
            path: path.to_string(),
            reason,
            detail: None,
        }
    }

    #[test]
    fn req_13_the_summary_counts_each_pin_the_locked_and_the_worst_case() {
        let mut rust = manifest(
            "Cargo.toml",
            Ecosystem::Rust,
            vec![
                dep("serde", Some(Pin::Range), Some("1.0.1")),
                dep("rand", Some(Pin::Exact), Some("0.8.5")),
                dep("tokio", Some(Pin::Range), None),
                dep("any", Some(Pin::Any), None),
                dep("local", None, None),
            ],
        );
        rust.locked_packages = 40;
        rust.duplicates = vec![Duplicate {
            name: "syn".into(),
            versions: vec!["1.0.109".into(), "2.0.50".into()],
        }];
        let node = manifest(
            "web/package.json",
            Ecosystem::Node,
            vec![dep("left-pad", Some(Pin::Any), None)],
        );
        let report = DependencyReport::new(
            vec![node, rust],
            vec![error("x", DepErrorReason::Malformed)],
        );
        let [rust, node] = report.summary.ecosystems.as_slice() else {
            panic!("{:?}", report.summary);
        };
        assert_eq!(
            (rust.ecosystem, rust.manifests, rust.declared),
            (Ecosystem::Rust, 1, 5)
        );
        assert_eq!((rust.exact, rust.range, rust.any), (1, 2, 1));
        // La de ruta local no tiene `pin`: no cuenta en ninguno.
        assert_eq!(rust.exact + rust.range + rust.any, 4);
        assert_eq!((rust.locked, rust.unpinned_without_lock), (2, 2));
        assert_eq!((rust.locked_packages, rust.duplicates), (40, 1));
        assert_eq!(
            (
                node.ecosystem,
                node.any,
                node.locked,
                node.unpinned_without_lock
            ),
            (Ecosystem::Node, 1, 0, 1)
        );
        assert_eq!(report.summary.errors, 1);
    }

    #[test]
    fn req_13_only_a_range_or_any_without_a_resolved_version_is_unpinned_without_lock() {
        assert!(dep("a", Some(Pin::Range), None).is_unpinned_without_lock());
        assert!(dep("a", Some(Pin::Any), None).is_unpinned_without_lock());
        assert!(!dep("a", Some(Pin::Range), Some("1.0.0")).is_unpinned_without_lock());
        assert!(!dep("a", Some(Pin::Exact), None).is_unpinned_without_lock());
        assert!(!dep("a", None, None).is_unpinned_without_lock());
    }

    #[test]
    fn req_13_a_lockfile_shared_by_several_manifests_counts_once_in_the_summary() {
        let shared = |path: &str| {
            let mut manifest = manifest(
                path,
                Ecosystem::Rust,
                vec![dep("a", Some(Pin::Exact), Some("1.0.0"))],
            );
            manifest.lockfile = Some("Cargo.lock".to_string());
            manifest.locked_packages = 40;
            manifest.duplicates = vec![Duplicate {
                name: "syn".into(),
                versions: vec!["1.0.0".into(), "2.0.0".into()],
            }];
            manifest
        };
        let mut own = manifest("web/package.json", Ecosystem::Node, Vec::new());
        own.locked_packages = 7;
        let report = DependencyReport::new(
            vec![
                shared("a/Cargo.toml"),
                shared("b/Cargo.toml"),
                shared("c/Cargo.toml"),
                own,
            ],
            Vec::new(),
        );
        // Cada manifiesto conserva lo suyo, pero el resumen cuenta el lockfile una vez.
        assert!(
            report
                .manifests
                .iter()
                .filter(|m| m.ecosystem == Ecosystem::Rust)
                .all(|m| m.locked_packages == 40)
        );
        let [rust, node] = report.summary.ecosystems.as_slice() else {
            panic!("{:?}", report.summary);
        };
        assert_eq!((rust.manifests, rust.declared, rust.locked), (3, 3, 3));
        assert_eq!((rust.locked_packages, rust.duplicates), (40, 1));
        // Sin lockfile, el manifiesto cuenta los suyos.
        assert_eq!((node.locked_packages, node.duplicates), (7, 0));
    }

    #[test]
    fn req_13_the_same_lockfile_path_in_two_ecosystems_counts_in_each() {
        let mut node = manifest("package.json", Ecosystem::Node, Vec::new());
        node.lockfile = Some("lock".to_string());
        node.locked_packages = 5;
        let mut rust = manifest("Cargo.toml", Ecosystem::Rust, Vec::new());
        rust.lockfile = Some("lock".to_string());
        rust.locked_packages = 9;
        let report = DependencyReport::new(vec![node, rust], Vec::new());
        let totals: Vec<_> = report
            .summary
            .ecosystems
            .iter()
            .map(|e| e.locked_packages)
            .collect();
        assert_eq!(totals, [9, 5]);
    }

    #[test]
    fn req_13_an_empty_report_has_no_ecosystems() {
        let report = DependencyReport::new(Vec::new(), Vec::new());
        assert!(report.summary.ecosystems.is_empty());
        assert_eq!(report.summary.errors, 0);
    }

    #[test]
    fn req_13_two_distinct_versions_are_a_duplicate_and_a_repeated_one_is_not() {
        let found = find_duplicates([
            ("syn", "2.0.50"),
            ("syn", "1.0.109"),
            ("serde", "1.0.1"),
            ("serde", "1.0.1"),
            ("semver", "7.5.0"),
            ("semver", "5.7.2"),
            ("semver", "7.5.0"),
        ]);
        assert_eq!(
            found,
            [
                Duplicate {
                    name: "semver".into(),
                    versions: vec!["5.7.2".into(), "7.5.0".into()]
                },
                Duplicate {
                    name: "syn".into(),
                    versions: vec!["1.0.109".into(), "2.0.50".into()]
                },
            ]
        );
        assert!(find_duplicates(std::iter::empty()).is_empty());
    }

    #[test]
    fn req_13_versions_are_ordered_by_number_not_by_text() {
        let found = find_duplicates([("a", "1.10.0"), ("a", "1.9.0"), ("a", "1.9.0.1")]);
        assert_eq!(found[0].versions, ["1.9.0", "1.9.0.1", "1.10.0"]);
        // Un tramo numérico va antes que uno con letras, en cualquier posición.
        assert_eq!(compare_versions("1.0.9", "1.0.beta"), Ordering::Less);
        assert_eq!(compare_versions("1.0.beta", "1.0.9"), Ordering::Greater);
        assert_eq!(compare_versions("1.2", "1.2.0"), Ordering::Less);
        assert_eq!(compare_versions("2", "10"), Ordering::Less);
        assert_eq!(compare_versions("1.0.0", "1.0.0"), Ordering::Equal);
        // Un número enorme no desborda ni entra en pánico.
        let huge = "9".repeat(60);
        assert_eq!(compare_versions(&huge, "1"), huge.cmp(&"1".to_string()));
    }

    #[test]
    fn req_13_manifests_and_errors_are_sorted_by_path() {
        let report = DependencyReport::new(
            vec![
                manifest("b/Cargo.toml", Ecosystem::Rust, Vec::new()),
                manifest("a/package.json", Ecosystem::Node, Vec::new()),
                manifest("a/Cargo.toml", Ecosystem::Rust, Vec::new()),
            ],
            vec![
                error("z", DepErrorReason::TooLarge),
                error("m", DepErrorReason::Malformed),
                error("m", DepErrorReason::Unreadable),
            ],
        );
        let paths: Vec<_> = report.manifests.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths, ["a/Cargo.toml", "a/package.json", "b/Cargo.toml"]);
        let errors: Vec<_> = report
            .errors
            .iter()
            .map(|e| (e.path.as_str(), e.reason))
            .collect();
        assert_eq!(
            errors,
            [
                ("m", DepErrorReason::Malformed),
                ("m", DepErrorReason::Unreadable),
                ("z", DepErrorReason::TooLarge)
            ]
        );
    }

    #[test]
    fn req_13_the_types_serialize_with_stable_names_and_omit_what_is_absent() {
        let dependency = Dependency {
            name: "serde".into(),
            requirement: Some("1".into()),
            kind: DepKind::Optional,
            source: DepSource::Git,
            pin: Some(Pin::Range),
            resolved: Some("1.0.1".into()),
        };
        assert_eq!(
            serde_json::to_value(&dependency).unwrap(),
            json!({"name": "serde", "requirement": "1", "kind": "optional", "source": "git",
                   "pin": "range", "resolved": "1.0.1"})
        );
        let local = Dependency {
            requirement: None,
            pin: None,
            resolved: None,
            source: DepSource::Path,
            kind: DepKind::Peer,
            ..dependency
        };
        assert_eq!(
            serde_json::to_value(&local).unwrap(),
            json!({"name": "serde", "kind": "peer", "source": "path"})
        );
        let failure = DepError {
            path: "a".into(),
            reason: DepErrorReason::UnsupportedVersion,
            detail: Some("line 3, column 7".into()),
        };
        assert_eq!(
            serde_json::to_value(&failure).unwrap(),
            json!({"path": "a", "reason": "unsupported_version", "detail": "line 3, column 7"})
        );
        for (ecosystem, name) in [
            (Ecosystem::Rust, "rust"),
            (Ecosystem::Node, "node"),
            (Ecosystem::Python, "python"),
            (Ecosystem::Gradle, "gradle"),
            (Ecosystem::Swift, "swift"),
        ] {
            assert_eq!(serde_json::to_value(ecosystem).unwrap(), json!(name));
        }
        for (reason, name) in [
            (DepErrorReason::Malformed, "malformed"),
            (DepErrorReason::TooLarge, "too_large"),
            (DepErrorReason::Unreadable, "unreadable"),
        ] {
            assert_eq!(serde_json::to_value(reason).unwrap(), json!(name));
        }
        for (kind, name) in [
            (DepKind::Runtime, "runtime"),
            (DepKind::Dev, "dev"),
            (DepKind::Build, "build"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), json!(name));
        }
        for (pin, name) in [(Pin::Exact, "exact"), (Pin::Any, "any")] {
            assert_eq!(serde_json::to_value(pin).unwrap(), json!(name));
        }
        assert_eq!(
            serde_json::to_value(DepSource::Registry).unwrap(),
            json!("registry")
        );
    }

    #[test]
    fn req_13_a_manifest_without_lockfile_omits_it() {
        let value = serde_json::to_value(manifest("a", Ecosystem::Rust, Vec::new())).unwrap();
        assert!(value.get("lockfile").is_none());
        assert_eq!(value["partial"], json!(false));
        let with = Manifest {
            lockfile: Some("Cargo.lock".into()),
            ..manifest("a", Ecosystem::Rust, Vec::new())
        };
        assert_eq!(
            serde_json::to_value(with).unwrap()["lockfile"],
            json!("Cargo.lock")
        );
    }

    proptest! {
        #[test]
        fn req_13_the_duplicates_do_not_depend_on_the_order_of_the_packages(
            packages in proptest::collection::vec(("[a-c]", "[0-9]{1,2}\\.[0-9]{1,2}"), 0..30),
            seed in any::<u64>(),
        ) {
            let borrowed: Vec<(&str, &str)> =
                packages.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
            let mut shuffled = borrowed.clone();
            let len = shuffled.len().max(1);
            shuffled.rotate_left((seed as usize) % len);
            shuffled.reverse();
            prop_assert_eq!(find_duplicates(borrowed), find_duplicates(shuffled));
        }

        #[test]
        fn req_13_the_report_does_not_depend_on_the_order_of_the_manifests(
            paths in proptest::collection::vec("[a-d]{1,3}", 0..8),
        ) {
            let make = |paths: &[String]| {
                DependencyReport::new(
                    paths
                        .iter()
                        .map(|p| manifest(p, Ecosystem::Rust, vec![dep("a", Some(Pin::Any), None)]))
                        .collect(),
                    Vec::new(),
                )
            };
            let mut reversed = paths.clone();
            reversed.reverse();
            prop_assert_eq!(make(&paths), make(&reversed));
        }

        #[test]
        fn req_13_comparing_versions_is_a_total_order(
            a in "[0-9a-z.\\-]{0,8}",
            b in "[0-9a-z.\\-]{0,8}",
            c in "[0-9a-z.\\-]{0,8}",
        ) {
            prop_assert_eq!(compare_versions(&a, &b), compare_versions(&b, &a).reverse());
            if compare_versions(&a, &b) != Ordering::Greater
                && compare_versions(&b, &c) != Ordering::Greater
            {
                prop_assert_ne!(compare_versions(&a, &c), Ordering::Greater);
            }
        }
    }
}
