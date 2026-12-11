//! Gradle: el catálogo `libs.versions.toml` y las coordenadas de `build.gradle(.kts)`.
//!
//! Es una lectura por mejor esfuerzo (REQ-13.2): un `build.gradle` es código, y aquí solo
//! se busca texto con un recorrido lineal. Lo que no se reconoce con certeza se omite y
//! lo que no se puede resolver no se inventa.

use std::collections::HashSet;

use debtscope_core::{DepKind, DepSource, Dependency, Pin};
use toml::{Table, Value};

use crate::cargo::parse_table;
use crate::pin::gradle_version;
use crate::{CatalogEntry, ParseError, ParsedManifest};

/// Longitud máxima, en bytes, de una coordenada o de una referencia al catálogo. Acota el
/// trabajo por candidato cuando el texto es hostil.
const MAX_TOKEN: usize = 256;

/// Lo que dice una coordenada o una biblioteca del catálogo sobre su versión.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Version {
    /// No tiene versión: admite cualquiera.
    Absent,
    /// Tiene una, pero no se puede saber cuál (`$version`, una referencia que no existe).
    Unknown,
    Literal(String),
}

fn is_name_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// `grupo:artefacto`, ambos con los caracteres de un identificador de Maven.
fn module(text: &str) -> Option<String> {
    let (group, artifact) = text.split_once(':')?;
    (is_name_part(group) && is_name_part(artifact)).then(|| format!("{group}:{artifact}"))
}

fn is_version_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'.' | b'_' | b'-' | b'+' | b',' | b'[' | b']' | b'(' | b')' | b'!'
        )
}

fn version_of(text: &str) -> Version {
    if text.is_empty() {
        Version::Absent
    } else if text.bytes().all(is_version_char) {
        Version::Literal(text.to_string())
    } else {
        Version::Unknown
    }
}

/// `grupo:artefacto[:versión[:clasificador]][@extensión]`.
fn coordinate(text: &str) -> Option<(String, Version)> {
    if text.len() > MAX_TOKEN {
        return None;
    }
    let text = text.split('@').next().unwrap_or(text);
    let mut parts = text.splitn(4, ':');
    let name = module(&format!("{}:{}", parts.next()?, parts.next()?))?;
    let version = parts.next().map_or(Version::Absent, version_of);
    Some((name, version))
}

/// Requisito, `pin` y versión fijada de una versión leída.
fn describe(version: Version) -> (Option<String>, Option<Pin>, Option<String>) {
    match version {
        Version::Absent => (None, Some(Pin::Any), None),
        Version::Unknown => (None, None, None),
        Version::Literal(version) => {
            let pin = gradle_version(&version);
            let resolved = (pin == Pin::Exact).then(|| version.clone());
            (Some(version), Some(pin), resolved)
        }
    }
}

fn kind_rank(kind: DepKind) -> u8 {
    match kind {
        DepKind::Runtime => 0,
        DepKind::Optional => 1,
        DepKind::Peer => 2,
        DepKind::Dev => 3,
        DepKind::Build => 4,
    }
}

/// Una sola entrada por nombre y tipo (la primera) y orden por tipo y nombre.
fn finish(found: Vec<Dependency>) -> Vec<Dependency> {
    let mut seen: HashSet<(DepKind, String)> = HashSet::new();
    let mut declared: Vec<Dependency> = found
        .into_iter()
        .filter(|dependency| seen.insert((dependency.kind, dependency.name.clone())))
        .collect();
    declared.sort_by_cached_key(|d| (kind_rank(d.kind), d.name.clone()));
    declared
}

/// `libs.versions.toml`: las bibliotecas de `[libraries]`, con `version.ref` resuelto con
/// `[versions]`. No declara dependencias propias: las usan los `build.gradle`.
pub fn parse_catalog(text: &str) -> Result<ParsedManifest, ParseError> {
    let root = parse_table(text)?;
    let versions = root.get("versions").and_then(Value::as_table);
    let mut catalog = Vec::new();
    if let Some(libraries) = root.get("libraries").and_then(Value::as_table) {
        for (alias, value) in libraries {
            if let Some((name, version)) = library(value, versions) {
                let (requirement, pin, _) = describe(version);
                catalog.push(CatalogEntry {
                    alias: alias.clone(),
                    name,
                    requirement,
                    pin,
                });
            }
        }
    }
    Ok(ParsedManifest {
        catalog,
        ..ParsedManifest::default()
    })
}

/// El texto de una versión: una cadena o una tabla con `strictly` o `require`. Un
/// `prefer` solo es una preferencia blanda: no restringe la versión y no se lee.
fn rich_version(value: &Value) -> Option<&str> {
    match value {
        Value::String(version) => Some(version),
        Value::Table(table) => ["strictly", "require"]
            .iter()
            .find_map(|key| table.get(*key).and_then(Value::as_str)),
        _ => None,
    }
}

fn library(value: &Value, versions: Option<&Table>) -> Option<(String, Version)> {
    match value {
        Value::String(text) => coordinate(text),
        Value::Table(table) => {
            let name = match table.get("module").and_then(Value::as_str) {
                Some(text) => module(text).filter(|name| name.len() == text.len())?,
                None => {
                    let group = table.get("group").and_then(Value::as_str)?;
                    let artifact = table.get("name").and_then(Value::as_str)?;
                    module(&format!("{group}:{artifact}"))?
                }
            };
            let version = match table.get("version") {
                None => Version::Absent,
                Some(Value::Table(version)) if version.contains_key("ref") => {
                    let found = version
                        .get("ref")
                        .and_then(Value::as_str)
                        .and_then(|name| versions?.get(name))
                        .and_then(rich_version);
                    found.map_or(Version::Unknown, version_of)
                }
                Some(other) => rich_version(other).map_or(Version::Unknown, version_of),
            };
            Some((name, version))
        }
        _ => None,
    }
}

/// La configuración de Gradle y el tipo de dependencia que declara.
fn configuration(word: &str) -> Option<DepKind> {
    match word {
        "implementation"
        | "api"
        | "compileOnly"
        | "compileOnlyApi"
        | "runtimeOnly"
        | "compile"
        | "runtime"
        | "debugImplementation"
        | "releaseImplementation"
        | "developmentOnly" => Some(DepKind::Runtime),
        "testImplementation"
        | "testApi"
        | "testCompileOnly"
        | "testRuntimeOnly"
        | "testCompile"
        | "testRuntime"
        | "androidTestImplementation" => Some(DepKind::Dev),
        "classpath"
        | "kapt"
        | "ksp"
        | "annotationProcessor"
        | "kaptTest"
        | "kspTest"
        | "testAnnotationProcessor" => Some(DepKind::Build),
        _ => None,
    }
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Salta los espacios; los saltos de línea solo si `newlines` (tras un paréntesis).
fn skip_space(bytes: &[u8], mut at: usize, newlines: bool) -> usize {
    while let Some(b) = bytes.get(at) {
        if matches!(b, b' ' | b'\t') || (newlines && matches!(b, b'\n' | b'\r')) {
            at += 1;
        } else {
            break;
        }
    }
    at
}

/// El final de la cadena que empieza en `at` (en su comilla). Las cadenas de una
/// línea terminan con la línea; las de comillas triples, con otras comillas triples.
pub(crate) fn skip_string(text: &str, at: usize) -> usize {
    let bytes = text.as_bytes();
    let quote = bytes[at];
    let triple = [quote; 3];
    if bytes[at..].starts_with(&triple) {
        let rest = &text[at + 3..];
        let marker = if quote == b'"' { "\"\"\"" } else { "'''" };
        return rest
            .find(marker)
            .map_or(bytes.len(), |end| at + 3 + end + 3);
    }
    let mut at = at + 1;
    while let Some(&b) = bytes.get(at) {
        match b {
            b'\\' => at += 2,
            b'\n' => return at,
            _ if b == quote => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

/// Lo que sigue a una configuración: `("g:a:1")`, `'g:a:1'`, `(libs.x.y)`,
/// `(platform("g:a:1"))`. Devuelve la dependencia y dónde acaba su argumento.
fn argument(text: &str, after_word: usize, kind: DepKind) -> Option<(Dependency, usize)> {
    let bytes = text.as_bytes();
    let mut at = skip_space(bytes, after_word, false);
    if bytes.get(at) == Some(&b'(') {
        at = skip_space(bytes, at + 1, true);
    }
    for wrapper in [&b"platform("[..], &b"enforcedPlatform("[..]] {
        if bytes[at..].starts_with(wrapper) {
            at = skip_space(bytes, at + wrapper.len(), true);
        }
    }
    match bytes.get(at)? {
        &quote @ (b'"' | b'\'') => {
            let limit = (at + 1 + MAX_TOKEN).min(bytes.len());
            let end = at
                + 1
                + bytes[at + 1..limit]
                    .iter()
                    .position(|&b| b == quote || b == b'\n')?;
            if bytes[end] != quote {
                return None;
            }
            let (name, version) = coordinate(&text[at + 1..end])?;
            let (requirement, pin, resolved) = describe(version);
            Some((
                Dependency {
                    name,
                    requirement,
                    kind,
                    source: DepSource::Registry,
                    pin,
                    resolved,
                },
                end + 1,
            ))
        }
        b'l' if bytes[at..].starts_with(b"libs.") => {
            let limit = (at + MAX_TOKEN).min(bytes.len());
            let length = bytes[at..limit]
                .iter()
                .position(|&b| !(is_word(b) || b == b'.'))
                .unwrap_or(limit - at);
            let reference = &text[at..at + length];
            let reference = reference.strip_suffix(".get").unwrap_or(reference);
            let alias = reference.strip_prefix("libs.")?;
            // Los paquetes, los complementos y las versiones no son una dependencia.
            let is_group = ["bundles.", "plugins.", "versions."]
                .iter()
                .any(|prefix| alias.starts_with(prefix));
            if alias.is_empty() || alias.ends_with('.') || is_group {
                return None;
            }
            Some((
                Dependency {
                    name: reference.to_string(),
                    requirement: None,
                    kind,
                    source: DepSource::Registry,
                    pin: None,
                    resolved: None,
                },
                at + length,
            ))
        }
        _ => None,
    }
}

/// Las dependencias de un `build.gradle` o `build.gradle.kts`: coordenadas literales y
/// referencias `libs.…` al catálogo, que `assemble` resuelve. Nunca falla.
pub fn parse_build(text: &str) -> ParsedManifest {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                at += bytes[at..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .unwrap_or(bytes.len() - at);
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at = text[at + 2..]
                    .find("*/")
                    .map_or(bytes.len(), |end| at + 2 + end + 2);
            }
            b'"' | b'\'' => at = skip_string(text, at),
            b if is_word(b) => {
                let start = at;
                while bytes.get(at).is_some_and(|&b| is_word(b)) {
                    at += 1;
                }
                let is_member = start > 0 && bytes[start - 1] == b'.';
                if let Some(kind) = configuration(&text[start..at]).filter(|_| !is_member)
                    && let Some((dependency, end)) = argument(text, at, kind)
                {
                    found.push(dependency);
                    at = end;
                }
            }
            _ => at += 1,
        }
    }
    ParsedManifest {
        declared: finish(found),
        ..ParsedManifest::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::DepErrorReason;

    fn build(text: &str) -> Vec<Dependency> {
        parse_build(text).declared
    }

    fn find<'a>(declared: &'a [Dependency], name: &str) -> &'a Dependency {
        declared
            .iter()
            .find(|d| d.name == name)
            .unwrap_or_else(|| panic!("falta {name} en {declared:?}"))
    }

    fn names(declared: &[Dependency]) -> Vec<&str> {
        declared.iter().map(|d| d.name.as_str()).collect()
    }

    fn catalog(text: &str) -> Vec<CatalogEntry> {
        parse_catalog(text)
            .unwrap_or_else(|e| panic!("{e:?}"))
            .catalog
    }

    fn entry<'a>(catalog: &'a [CatalogEntry], alias: &str) -> &'a CatalogEntry {
        catalog
            .iter()
            .find(|e| e.alias == alias)
            .unwrap_or_else(|| panic!("falta {alias} en {catalog:?}"))
    }

    const CATALOG: &str = r#"
[versions]
junit = "5.10.0"
guava = { strictly = "32.1.2-jre" }
okhttp = { require = "4.12.0" }
moshi = { prefer = "1.15.0" }
dynamic = "1.+"

[libraries]
some-lib = { module = "org.example:some-lib", version.ref = "junit" }
"some.dotted" = { group = "org.example", name = "dotted", version = "2.0.0" }
guava = { module = "com.google.guava:guava", version.ref = "guava" }
okhttp = { module = "com.squareup.okhttp3:okhttp", version = { ref = "okhttp" } }
moshi = { module = "com.squareup.moshi:moshi", version = { strictly = "1.0.0" } }
short = "org.example:short:3.1.4"
bare = "org.example:bare"
nover = { module = "org.example:nover" }
ranged = { module = "org.example:ranged", version.ref = "dynamic" }
lost = { module = "org.example:lost", version.ref = "missing" }
inline-range = { module = "org.example:inline", version = "[1.0,2.0)" }

[bundles]
all = ["short"]

[plugins]
kotlin = { id = "org.jetbrains.kotlin.jvm", version = "1.9.0" }
"#;

    #[test]
    fn req_13_a_catalog_resolves_version_refs_with_the_versions_table() {
        let catalog = catalog(CATALOG);
        let some = entry(&catalog, "some-lib");
        assert_eq!(some.name, "org.example:some-lib");
        assert_eq!(some.requirement.as_deref(), Some("5.10.0"));
        assert_eq!(some.pin, Some(Pin::Exact));
        let guava = entry(&catalog, "guava");
        assert_eq!(guava.requirement.as_deref(), Some("32.1.2-jre"));
        assert_eq!(
            entry(&catalog, "okhttp").requirement.as_deref(),
            Some("4.12.0")
        );
        let moshi = entry(&catalog, "moshi");
        assert_eq!(moshi.requirement.as_deref(), Some("1.0.0"));
        let ranged = entry(&catalog, "ranged");
        assert_eq!(
            (ranged.requirement.as_deref(), ranged.pin),
            (Some("1.+"), Some(Pin::Range))
        );
        let inline = entry(&catalog, "inline-range");
        assert_eq!(inline.pin, Some(Pin::Range));
    }

    #[test]
    fn req_13_a_catalog_reads_every_library_form() {
        let catalog = catalog(CATALOG);
        let dotted = entry(&catalog, "some.dotted");
        assert_eq!(dotted.name, "org.example:dotted");
        assert_eq!(dotted.requirement.as_deref(), Some("2.0.0"));
        let short = entry(&catalog, "short");
        assert_eq!(short.name, "org.example:short");
        assert_eq!(short.requirement.as_deref(), Some("3.1.4"));
        // Sin versión no hay requisito: admite cualquiera.
        for alias in ["bare", "nover"] {
            let e = entry(&catalog, alias);
            assert_eq!((e.requirement.as_deref(), e.pin), (None, Some(Pin::Any)));
        }
        // Los complementos y los paquetes no son bibliotecas.
        assert_eq!(catalog.len(), 11);
    }

    #[test]
    fn req_13_a_version_ref_that_cannot_be_resolved_gives_no_version() {
        let catalog = catalog(CATALOG);
        let lost = entry(&catalog, "lost");
        assert_eq!(lost.name, "org.example:lost");
        assert_eq!((lost.requirement.as_deref(), lost.pin), (None, None));
        let none = self::catalog("[libraries]\nx = { module = \"a:b\", version.ref = \"v\" }\n");
        assert_eq!((none[0].requirement.clone(), none[0].pin), (None, None));
    }

    #[test]
    fn req_13_a_catalog_ignores_entries_with_the_wrong_shape() {
        let catalog = catalog(
            "[libraries]\na = 5\nb = { module = \"nocolon\" }\nc = { module = \"a:b:c\" }\nd = { group = \"g\" }\ne = \"x\"\nok = \"g:a:1\"\n[versions]\nv = 3\n",
        );
        assert_eq!(catalog.len(), 1);
        assert_eq!(catalog[0].alias, "ok");
        assert!(self::catalog("").is_empty());
        assert!(self::catalog("[libraries]\n").is_empty());
        assert!(self::catalog("libraries = 3\nversions = []\n").is_empty());
    }

    #[test]
    fn req_13_a_catalog_declares_no_dependencies_of_its_own() {
        let parsed = parse_catalog(CATALOG).unwrap();
        assert!(parsed.declared.is_empty());
        assert_eq!(parsed.package, None);
    }

    #[test]
    fn req_13_a_broken_catalog_is_malformed_with_its_position_and_no_text() {
        let canary = "ZXCVBNMASDFGHJKL";
        let error = parse_catalog(&format!("[libraries]\nx = \"{canary}\ny = [\n")).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert!(error.line.is_some() && error.column.is_some());
        assert!(!format!("{error:?}").contains(canary));
    }

    #[test]
    fn req_13_literal_coordinates_are_read_in_kotlin_and_groovy_forms() {
        let declared = build(
            r#"
dependencies {
    implementation("org.example:lib:1.2.3")
    implementation 'org.example:groovy-single:2.0.0'
    implementation "org.example:groovy-double:3.0.0"
    api("org.example:api-lib:4.0.0")
    compileOnly("org.example:compile-only:5.0.0")
    runtimeOnly("org.example:runtime-only:6.0.0")
    implementation(platform("org.example:bom:7.0.0"))
    implementation(
        "org.example:wrapped:8.0.0"
    )
}
"#,
        );
        assert_eq!(declared.len(), 8);
        let lib = find(&declared, "org.example:lib");
        assert_eq!(lib.requirement.as_deref(), Some("1.2.3"));
        assert_eq!(
            (lib.kind, lib.source, lib.pin, lib.resolved.as_deref()),
            (
                DepKind::Runtime,
                DepSource::Registry,
                Some(Pin::Exact),
                Some("1.2.3")
            )
        );
        for name in [
            "org.example:groovy-single",
            "org.example:groovy-double",
            "org.example:api-lib",
            "org.example:compile-only",
            "org.example:runtime-only",
            "org.example:bom",
            "org.example:wrapped",
        ] {
            assert_eq!(find(&declared, name).pin, Some(Pin::Exact), "{name}");
        }
    }

    #[test]
    fn req_13_configurations_set_the_kind_of_the_dependency() {
        let declared = build(
            r#"
buildscript { dependencies { classpath("org.example:plugin:1.0.0") } }
dependencies {
    testImplementation("org.example:t1:1.0.0")
    testRuntimeOnly("org.example:t2:1.0.0")
    testCompileOnly("org.example:t3:1.0.0")
    kapt("org.example:k1:1.0.0")
    ksp("org.example:k2:1.0.0")
    annotationProcessor("org.example:k3:1.0.0")
    implementation("org.example:r1:1.0.0")
}
"#,
        );
        let kind = |name: &str| find(&declared, name).kind;
        assert_eq!(kind("org.example:plugin"), DepKind::Build);
        for name in ["t1", "t2", "t3"] {
            assert_eq!(kind(&format!("org.example:{name}")), DepKind::Dev);
        }
        for name in ["k1", "k2", "k3"] {
            assert_eq!(kind(&format!("org.example:{name}")), DepKind::Build);
        }
        assert_eq!(kind("org.example:r1"), DepKind::Runtime);
    }

    #[test]
    fn req_13_the_version_of_a_coordinate_decides_its_pin() {
        let declared = build(
            r#"
implementation("org.example:none")
implementation("org.example:plus:1.2.+")
implementation("org.example:interval:[1.0,2.0)")
implementation("org.example:latest:latest.release")
implementation("org.example:integration:latest.integration")
implementation("org.example:classified:1.0.0:sources")
implementation("org.example:aar:1.0.0@aar")
"#,
        );
        let pin = |name: &str| find(&declared, &format!("org.example:{name}")).pin;
        assert_eq!(pin("none"), Some(Pin::Any));
        assert_eq!(find(&declared, "org.example:none").requirement, None);
        assert_eq!(pin("plus"), Some(Pin::Range));
        assert_eq!(pin("interval"), Some(Pin::Range));
        assert_eq!(pin("latest"), Some(Pin::Any));
        assert_eq!(pin("integration"), Some(Pin::Any));
        assert_eq!(pin("classified"), Some(Pin::Exact));
        assert_eq!(
            find(&declared, "org.example:aar").requirement.as_deref(),
            Some("1.0.0")
        );
        // Un intervalo no es una versión fijada.
        assert_eq!(find(&declared, "org.example:interval").resolved, None);
    }

    #[test]
    fn req_13_interpolated_versions_are_not_invented() {
        let declared = build(
            "implementation(\"org.example:a:$version\")\nimplementation \"org.example:b:${versions.b}\"\nimplementation(\"$group:c:1.0\")\nimplementation(\"org.${suffix}:d:1.0\")\n",
        );
        assert_eq!(names(&declared), ["org.example:a", "org.example:b"]);
        for dependency in &declared {
            assert_eq!(
                (
                    &dependency.requirement,
                    dependency.pin,
                    &dependency.resolved
                ),
                (&None, None, &None)
            );
        }
    }

    #[test]
    fn req_13_catalog_references_become_dependencies_named_after_the_reference() {
        let declared = build(
            "dependencies {\n    implementation(libs.some.lib)\n    testImplementation libs.junit.jupiter\n    implementation(libs.other.get())\n    implementation(libs.bundles.all)\n    implementation(libs.versions.x)\n    implementation(platform(libs.bom))\n}\n",
        );
        assert_eq!(
            names(&declared),
            [
                "libs.bom",
                "libs.other",
                "libs.some.lib",
                "libs.junit.jupiter"
            ]
        );
        let reference = find(&declared, "libs.some.lib");
        assert_eq!(
            (
                reference.source,
                &reference.requirement,
                reference.pin,
                &reference.resolved,
                reference.kind
            ),
            (DepSource::Registry, &None, None, &None, DepKind::Runtime)
        );
        assert_eq!(find(&declared, "libs.junit.jupiter").kind, DepKind::Dev);
    }

    #[test]
    fn req_13_comments_strings_and_member_calls_do_not_declare_dependencies() {
        let declared = build(
            r#"
// implementation("org.example:line-comment:1.0.0")
/* implementation("org.example:block-comment:1.0.0")
   api("org.example:block-two:1.0.0") */
val text = "implementation(\"org.example:in-string:1.0.0\")"
configurations.implementation("org.example:member:1.0.0")
implementation("org.example:real:1.0.0") // implementation("org.example:trailing:1.0.0")
val implementation = "org.example:value:1.0.0"
implementation(project(":other"))
implementation(files("libs/x.jar"))
implementation(fileTree("libs"))
implementation(kotlin("stdlib"))
"#,
        );
        assert_eq!(names(&declared), ["org.example:real"]);
    }

    #[test]
    fn req_13_the_same_dependency_is_reported_once_per_kind() {
        let declared = build(
            "implementation(\"org.example:a:1.0.0\")\napi(\"org.example:a:2.0.0\")\ntestImplementation(\"org.example:a:1.0.0\")\n",
        );
        assert_eq!(declared.len(), 2);
        assert_eq!(
            find(&declared, "org.example:a").requirement.as_deref(),
            Some("1.0.0")
        );
    }

    #[test]
    fn req_13_a_build_file_has_no_catalog_and_no_package_name() {
        let parsed = parse_build("implementation(\"org.example:a:1\")");
        assert!(parsed.catalog.is_empty());
        assert_eq!(parsed.package, None);
        assert!(build("").is_empty());
        assert!(build("\n\n  \r\n").is_empty());
    }

    #[test]
    fn req_13_a_build_file_never_leaks_text_that_is_not_a_coordinate() {
        let declared = build(
            "implementation(\"https://user:SENTINELTOKEN123@example.invalid/x\")\nimplementation(\"org.example:ok:1.0.0\")\nimplementation(\"SENTINELTOKEN123\")\n",
        );
        assert_eq!(names(&declared), ["org.example:ok"]);
        assert!(!format!("{declared:?}").contains("SENTINELTOKEN123"));
    }

    #[test]
    fn req_13_malformed_build_text_is_skipped_without_failing() {
        for text in [
            "implementation(",
            "implementation(\"",
            "implementation \"org.example:a:1",
            "implementation(libs.",
            "implementation(libs..)",
            "implementation(\"a:b:1\"",
            "api '''unterminated",
            "implementation(platform(",
            "\"\"\"",
            "/*",
            "é implementation(\"é:é:é\") é",
        ] {
            let _ = build(text);
        }
        assert_eq!(
            names(&build("implementation(\"org.example:a:1\"")),
            ["org.example:a"]
        );
    }

    proptest::proptest! {
        #[test]
        fn req_13_the_gradle_readers_never_panic_on_arbitrary_text(text in "\\PC{0,300}") {
            let _ = parse_build(&text);
            let _ = parse_catalog(&text);
        }

        #[test]
        fn req_13_the_gradle_readers_never_panic_on_text_that_looks_like_gradle(
            text in "(implementation|api|classpath|testImplementation|libs\\.|platform\\(|[a-z0-9.:+$\\[\\](){}\"'/*, \\n\\\\-]){0,200}",
        ) {
            let _ = parse_build(&text);
            let _ = parse_catalog(&text);
        }
    }

    #[test]
    fn req_13_a_catalog_coordinate_of_exactly_the_token_limit_is_read_and_one_byte_more_is_not() {
        let libraries = |length: usize| {
            let version = "1".repeat(length - "g:a:".len());
            parse_catalog(&format!("[libraries]\nlib = \"g:a:{version}\"\n"))
                .unwrap()
                .catalog
        };
        assert_eq!(libraries(MAX_TOKEN).len(), 1);
        assert!(libraries(MAX_TOKEN + 1).is_empty());
    }

    #[test]
    fn req_13_an_escaped_quote_does_not_end_a_string_that_mentions_a_dependency() {
        let declared = build(
            "println(\"say \\\"implementation('g:inside:1')\\\" now\")\nimplementation('g:outside:2')\n",
        );
        let names: Vec<_> = declared.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["g:outside"]);
    }

    #[test]
    fn req_13_an_unterminated_string_ends_with_its_line() {
        let declared = build("println(\"never closed\nimplementation('g:next:1')\n");
        let names: Vec<_> = declared.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["g:next"]);
    }

    #[test]
    fn req_13_a_prefer_only_version_does_not_pin_anything() {
        let catalog = parse_catalog(
            "[libraries]\nsoft = { module = \"g:soft\", version = { prefer = \"1.5\" } }\nhard = { module = \"g:hard\", version = { strictly = \"2.0\", prefer = \"1.5\" } }\n",
        )
        .unwrap()
        .catalog;
        let by_name = |name: &str| catalog.iter().find(|e| e.name == name).unwrap();
        assert_eq!(
            (by_name("g:soft").requirement.clone(), by_name("g:soft").pin),
            (None, None)
        );
        assert_eq!(by_name("g:hard").requirement.as_deref(), Some("2.0"));
    }

    fn declared_names(text: &str) -> Vec<String> {
        let mut names: Vec<String> = build(text).into_iter().map(|d| d.name).collect();
        names.sort();
        names
    }

    #[test]
    fn req_13_comments_hide_what_they_mention_in_a_build_file() {
        let real = "implementation('g:real:1')";
        let hidden = "implementation('g:hidden:2')";
        for text in [
            format!("// {hidden}\n{real}"),
            format!("/* {hidden} */ {real}"),
            format!("/*\n{hidden}\n*/\n{real}"),
            format!("val a = 4 / 2 // {hidden}\n{real}"),
            format!("println(\"// {hidden}\")\n{real}"),
        ] {
            assert_eq!(declared_names(&text), ["g:real"], "{text}");
        }
        assert!(declared_names(&format!("/* {hidden}")).is_empty());
        assert!(declared_names(&format!("// {hidden}")).is_empty());
    }

    #[test]
    fn req_13_the_argument_forms_of_a_configuration_are_all_read() {
        for text in [
            "implementation('g:a:1')",
            "implementation 'g:a:1'",
            "implementation( 'g:a:1' )",
            "implementation(\n  'g:a:1')",
            "implementation(platform('g:a:1'))",
            "implementation(enforcedPlatform(\"g:a:1\"))",
            "implementation(platform(\n 'g:a:1'))",
        ] {
            assert_eq!(declared_names(text), ["g:a"], "{text}");
        }
        for text in [
            "implementation(lombok)",
            "implementation(libs)",
            "implementation(libs.)",
            "implementation(project(':a'))",
            "implementation 42",
            "implementation",
            "implementation(",
            "implementation('g:a:1",
        ] {
            assert!(declared_names(text).is_empty(), "{text}");
        }
        assert_eq!(
            declared_names("implementation(libs.a.b.get())\nimplementation libs.c"),
            ["libs.a.b", "libs.c"]
        );
    }

    #[test]
    fn req_13_a_member_call_is_not_a_configuration() {
        assert!(declared_names("config.implementation('g:a:1')").is_empty());
        assert_eq!(declared_names("x.y\nimplementation('g:a:1')"), ["g:a"]);
    }

    #[test]
    fn req_13_the_windows_of_a_coordinate_and_of_a_catalog_reference_are_bounded() {
        let coordinate = |length: usize| {
            let version = "1".repeat(length - "g:a:".len());
            declared_names(&format!(
                "dependencies {{\n  implementation('g:a:{version}')\n}}"
            ))
        };
        assert_eq!(coordinate(255), ["g:a"]);
        assert!(coordinate(256).is_empty());
        let long = format!(
            "dependencies {{ implementation(libs.{}) }}",
            "a".repeat(300)
        );
        let names = declared_names(&long);
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].len(), MAX_TOKEN);
    }

    #[test]
    fn req_13_dependencies_on_one_line_and_after_comments_without_spaces_are_all_read() {
        assert_eq!(
            declared_names(
                "implementation('g:a:1');implementation('g:b:2');implementation(\"g:c:3\")"
            ),
            ["g:a", "g:b", "g:c"]
        );
        for text in [
            "/**/implementation('g:a:1')",
            "/* x */implementation('g:a:1')",
            "/* a * b / c */implementation('g:a:1')",
            "// c\nimplementation('g:a:1')",
            "//\nimplementation('g:a:1')",
        ] {
            assert_eq!(declared_names(text), ["g:a"], "{text}");
        }
    }
}
