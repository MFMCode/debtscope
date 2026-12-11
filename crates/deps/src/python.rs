//! `requirements.txt` y `pyproject.toml`.

use debtscope_core::{DepKind, DepSource, Dependency, Pin};
use toml::{Table, Value};

use crate::pin::{PythonSpec, poetry_constraint, python_specifier};
use crate::{ParseError, ParsedManifest};

const VCS_SCHEMES: [&str; 4] = ["git+", "hg+", "svn+", "bzr+"];

/// Nombre normalizado (PEP 503): minúsculas y un guion por cada grupo de `-`, `_` y `.`.
fn normalize(name: &str) -> String {
    let mut normalized = String::with_capacity(name.len());
    let mut separator = false;
    for c in name.chars() {
        if matches!(c, '-' | '_' | '.') {
            separator = true;
        } else {
            if separator {
                normalized.push('-');
                separator = false;
            }
            normalized.push(c.to_ascii_lowercase());
        }
    }
    normalized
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

/// Una sola entrada por nombre normalizado y tipo (la primera) y orden por tipo y nombre.
fn finish(found: Vec<Dependency>) -> Vec<Dependency> {
    let mut declared: Vec<Dependency> = Vec::new();
    for dependency in found {
        let key = normalize(&dependency.name);
        if !declared
            .iter()
            .any(|d| d.kind == dependency.kind && normalize(&d.name) == key)
        {
            declared.push(dependency);
        }
    }
    declared.sort_by_cached_key(|d| (kind_rank(d.kind), normalize(&d.name)));
    declared
}

pub fn parse_requirements(text: &str) -> ParsedManifest {
    let text = text.trim_start_matches('\u{feff}');
    let mut found = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        match line.trim_end().strip_suffix('\\') {
            Some(continued) => current.push_str(continued),
            None => {
                current.push_str(line);
                found.extend(requirement_line(&current, DepKind::Runtime));
                current.clear();
            }
        }
    }
    found.extend(requirement_line(&current, DepKind::Runtime));
    ParsedManifest {
        declared: finish(found),
        ..ParsedManifest::default()
    }
}

/// El texto sin el comentario (`#` al empezar la línea o tras un espacio) ni las
/// opciones de la misma línea (`--hash=…`).
fn strip_noise(line: &str) -> &str {
    let mut end = line.len();
    let mut previous_space = true;
    for (at, c) in line.char_indices() {
        if c == '#' && previous_space {
            end = at;
            break;
        }
        previous_space = c.is_whitespace();
    }
    let line = line[..end].trim();
    match line.find(" --") {
        Some(at) => line[..at].trim_end(),
        None => line,
    }
}

/// Una línea de `requirements.txt` o un elemento de una lista PEP 508.
fn requirement_line(line: &str, kind: DepKind) -> Option<Dependency> {
    let line = strip_noise(line);
    if line.is_empty() {
        return None;
    }
    if let Some(option) = line.strip_prefix('-') {
        // Solo `-e <vcs>#egg=nombre` es una dependencia; el resto son opciones.
        let rest = option
            .strip_prefix("-editable")
            .or_else(|| option.strip_prefix('e'))?;
        return vcs_line(rest.trim(), kind);
    }
    if VCS_SCHEMES.iter().any(|scheme| line.starts_with(scheme)) {
        return vcs_line(line, kind);
    }
    requirement(line, kind)
}

/// `nombre[extras] especificadores ; marcador` o `nombre @ URL`.
fn requirement(line: &str, kind: DepKind) -> Option<Dependency> {
    let name_end = line
        .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
        .unwrap_or(line.len());
    let name = &line[..name_end];
    if !is_name(name) {
        return None;
    }
    let mut rest = line[name_end..].trim_start();
    if let Some(extras) = rest.strip_prefix('[') {
        rest = extras.split_once(']')?.1.trim_start();
    }
    if let Some(url) = rest.strip_prefix('@') {
        let url = url.split_once(" ;").map_or(url, |(url, _)| url).trim();
        return url_dependency(name, url, kind);
    }
    let specifier = rest
        .split_once(';')
        .map_or(rest, |(specifier, _)| specifier)
        .trim();
    if !specifier.is_empty() && !specifier.starts_with(['=', '<', '>', '!', '~', '(']) {
        return None;
    }
    let PythonSpec { pin, exact } = python_specifier(specifier);
    Some(Dependency {
        name: name.to_string(),
        requirement: (!specifier.is_empty()).then(|| specifier.to_string()),
        kind,
        source: DepSource::Registry,
        pin: Some(pin),
        resolved: exact,
    })
}

/// Un nombre PEP 508: alfanumérico en los dos extremos.
fn is_name(name: &str) -> bool {
    let edge = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    edge(name.chars().next()) && edge(name.chars().next_back())
}

/// Una línea que empieza por un esquema de control de versiones; el nombre sale de
/// `#egg=nombre`.
fn vcs_line(line: &str, kind: DepKind) -> Option<Dependency> {
    let fragment = line.split_once('#')?.1;
    let name = fragment
        .split('&')
        .find_map(|part| part.strip_prefix("egg="))?;
    if !is_name(name) {
        return None;
    }
    url_dependency(name, line, kind)
}

/// Una dependencia por referencia directa. La URL puede llevar credenciales: solo
/// se conserva a qué punto apunta.
fn url_dependency(name: &str, url: &str, kind: DepKind) -> Option<Dependency> {
    let dependency = |source, requirement, pin| Dependency {
        name: name.to_string(),
        requirement,
        kind,
        source,
        pin,
        resolved: None,
    };
    if VCS_SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
        let reference = vcs_reference(url);
        let pin = match reference {
            Some(reference) if is_commit(reference) => Pin::Exact,
            _ => Pin::Any,
        };
        return Some(dependency(
            DepSource::Git,
            reference.map(|reference| format!("ref:{reference}")),
            Some(pin),
        ));
    }
    if url.starts_with("file:")
        || url.starts_with("./")
        || url.starts_with("../")
        || url.starts_with('/')
    {
        return Some(dependency(DepSource::Path, None, None));
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        return Some(dependency(DepSource::Registry, None, Some(Pin::Exact)));
    }
    None
}

/// La rama, etiqueta o confirmación tras la última `@` de la ruta (no la del
/// usuario de la URL).
fn vcs_reference(url: &str) -> Option<&str> {
    let url = url.split('#').next()?;
    let after_scheme = url.split_once("://")?.1;
    let path = after_scheme.split_once('/')?.1;
    let reference = path.rsplit_once('@')?.1;
    (!reference.is_empty()).then_some(reference)
}

fn is_commit(reference: &str) -> bool {
    reference.len() == 40 && reference.bytes().all(|b| b.is_ascii_hexdigit())
}

fn as_table(value: Option<&Value>) -> Option<&Table> {
    value.and_then(Value::as_table)
}

pub fn parse_pyproject(text: &str) -> Result<ParsedManifest, ParseError> {
    let root = crate::cargo::parse_table(text)?;
    let project = as_table(root.get("project"));
    let poetry = as_table(root.get("tool").and_then(|tool| tool.get("poetry")));
    let package = project
        .and_then(|project| project.get("name"))
        .or_else(|| poetry.and_then(|poetry| poetry.get("name")))
        .and_then(Value::as_str)
        .map(String::from);

    let mut found = Vec::new();
    let list = |value: Option<&Value>, kind: DepKind, found: &mut Vec<Dependency>| {
        for item in value.and_then(Value::as_array).into_iter().flatten() {
            // Un elemento que no es texto (`{ include-group = … }`) no es una dependencia.
            if let Some(dependency) = item.as_str().and_then(|line| requirement_line(line, kind)) {
                found.push(dependency);
            }
        }
    };
    if let Some(project) = project {
        list(project.get("dependencies"), DepKind::Runtime, &mut found);
        for extra in as_table(project.get("optional-dependencies"))
            .into_iter()
            .flat_map(Table::values)
        {
            list(Some(extra), DepKind::Optional, &mut found);
        }
    }
    for group in as_table(root.get("dependency-groups"))
        .into_iter()
        .flat_map(Table::values)
    {
        list(Some(group), DepKind::Dev, &mut found);
    }
    if let Some(poetry) = poetry {
        poetry_table(poetry.get("dependencies"), DepKind::Runtime, &mut found);
        poetry_table(poetry.get("dev-dependencies"), DepKind::Dev, &mut found);
        for group in as_table(poetry.get("group"))
            .into_iter()
            .flat_map(Table::values)
        {
            poetry_table(group.get("dependencies"), DepKind::Dev, &mut found);
        }
    }
    list(
        as_table(root.get("build-system")).and_then(|build| build.get("requires")),
        DepKind::Build,
        &mut found,
    );
    Ok(ParsedManifest {
        package,
        declared: finish(found),
        ..ParsedManifest::default()
    })
}

fn poetry_table(value: Option<&Value>, kind: DepKind, found: &mut Vec<Dependency>) {
    let Some(table) = value.and_then(Value::as_table) else {
        return;
    };
    for (name, entry) in table {
        if name.eq_ignore_ascii_case("python") {
            continue;
        }
        found.extend(poetry_entry(name, entry, kind));
    }
}

/// Una dependencia de Poetry: un requisito, una tabla (`git`, `path`, `url`,
/// `version`) o una lista de requisitos alternativos, de la que vale la primera.
fn poetry_entry(name: &str, value: &Value, kind: DepKind) -> Option<Dependency> {
    let dependency = |source, requirement, pin, resolved| Dependency {
        name: name.to_string(),
        requirement,
        kind,
        source,
        pin,
        resolved,
    };
    match value {
        Value::String(constraint) => {
            let PythonSpec { pin, exact } = poetry_constraint(constraint);
            Some(dependency(
                DepSource::Registry,
                (!constraint.trim().is_empty()).then(|| constraint.trim().to_string()),
                Some(pin),
                exact,
            ))
        }
        Value::Array(alternatives) => alternatives
            .iter()
            .find_map(|alternative| poetry_entry(name, alternative, kind)),
        Value::Table(table) => {
            let kind = if kind == DepKind::Runtime
                && table.get("optional") == Some(&Value::Boolean(true))
            {
                DepKind::Optional
            } else {
                kind
            };
            let text = |field: &str| table.get(field).and_then(Value::as_str);
            let mut found = if table.contains_key("path") {
                dependency(DepSource::Path, None, None, None)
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
                dependency(DepSource::Git, requirement, Some(pin), None)
            } else if table.contains_key("url") {
                dependency(DepSource::Registry, None, Some(Pin::Exact), None)
            } else {
                let PythonSpec { pin, exact } = poetry_constraint(text("version")?);
                let requirement = text("version").map(|version| version.trim().to_string());
                dependency(
                    DepSource::Registry,
                    requirement.filter(|r| !r.is_empty()),
                    Some(pin),
                    exact,
                )
            };
            found.kind = kind;
            Some(found)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::{DepErrorReason, DepKind, DepSource, Dependency, Pin};

    fn requirements(text: &str) -> Vec<Dependency> {
        parse_requirements(text).declared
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

    #[test]
    fn req_13_each_line_of_the_spec_example_is_read() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let text = format!(
            "flask==2.3.1\nrequests>=2\nnumpy\nblack~=23.1\n# comentario\n-r otro.txt\n\
             pkg[extra]==1.0 ; python_version < \"3.9\"\n\
             foo @ git+https://example.invalid/o/foo.git@{sha}\n\
             --hash=sha256:abc\n"
        );
        let declared = requirements(&text);
        assert_eq!(
            names(&declared),
            ["black", "flask", "foo", "numpy", "pkg", "requests"]
        );
        let flask = find(&declared, "flask");
        assert_eq!(
            (
                flask.requirement.as_deref(),
                flask.pin,
                flask.resolved.as_deref(),
                flask.kind
            ),
            (
                Some("==2.3.1"),
                Some(Pin::Exact),
                Some("2.3.1"),
                DepKind::Runtime
            )
        );
        assert_eq!(find(&declared, "requests").pin, Some(Pin::Range));
        assert_eq!(find(&declared, "black").pin, Some(Pin::Range));
        let numpy = find(&declared, "numpy");
        assert_eq!(
            (numpy.pin, numpy.requirement.as_deref(), &numpy.resolved),
            (Some(Pin::Any), None, &None)
        );
        // El extra y el marcador de entorno no forman parte del nombre ni del requisito.
        let pkg = find(&declared, "pkg");
        assert_eq!(
            (pkg.requirement.as_deref(), pkg.pin),
            (Some("==1.0"), Some(Pin::Exact))
        );
        let foo = find(&declared, "foo");
        assert_eq!(
            (foo.source, foo.pin, foo.requirement.as_deref()),
            (
                DepSource::Git,
                Some(Pin::Exact),
                Some(format!("ref:{sha}").as_str())
            )
        );
    }

    #[test]
    fn req_13_a_line_continued_with_a_backslash_and_its_hashes_is_one_requirement() {
        let declared = requirements(
            "flask==2.3.1 \\\n    --hash=sha256:aaa \\\n    --hash=sha256:bbb\nrequests==2.0.0\n",
        );
        assert_eq!(names(&declared), ["flask", "requests"]);
        assert_eq!(find(&declared, "flask").resolved.as_deref(), Some("2.3.1"));
    }

    #[test]
    fn req_13_comments_are_cut_but_a_fragment_inside_a_url_is_not_a_comment() {
        let declared = requirements(
            "requests>=2  # por qué\n   # solo comentario\nfoo @ git+https://example.invalid/o/foo.git#egg=foo\n",
        );
        assert_eq!(names(&declared), ["foo", "requests"]);
        assert_eq!(
            find(&declared, "requests").requirement.as_deref(),
            Some(">=2")
        );
        assert_eq!(find(&declared, "foo").source, DepSource::Git);
    }

    #[test]
    fn req_13_options_are_never_dependencies_and_never_leak_their_credentials() {
        let declared = requirements(
            "-r other.txt\n-c constraints.txt\n--index-url https://user:SECRETPASS12@pypi.invalid/simple\n\
             --extra-index-url https://user:SECRETPASS12@pypi.invalid/simple\n-i https://pypi.invalid\n\
             --find-links ./wheels\n--no-binary :all:\n-e .\n-e ./local\nok==1.0\n",
        );
        assert_eq!(names(&declared), ["ok"]);
        assert!(!format!("{declared:?}").contains("SECRETPASS12"));
    }

    #[test]
    fn req_13_spaces_around_the_operator_and_old_style_parentheses_are_accepted() {
        let declared =
            requirements("a >= 1.0\nb == 2.0\nc (>=3)\nd[x,y] ~= 4.1 ; os_name == 'nt'\n");
        assert_eq!(find(&declared, "a").requirement.as_deref(), Some(">= 1.0"));
        assert_eq!(find(&declared, "b").resolved.as_deref(), Some("2.0"));
        assert_eq!(find(&declared, "c").pin, Some(Pin::Range));
        assert_eq!(find(&declared, "d").requirement.as_deref(), Some("~= 4.1"));
    }

    #[test]
    fn req_13_a_direct_reference_is_classified_by_what_it_points_to() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let text = format!(
            "tagged @ git+https://user:SECRETTOKEN12@example.invalid/o/t.git@v1.0\n\
             branchless @ git+https://example.invalid/o/b.git\n\
             sha @ git+ssh://git@example.invalid/o/s.git@{sha}#subdirectory=x\n\
             wheel @ https://user:SECRETPASS12@example.invalid/w-1.0.whl\n\
             local @ file:///src/local\n\
             git+https://example.invalid/o/bare.git#egg=bare\n\
             -e git+https://example.invalid/o/edit.git@main#egg=edit\n\
             https://example.invalid/nameless.whl\n./nameless.whl\n"
        );
        let declared = requirements(&text);
        assert_eq!(
            names(&declared),
            [
                "bare",
                "branchless",
                "edit",
                "local",
                "sha",
                "tagged",
                "wheel"
            ]
        );
        let tagged = find(&declared, "tagged");
        assert_eq!(
            (tagged.source, tagged.pin, tagged.requirement.as_deref()),
            (DepSource::Git, Some(Pin::Any), Some("ref:v1.0"))
        );
        let branchless = find(&declared, "branchless");
        assert_eq!(
            (branchless.pin, &branchless.requirement),
            (Some(Pin::Any), &None)
        );
        let sha_dep = find(&declared, "sha");
        assert_eq!(
            (sha_dep.pin, sha_dep.requirement.as_deref()),
            (Some(Pin::Exact), Some(format!("ref:{sha}").as_str()))
        );
        let wheel = find(&declared, "wheel");
        assert_eq!(
            (wheel.source, wheel.pin, &wheel.requirement),
            (DepSource::Registry, Some(Pin::Exact), &None)
        );
        let local = find(&declared, "local");
        assert_eq!((local.source, local.pin), (DepSource::Path, None));
        assert_eq!(find(&declared, "bare").source, DepSource::Git);
        assert_eq!(
            find(&declared, "edit").requirement.as_deref(),
            Some("ref:main")
        );
        let shown = format!("{declared:?}");
        assert!(!shown.contains("SECRETTOKEN12") && !shown.contains("SECRETPASS12"));
        assert!(!shown.contains("example.invalid"));
    }

    #[test]
    fn req_13_a_direct_reference_to_a_path_is_local_in_each_of_its_forms() {
        let declared = requirements("a @ file:///src/a\nb @ ./b\nc @ ../c\nd @ /abs/d\n");
        for name in ["a", "b", "c", "d"] {
            let dep = find(&declared, name);
            assert_eq!(
                (dep.source, dep.pin, &dep.requirement),
                (DepSource::Path, None, &None),
                "{name}"
            );
        }
        // Una referencia que no es de ningún tipo conocido no es una dependencia.
        assert!(requirements("e @ ftp://example.invalid/e.whl\n").is_empty());
    }

    #[test]
    fn req_13_only_a_full_commit_hash_fixes_a_vcs_reference() {
        let at = |reference: &str| {
            let declared = requirements(&format!(
                "x @ git+https://example.invalid/o/x.git@{reference}\n"
            ));
            find(&declared, "x").pin
        };
        assert_eq!(
            at("0123456789abcdef0123456789abcdef01234567"),
            Some(Pin::Exact)
        );
        assert_eq!(at("abc1234"), Some(Pin::Any));
        assert_eq!(at(&"z".repeat(40)), Some(Pin::Any));
        assert_eq!(at(&"a".repeat(41)), Some(Pin::Any));
    }

    #[test]
    fn req_13_poetry_empty_constraints_and_optional_flags_in_other_sections() {
        let parsed = pyproject(
            r#"
[tool.poetry.dependencies]
empty = ""
empty-table = { version = "" }
not-optional = { version = "^1", optional = false }

[tool.poetry.dev-dependencies]
dev-optional = { version = "^1", optional = true }
"#,
        );
        let d = &parsed.declared;
        for name in ["empty", "empty-table"] {
            let dep = find(d, name);
            assert_eq!(
                (dep.pin, &dep.requirement),
                (Some(Pin::Any), &None),
                "{name}"
            );
        }
        assert_eq!(find(d, "not-optional").kind, DepKind::Runtime);
        assert_eq!(find(d, "dev-optional").kind, DepKind::Dev);
    }

    #[test]
    fn req_13_the_same_name_written_differently_is_reported_once() {
        let declared = requirements("Flask==1.0\nflask>=2\nmy_pkg==1\nmy-pkg==2\nMy.Pkg==3\n");
        assert_eq!(names(&declared), ["Flask", "my_pkg"]);
        assert_eq!(find(&declared, "Flask").resolved.as_deref(), Some("1.0"));
    }

    #[test]
    fn req_13_lines_that_are_not_requirements_are_skipped() {
        let declared =
            requirements("==1.0\nfoo.\n-bad\n!!!\n   \nrandom words here\n9lives==1\nok\n");
        assert_eq!(names(&declared), ["9lives", "ok"]);
    }

    #[test]
    fn req_13_windows_line_endings_and_a_byte_order_mark_are_accepted() {
        let declared = requirements("\u{feff}a==1\r\nb>=2\r\n");
        assert_eq!(names(&declared), ["a", "b"]);
        assert!(requirements("").is_empty());
        assert!(requirements("\n\n  \n").is_empty());
    }

    #[test]
    fn req_13_a_requirements_file_has_no_package_name() {
        let manifest = parse_requirements("a==1\n");
        assert_eq!(manifest.package, None);
        assert!(manifest.inherited.is_empty() && manifest.workspace.is_empty());
    }

    fn pyproject(text: &str) -> ParsedManifest {
        parse_pyproject(text).unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn kinds(declared: &[Dependency]) -> Vec<(&str, DepKind)> {
        declared.iter().map(|d| (d.name.as_str(), d.kind)).collect()
    }

    #[test]
    fn req_13_pep_621_dependencies_optional_groups_and_build_requirements_are_read() {
        let parsed = pyproject(
            r#"
[build-system]
requires = ["setuptools>=61", "wheel"]
build-backend = "setuptools.build_meta"

[project]
name = "app"
dependencies = ["requests>=2", "flask==2.3.1", "numpy"]

[project.optional-dependencies]
docs = ["sphinx>=5"]
test = ["pytest==7.0.0", "requests>=2.1"]

[dependency-groups]
dev = ["ruff", { include-group = "test" }]
test = ["coverage~=7.0"]
"#,
        );
        assert_eq!(parsed.package.as_deref(), Some("app"));
        assert_eq!(
            kinds(&parsed.declared),
            [
                ("flask", DepKind::Runtime),
                ("numpy", DepKind::Runtime),
                ("requests", DepKind::Runtime),
                ("pytest", DepKind::Optional),
                ("requests", DepKind::Optional),
                ("sphinx", DepKind::Optional),
                ("coverage", DepKind::Dev),
                ("ruff", DepKind::Dev),
                ("setuptools", DepKind::Build),
                ("wheel", DepKind::Build),
            ]
        );
        assert_eq!(
            find(&parsed.declared, "flask").resolved.as_deref(),
            Some("2.3.1")
        );
        assert_eq!(find(&parsed.declared, "numpy").pin, Some(Pin::Any));
    }

    #[test]
    fn req_13_poetry_dependencies_groups_and_table_forms_are_read() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let parsed = pyproject(&format!(
            r#"
[tool.poetry]
name = "poet"

[tool.poetry.dependencies]
python = "^3.11"
requests = "^2.28"
pinned = "1.2.3"
exact = "==4.5.6"
wild = "*"
ranged = ">=1,<2"
optional-one = {{ version = "^1", optional = true }}
from-git = {{ git = "https://user:SECRETTOKEN12@example.invalid/o/g.git", rev = "{sha}" }}
by-branch = {{ git = "https://example.invalid/o/b.git", branch = "main" }}
local = {{ path = "../local" }}
from-url = {{ url = "https://example.invalid/u-1.0.whl" }}
multi = [{{ version = "^1", python = "<3.9" }}, {{ version = "^2", python = ">=3.9" }}]

[tool.poetry.dev-dependencies]
old-dev = "^1"

[tool.poetry.group.test.dependencies]
pytest = "^7"
"#
        ));
        assert_eq!(parsed.package.as_deref(), Some("poet"));
        let d = &parsed.declared;
        assert!(d.iter().all(|dep| dep.name != "python"));
        assert_eq!(find(d, "requests").pin, Some(Pin::Range));
        let pinned = find(d, "pinned");
        assert_eq!(
            (pinned.pin, pinned.resolved.as_deref()),
            (Some(Pin::Exact), Some("1.2.3"))
        );
        let exact = find(d, "exact");
        assert_eq!(
            (exact.pin, exact.resolved.as_deref()),
            (Some(Pin::Exact), Some("4.5.6"))
        );
        assert_eq!(find(d, "wild").pin, Some(Pin::Any));
        assert_eq!(find(d, "ranged").pin, Some(Pin::Range));
        assert_eq!(find(d, "optional-one").kind, DepKind::Optional);
        let from_git = find(d, "from-git");
        assert_eq!(
            (
                from_git.source,
                from_git.pin,
                from_git.requirement.as_deref()
            ),
            (
                DepSource::Git,
                Some(Pin::Exact),
                Some(format!("rev:{sha}").as_str())
            )
        );
        assert_eq!(find(d, "by-branch").pin, Some(Pin::Any));
        assert_eq!(
            (find(d, "local").source, find(d, "local").pin),
            (DepSource::Path, None)
        );
        assert_eq!(find(d, "from-url").pin, Some(Pin::Exact));
        assert_eq!(find(d, "multi").pin, Some(Pin::Range));
        assert_eq!(find(d, "old-dev").kind, DepKind::Dev);
        assert_eq!(find(d, "pytest").kind, DepKind::Dev);
        assert!(!format!("{parsed:?}").contains("SECRETTOKEN12"));
        assert!(!format!("{parsed:?}").contains("example.invalid"));
    }

    #[test]
    fn req_13_the_same_dependency_in_pep_621_and_poetry_is_reported_once_per_kind() {
        let parsed = pyproject(
            "[project]\ndependencies = [\"requests>=2\"]\n[tool.poetry.dependencies]\nrequests = \"^2\"\nother = \"1\"\n",
        );
        assert_eq!(
            kinds(&parsed.declared),
            [("other", DepKind::Runtime), ("requests", DepKind::Runtime)]
        );
        assert_eq!(
            find(&parsed.declared, "requests").requirement.as_deref(),
            Some(">=2")
        );
    }

    #[test]
    fn req_13_a_pyproject_without_dependencies_is_valid() {
        let parsed = pyproject("");
        assert!(parsed.declared.is_empty());
        assert_eq!(parsed.package, None);
        let parsed = pyproject("[project]\nname = \"x\"\n[tool.black]\nline-length = 88\n");
        assert_eq!(parsed.package.as_deref(), Some("x"));
        assert!(parsed.declared.is_empty());
    }

    #[test]
    fn req_13_entries_with_the_wrong_type_are_skipped_without_failing() {
        let parsed = pyproject(
            "[project]\ndependencies = [\"ok==1\", 5, {a = 1}]\noptional-dependencies = 3\n[tool.poetry.dependencies]\nweird = 5\nfine = \"1\"\n",
        );
        assert_eq!(names(&parsed.declared), ["fine", "ok"]);
        let parsed = pyproject("[project]\ndependencies = 5\n[tool.poetry]\ndependencies = []\n");
        assert!(parsed.declared.is_empty());
    }

    #[test]
    fn req_13_a_broken_pyproject_is_malformed_with_its_position_and_no_text() {
        let secret = "ZXCVBNMASDFGHJKL";
        let error = parse_pyproject(&format!("[project]\nname = \"{secret}\ndependencies = [\n"))
            .unwrap_err();
        assert_eq!(error.reason, DepErrorReason::Malformed);
        assert!(error.line.is_some() && error.column.is_some());
        assert!(!format!("{error:?}").contains(secret));
    }

    proptest::proptest! {
        #[test]
        fn req_13_the_python_readers_never_panic_on_arbitrary_text(text in "\\PC{0,300}") {
            let _ = parse_requirements(&text);
            let _ = parse_pyproject(&text);
        }

        #[test]
        fn req_13_the_python_readers_never_panic_on_text_that_looks_like_a_requirements_file(
            text in "([a-zA-Z0-9._\\-\\[\\]=<>!~@:;/#,() \\\\\\n]|git\\+|https://|--hash=){0,200}",
        ) {
            let _ = parse_requirements(&text);
            let _ = parse_pyproject(&text);
        }
    }
}
