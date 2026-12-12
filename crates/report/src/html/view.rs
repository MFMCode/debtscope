//! El JSON de `analyze` leído y validado: solo lo que necesita el HTML.
//!
//! El JSON es el contrato (ADR-0004): no se usan los tipos de `core`, de modo que un
//! cambio de esquema da un error claro y no un informe a medias. Ningún error lleva el valor
//! que lo causó (podría ser un secreto o texto del repositorio): solo la ruta del campo.

use std::fmt;

use serde_json::Value;

/// La versión del esquema que se sabe dibujar.
pub const SUPPORTED_SCHEMA: u64 = 4;

/// Por qué no se puede dibujar un informe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlError {
    /// Ruta del campo (`files[3].path`) o `$` para el documento entero.
    pub path: String,
    pub cause: Cause,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// No es JSON; como mucho se dice dónde falló.
    InvalidJson {
        line: usize,
        column: usize,
    },
    UnsupportedVersion(Option<u64>),
    Missing,
    WrongType(&'static str),
}

impl fmt::Display for HtmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.cause {
            Cause::InvalidJson { line, column } => {
                write!(f, "not valid JSON (line {line}, column {column})")
            }
            Cause::UnsupportedVersion(Some(version)) => write!(
                f,
                "unsupported schema_version {version} (this version reads {SUPPORTED_SCHEMA})"
            ),
            Cause::UnsupportedVersion(None) => write!(
                f,
                "schema_version is missing (this version reads {SUPPORTED_SCHEMA})"
            ),
            Cause::Missing => write!(f, "{}: missing", self.path),
            Cause::WrongType(expected) => write!(f, "{}: expected {expected}", self.path),
        }
    }
}

impl std::error::Error for HtmlError {}

type Res<T> = Result<T, HtmlError>;

/// Una ruta de campo hija.
fn child(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}

fn shown(path: &str) -> String {
    if path.is_empty() {
        "$".to_string()
    } else {
        path.to_string()
    }
}

/// Un valor del JSON con su ruta, para que los errores digan dónde.
struct Node<'a> {
    value: &'a Value,
    path: String,
}

impl<'a> Node<'a> {
    fn root(value: &'a Value) -> Self {
        Self {
            value,
            path: String::new(),
        }
    }

    fn err(&self, cause: Cause) -> HtmlError {
        HtmlError {
            path: shown(&self.path),
            cause,
        }
    }

    fn get(&self, key: &str) -> Res<Node<'a>> {
        let object = self
            .value
            .as_object()
            .ok_or_else(|| self.err(Cause::WrongType("an object")))?;
        let path = child(&self.path, key);
        match object.get(key) {
            Some(value) => Ok(Node { value, path }),
            None => Err(HtmlError {
                path,
                cause: Cause::Missing,
            }),
        }
    }

    /// El campo si existe y no es `null`.
    fn opt(&self, key: &str) -> Res<Option<Node<'a>>> {
        let object = self
            .value
            .as_object()
            .ok_or_else(|| self.err(Cause::WrongType("an object")))?;
        Ok(object.get(key).filter(|v| !v.is_null()).map(|value| Node {
            value,
            path: child(&self.path, key),
        }))
    }

    fn string(&self) -> Res<String> {
        self.value
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| self.err(Cause::WrongType("a string")))
    }

    fn u64(&self) -> Res<u64> {
        self.value
            .as_u64()
            .ok_or_else(|| self.err(Cause::WrongType("a non-negative integer")))
    }

    fn f64(&self) -> Res<f64> {
        self.value
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or_else(|| self.err(Cause::WrongType("a finite number")))
    }

    fn bool(&self) -> Res<bool> {
        self.value
            .as_bool()
            .ok_or_else(|| self.err(Cause::WrongType("a boolean")))
    }

    fn items(&self) -> Res<Vec<Node<'a>>> {
        let array = self
            .value
            .as_array()
            .ok_or_else(|| self.err(Cause::WrongType("an array")))?;
        Ok(array
            .iter()
            .enumerate()
            .map(|(i, value)| Node {
                value,
                path: format!("{}[{i}]", self.path),
            })
            .collect())
    }

    fn strings(&self, key: &str) -> Res<String> {
        self.get(key)?.string()
    }

    fn count(&self, key: &str) -> Res<u64> {
        self.get(key)?.u64()
    }

    fn list<T>(&self, key: &str, read: impl Fn(&Node<'a>) -> Res<T>) -> Res<Vec<T>> {
        self.get(key)?.items()?.iter().map(read).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplexitySummary {
    pub structural_files: u64,
    pub approximate_files: u64,
    pub structural_percent: f64,
    pub partial_files: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub files: u64,
    pub skipped_files: u64,
    pub unrecognized_files: u64,
    pub code: u64,
    pub comments: u64,
    pub blank: u64,
    pub complexity: ComplexitySummary,
}

/// Una fila de lenguaje o de carpeta.
#[derive(Debug, Clone, PartialEq)]
pub struct Counted {
    /// El nombre del lenguaje o la ruta de la carpeta.
    pub name: String,
    pub files: u64,
    pub code: u64,
    pub comments: u64,
    pub blank: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileRow {
    pub path: String,
    pub language: String,
    pub code: u64,
    pub generated: bool,
    /// `structural` o `approximate`, y su valor, si el archivo tiene complejidad.
    pub complexity: Option<(String, u64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopFunction {
    pub path: String,
    pub name: String,
    pub line: u64,
    pub value: u64,
    /// Ausente en `<module>`, que no es un bloque contiguo (`core::complexity`).
    pub lines: Option<u64>,
    pub max_nesting: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dependency {
    pub name: String,
    pub requirement: Option<String>,
    pub kind: String,
    pub source: String,
    pub pin: Option<String>,
    pub resolved: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub path: String,
    pub ecosystem: String,
    pub partial: bool,
    pub lockfile: Option<String>,
    pub declared: Vec<Dependency>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Duplicate {
    pub name: String,
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lockfile {
    pub path: String,
    pub ecosystem: String,
    pub packages: u64,
    pub duplicates: Vec<Duplicate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepError {
    pub path: String,
    pub reason: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EcosystemRow {
    pub ecosystem: String,
    pub manifests: u64,
    pub declared: u64,
    pub exact: u64,
    pub range: u64,
    pub any: u64,
    pub locked: u64,
    pub unpinned_without_lock: u64,
    pub locked_packages: u64,
    pub duplicates: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dependencies {
    pub manifests: Vec<Manifest>,
    pub lockfiles: Vec<Lockfile>,
    pub errors: Vec<DepError>,
    pub ecosystems: Vec<EcosystemRow>,
    pub error_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub rule: String,
    pub confidence: String,
    pub path: String,
    pub line: u64,
    pub masked: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Secrets {
    pub total: u64,
    pub high: u64,
    pub medium: u64,
    pub low: u64,
    pub suppressed: u64,
    pub files_scanned: u64,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub id: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hygiene {
    pub earned: u64,
    pub possible: u64,
    pub percent: f64,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub since: String,
    pub until: String,
    pub reason: String,
    pub half_life_days: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Commits {
    pub used: u64,
    pub discarded_too_large: u64,
    pub max_files_per_commit: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Quadrants {
    pub hotspot: u64,
    pub active_simple: u64,
    pub complex_stable: u64,
    pub stable: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hotspot {
    pub complexity_kind: String,
    pub complexity_value: u64,
    pub score: f64,
    pub quadrant: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileHistory {
    pub path: String,
    pub commits: u64,
    pub churn: f64,
    /// Ausente si en la ventana solo tocaron el archivo bots, que no cuentan (REQ-08).
    pub authors: Option<FileAuthors>,
    /// Ausente en los archivos de datos (sin complejidad).
    pub hotspot: Option<Hotspot>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileAuthors {
    pub count: u64,
    pub top: String,
    pub top_share: f64,
    pub bus_factor: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Author {
    pub name: String,
    pub commits: u64,
    pub files: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub a: String,
    pub b: String,
    pub shared: u64,
    pub degree: f64,
    pub cross_directory: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryView {
    pub window: Window,
    pub commits: Commits,
    pub quadrants: Quadrants,
    pub files: Vec<FileHistory>,
    pub authors_total: u64,
    pub authors: Vec<Author>,
    pub pairs_total: u64,
    pub pairs: Vec<Pair>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum History {
    Unavailable { reason: String },
    Available(Box<HistoryView>),
}

/// El informe entero.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub tool: Tool,
    pub summary: Summary,
    pub languages: Vec<Counted>,
    pub directories: Vec<Counted>,
    pub files: Vec<FileRow>,
    pub top_functions: Vec<TopFunction>,
    pub markers: Vec<Marker>,
    pub skipped: Vec<Skipped>,
    pub dependencies: Dependencies,
    pub secrets: Secrets,
    pub hygiene: Hygiene,
    pub history: History,
}

impl View {
    /// Lee y valida el JSON de `analyze`.
    pub fn parse(json: &str) -> Result<Self, HtmlError> {
        let value: Value = serde_json::from_str(json).map_err(|error| HtmlError {
            path: "$".to_string(),
            cause: Cause::InvalidJson {
                line: error.line(),
                column: error.column(),
            },
        })?;
        let root = Node::root(&value);
        let version = value.get("schema_version").and_then(Value::as_u64);
        if version != Some(SUPPORTED_SCHEMA) {
            if !value.is_object() {
                return Err(root.err(Cause::WrongType("an object")));
            }
            return Err(HtmlError {
                path: "schema_version".to_string(),
                cause: Cause::UnsupportedVersion(version),
            });
        }
        Ok(Self {
            tool: read_tool(&root.get("tool")?)?,
            summary: read_summary(&root.get("summary")?)?,
            languages: root.list("languages", read_counted_language)?,
            directories: root.list("directories", read_counted_directory)?,
            files: root.list("files", read_file)?,
            top_functions: root.list("top_functions", read_top_function)?,
            markers: root.list("markers", |n| {
                Ok(Marker {
                    kind: n.strings("kind")?,
                })
            })?,
            skipped: root.list("skipped", |n| {
                Ok(Skipped {
                    path: n.strings("path")?,
                    reason: n.strings("reason")?,
                })
            })?,
            dependencies: read_dependencies(&root.get("dependencies")?)?,
            secrets: read_secrets(&root.get("secrets")?)?,
            hygiene: read_hygiene(&root.get("hygiene")?)?,
            history: read_history(&root.get("history")?)?,
        })
    }
}

fn read_tool(n: &Node<'_>) -> Res<Tool> {
    Ok(Tool {
        name: n.strings("name")?,
        version: n.strings("version")?,
    })
}

fn read_summary(n: &Node<'_>) -> Res<Summary> {
    let c = n.get("complexity")?;
    Ok(Summary {
        files: n.count("files")?,
        skipped_files: n.count("skipped_files")?,
        unrecognized_files: n.count("unrecognized_files")?,
        code: n.count("code")?,
        comments: n.count("comments")?,
        blank: n.count("blank")?,
        complexity: ComplexitySummary {
            structural_files: c.count("structural_files")?,
            approximate_files: c.count("approximate_files")?,
            structural_percent: c.get("structural_percent")?.f64()?,
            partial_files: c.count("partial_files")?,
        },
    })
}

fn read_counted(n: &Node<'_>, name_key: &str) -> Res<Counted> {
    Ok(Counted {
        name: n.strings(name_key)?,
        files: n.count("files")?,
        code: n.count("code")?,
        comments: n.count("comments")?,
        blank: n.count("blank")?,
    })
}

fn read_counted_language(n: &Node<'_>) -> Res<Counted> {
    read_counted(n, "name")
}

fn read_counted_directory(n: &Node<'_>) -> Res<Counted> {
    read_counted(n, "path")
}

fn read_file(n: &Node<'_>) -> Res<FileRow> {
    let complexity = match n.opt("complexity")? {
        Some(c) => Some((c.strings("kind")?, c.count("value")?)),
        None => None,
    };
    Ok(FileRow {
        path: n.strings("path")?,
        language: n.strings("language")?,
        code: n.count("code")?,
        generated: match n.opt("generated")? {
            Some(g) => g.bool()?,
            None => false,
        },
        complexity,
    })
}

fn read_top_function(n: &Node<'_>) -> Res<TopFunction> {
    Ok(TopFunction {
        path: n.strings("path")?,
        name: n.strings("name")?,
        line: n.count("line")?,
        value: n.count("value")?,
        lines: n.opt("lines")?.map(|v| v.u64()).transpose()?,
        max_nesting: n.count("max_nesting")?,
    })
}

fn opt_string(n: &Node<'_>, key: &str) -> Res<Option<String>> {
    n.opt(key)?.map(|v| v.string()).transpose()
}

fn read_dependencies(n: &Node<'_>) -> Res<Dependencies> {
    let summary = n.get("summary")?;
    Ok(Dependencies {
        manifests: n.list("manifests", |m| {
            Ok(Manifest {
                path: m.strings("path")?,
                ecosystem: m.strings("ecosystem")?,
                partial: m.get("partial")?.bool()?,
                lockfile: opt_string(m, "lockfile")?,
                declared: m.list("declared", |d| {
                    Ok(Dependency {
                        name: d.strings("name")?,
                        requirement: opt_string(d, "requirement")?,
                        kind: d.strings("kind")?,
                        source: d.strings("source")?,
                        pin: opt_string(d, "pin")?,
                        resolved: opt_string(d, "resolved")?,
                    })
                })?,
            })
        })?,
        lockfiles: n.list("lockfiles", |l| {
            Ok(Lockfile {
                path: l.strings("path")?,
                ecosystem: l.strings("ecosystem")?,
                packages: l.count("packages")?,
                duplicates: l.list("duplicates", |d| {
                    Ok(Duplicate {
                        name: d.strings("name")?,
                        versions: d
                            .get("versions")?
                            .items()?
                            .iter()
                            .map(Node::string)
                            .collect::<Res<_>>()?,
                    })
                })?,
            })
        })?,
        errors: n.list("errors", |e| {
            Ok(DepError {
                path: e.strings("path")?,
                reason: e.strings("reason")?,
                detail: opt_string(e, "detail")?,
            })
        })?,
        ecosystems: summary.list("ecosystems", |e| {
            Ok(EcosystemRow {
                ecosystem: e.strings("ecosystem")?,
                manifests: e.count("manifests")?,
                declared: e.count("declared")?,
                exact: e.count("exact")?,
                range: e.count("range")?,
                any: e.count("any")?,
                locked: e.count("locked")?,
                unpinned_without_lock: e.count("unpinned_without_lock")?,
                locked_packages: e.count("locked_packages")?,
                duplicates: e.count("duplicates")?,
            })
        })?,
        error_count: summary.count("errors")?,
    })
}

fn read_secrets(n: &Node<'_>) -> Res<Secrets> {
    let s = n.get("summary")?;
    Ok(Secrets {
        total: s.count("total")?,
        high: s.count("high")?,
        medium: s.count("medium")?,
        low: s.count("low")?,
        suppressed: s.count("suppressed")?,
        files_scanned: s.count("files_scanned")?,
        findings: n.list("findings", |f| {
            Ok(Finding {
                rule: f.strings("rule")?,
                confidence: f.strings("confidence")?,
                path: f.strings("path")?,
                line: f.count("line")?,
                masked: f.strings("masked")?,
            })
        })?,
    })
}

fn read_hygiene(n: &Node<'_>) -> Res<Hygiene> {
    Ok(Hygiene {
        earned: n.count("earned")?,
        possible: n.count("possible")?,
        percent: n.get("percent")?.f64()?,
        checks: n.list("checks", |c| {
            Ok(Check {
                id: c.strings("id")?,
                status: c.strings("status")?,
                detail: c.strings("detail")?,
            })
        })?,
    })
}

fn read_history(n: &Node<'_>) -> Res<History> {
    let status = n.strings("status")?;
    if status == "unavailable" {
        return Ok(History::Unavailable {
            reason: n.strings("reason")?,
        });
    }
    let w = n.get("window")?;
    let c = n.get("commits")?;
    let q = n.get("quadrants")?;
    let a = n.get("authors")?;
    let k = n.get("coupling")?;
    Ok(History::Available(Box::new(HistoryView {
        window: Window {
            since: w.strings("since")?,
            until: w.strings("until")?,
            reason: w.strings("reason")?,
            half_life_days: w.get("half_life_days")?.f64()?,
        },
        commits: Commits {
            used: c.count("used")?,
            discarded_too_large: c.count("discarded_too_large")?,
            max_files_per_commit: c.count("max_files_per_commit")?,
        },
        quadrants: Quadrants {
            hotspot: q.count("hotspot")?,
            active_simple: q.count("active_simple")?,
            complex_stable: q.count("complex_stable")?,
            stable: q.count("stable")?,
        },
        files: n.list("files", read_file_history)?,
        authors_total: a.count("total")?,
        authors: a.list("top", |x| {
            Ok(Author {
                name: x.strings("name")?,
                commits: x.count("commits")?,
                files: x.count("files")?,
            })
        })?,
        pairs_total: k.count("pairs_total")?,
        pairs: k.list("pairs", |p| {
            Ok(Pair {
                a: p.strings("a")?,
                b: p.strings("b")?,
                shared: p.count("shared")?,
                degree: p.get("degree")?.f64()?,
                cross_directory: p.get("cross_directory")?.bool()?,
            })
        })?,
    })))
}

fn read_file_history(f: &Node<'_>) -> Res<FileHistory> {
    let authors = match f.opt("authors")? {
        Some(a) => Some(FileAuthors {
            count: a.count("count")?,
            top: a.strings("top")?,
            top_share: a.get("top_share")?.f64()?,
            bus_factor: a.count("bus_factor")?,
        }),
        None => None,
    };
    let hotspot = match f.opt("hotspot")? {
        Some(h) => {
            let c = h.get("complexity")?;
            Some(Hotspot {
                complexity_kind: c.strings("kind")?,
                complexity_value: c.count("value")?,
                score: h.get("score")?.f64()?,
                quadrant: h.strings("quadrant")?,
                reason: h.strings("reason")?,
            })
        }
        None => None,
    };
    Ok(FileHistory {
        path: f.strings("path")?,
        commits: f.count("commits")?,
        churn: f.get("churn")?.f64()?,
        authors,
        hotspot,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{empty, full, sample};
    use crate::json::JsonReporter;
    use debtscope_core::Reporter;
    use serde_json::json;

    fn json_of(report: &debtscope_core::Report) -> String {
        JsonReporter.render(report).unwrap()
    }

    fn full_json() -> String {
        json_of(&full())
    }

    #[test]
    fn req_17_the_json_of_a_full_report_is_read_with_every_block() {
        let view = View::parse(&full_json()).unwrap();
        assert_eq!(view.tool.name, "debtscope");
        assert_eq!(view.summary.files, 4);
        assert_eq!(view.languages.len(), 3);
        assert_eq!(view.files.len(), 4);
        assert_eq!(view.dependencies.manifests.len(), 3);
        assert_eq!(view.dependencies.lockfiles[0].duplicates[0].name, "syn");
        assert_eq!(view.secrets.total, 3);
        assert_eq!(view.secrets.findings[1].masked, "ghp_…[40]");
        assert_eq!(view.hygiene.checks.len(), 9);
        let History::Available(history) = &view.history else {
            panic!("la muestra tiene historia");
        };
        assert!(!history.files.is_empty());
        assert!(history.files.iter().any(|f| f.hotspot.is_some()));
        assert_eq!(history.authors_total, 2);
    }

    #[test]
    fn req_17_a_report_without_history_and_an_empty_one_are_read() {
        let view = View::parse(&json_of(&sample())).unwrap();
        assert!(matches!(view.history, History::Unavailable { .. }));
        let view = View::parse(&json_of(&empty())).unwrap();
        assert!(view.files.is_empty() && view.dependencies.manifests.is_empty());
        assert_eq!(view.secrets.files_scanned, 0);
    }

    #[test]
    fn req_17_invalid_json_says_only_where_and_never_quotes_the_text() {
        for text in ["", "{", "not json", "{\"a\": SENTINEL_VALUE}", "[1, 2"] {
            let error = View::parse(text).unwrap_err();
            assert!(matches!(error.cause, Cause::InvalidJson { .. }), "{text}");
            let shown = error.to_string();
            assert!(shown.starts_with("not valid JSON (line "), "{shown}");
            assert!(!shown.contains("SENTINEL"), "{shown}");
        }
    }

    #[test]
    fn req_17_only_the_current_schema_version_is_read() {
        let mut value: Value = serde_json::from_str(&full_json()).unwrap();
        for version in [json!(3), json!(5), json!(0), json!("4"), json!(null)] {
            value["schema_version"] = version;
            let error = View::parse(&value.to_string()).unwrap_err();
            assert!(
                matches!(error.cause, Cause::UnsupportedVersion(_)),
                "{error}"
            );
        }
        value.as_object_mut().unwrap().remove("schema_version");
        let error = View::parse(&value.to_string()).unwrap_err();
        assert_eq!(error.cause, Cause::UnsupportedVersion(None));
        assert!(error.to_string().contains("this version reads 4"));
        let three = View::parse("{\"schema_version\": 3}").unwrap_err();
        assert!(three.to_string().contains("unsupported schema_version 3"));
    }

    #[test]
    fn req_17_a_document_that_is_not_an_object_is_a_wrong_type() {
        for text in ["[]", "1", "\"x\"", "null", "true"] {
            let error = View::parse(text).unwrap_err();
            assert!(
                matches!(
                    error.cause,
                    Cause::WrongType(_) | Cause::UnsupportedVersion(_)
                ),
                "{text}: {error}"
            );
        }
    }

    /// Cada ruta del documento: claves y posiciones.
    fn paths(value: &Value, at: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
        out.push(at.clone());
        match value {
            Value::Object(map) => {
                for (key, child) in map {
                    at.push(key.clone());
                    paths(child, at, out);
                    at.pop();
                }
            }
            Value::Array(items) => {
                for (i, child) in items.iter().enumerate() {
                    at.push(format!("[{i}]"));
                    paths(child, at, out);
                    at.pop();
                }
            }
            _ => {}
        }
    }

    fn shown_path(at: &[String]) -> String {
        let mut out = String::new();
        for part in at {
            if !(part.starts_with('[') || out.is_empty()) {
                out.push('.');
            }
            out.push_str(part);
        }
        out
    }

    fn target<'a>(value: &'a mut Value, at: &[String]) -> &'a mut Value {
        let mut current = value;
        for part in at {
            current = if let Some(index) = part.strip_prefix('[') {
                let index: usize = index.trim_end_matches(']').parse().unwrap();
                &mut current[index]
            } else {
                &mut current[part.as_str()]
            };
        }
        current
    }

    #[test]
    fn req_17_a_field_of_the_wrong_type_is_an_error_at_that_field_and_never_a_panic() {
        let original: Value = serde_json::from_str(&full_json()).unwrap();
        let mut all = Vec::new();
        paths(&original, &mut Vec::new(), &mut all);
        let mut errors = 0;
        for at in all.iter().filter(|at| !at.is_empty()) {
            for wrong in [
                json!([]),
                json!({}),
                json!("SENTINEL"),
                json!(-1.5),
                json!(true),
            ] {
                let mut value = original.clone();
                *target(&mut value, at) = wrong;
                if let Err(error) = View::parse(&value.to_string()) {
                    errors += 1;
                    let here = shown_path(at);
                    // Un `{}` en su lugar deja sin campos al objeto: el error es el del
                    // primer campo que falta, dentro de él.
                    let inside = error.cause == Cause::Missing && error.path.starts_with(&here);
                    assert!(error.path == here || inside, "{error} en {here}");
                    assert!(!error.to_string().contains("SENTINEL"), "{error}");
                }
            }
        }
        // La mayoría de los campos se leen: la prueba no puede pasar sin errores.
        assert!(errors > 400, "{errors}");
    }

    #[test]
    fn req_17_a_missing_field_is_reported_with_its_path_in_every_block() {
        let original: Value = serde_json::from_str(&full_json()).unwrap();
        let mut all = Vec::new();
        paths(&original, &mut Vec::new(), &mut all);
        let mut missing = 0;
        for at in all
            .iter()
            .filter(|at| at.last().is_some_and(|l| !l.starts_with('[')))
        {
            let mut value = original.clone();
            let (key, parent) = at.split_last().unwrap();
            target(&mut value, parent)
                .as_object_mut()
                .unwrap()
                .remove(key);
            if let Err(error) = View::parse(&value.to_string())
                && error.cause == Cause::Missing
            {
                missing += 1;
                assert_eq!(error.path, shown_path(at));
                assert_eq!(error.to_string(), format!("{}: missing", shown_path(at)));
            }
        }
        assert!(missing > 150, "{missing}");
        // Un bloque entero ausente.
        for block in [
            "tool",
            "summary",
            "languages",
            "dependencies",
            "secrets",
            "hygiene",
            "history",
        ] {
            let mut value = original.clone();
            value.as_object_mut().unwrap().remove(block);
            assert_eq!(View::parse(&value.to_string()).unwrap_err().path, block);
        }
    }

    #[test]
    fn req_17_optional_fields_may_be_absent_or_null() {
        let mut value: Value = serde_json::from_str(&full_json()).unwrap();
        value["dependencies"]["manifests"][0]["lockfile"] = json!(null);
        value["dependencies"]["manifests"][0]["declared"][0]["pin"] = json!(null);
        assert!(View::parse(&value.to_string()).is_ok());
        let history = &mut value["history"]["files"][0];
        history.as_object_mut().unwrap().remove("hotspot");
        assert!(View::parse(&value.to_string()).is_ok());
    }

    fn schema() -> jsonschema::Validator {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/report-schema.json");
        let text = std::fs::read_to_string(&path).unwrap();
        jsonschema::validator_for(&serde_json::from_str::<Value>(&text).unwrap()).unwrap()
    }

    /// El contrato del HTML es el esquema publicado (ADR-0004 y ADR-0011): todo JSON que
    /// lo cumple se puede convertir en informe. Se quita cada campo del informe completo,
    /// uno a uno; si el resultado sigue cumpliendo el esquema, el campo es opcional y el
    /// lector no puede exigirlo. Así se encontraron `top_functions[].lines` (no existe
    /// para `<module>`) y `history.files[].authors` (no existe si solo lo tocaron bots).
    #[test]
    fn req_17_every_document_the_schema_accepts_is_read() {
        let schema = schema();
        let original: Value = serde_json::from_str(&full_json()).unwrap();
        assert!(schema.is_valid(&original));
        let mut all = Vec::new();
        paths(&original, &mut Vec::new(), &mut all);
        let mut optional = 0;
        let mut rejected = Vec::new();
        for at in all
            .iter()
            .filter(|at| at.last().is_some_and(|l| !l.starts_with('[')))
        {
            let mut value = original.clone();
            let (key, parent) = at.split_last().unwrap();
            target(&mut value, parent)
                .as_object_mut()
                .unwrap()
                .remove(key);
            if !schema.is_valid(&value) {
                continue;
            }
            optional += 1;
            if let Err(error) = View::parse(&value.to_string()) {
                rejected.push(error.to_string());
            }
        }
        assert!(rejected.is_empty(), "{rejected:#?}");
        // La muestra tiene campos opcionales de verdad: la prueba no pasa en vacío.
        assert!(optional >= 5, "{optional}");
    }

    #[test]
    fn req_17_a_function_without_lines_and_a_file_without_authors_are_shown() {
        let mut value: Value = serde_json::from_str(&full_json()).unwrap();
        value["top_functions"][0]
            .as_object_mut()
            .unwrap()
            .remove("lines");
        value["history"]["files"][0]
            .as_object_mut()
            .unwrap()
            .remove("authors");
        let view = View::parse(&value.to_string()).unwrap();
        assert_eq!(view.top_functions[0].lines, None);
        let History::Available(history) = &view.history else {
            panic!("la muestra tiene historia");
        };
        assert_eq!(history.files[0].authors, None);
    }

    #[test]
    fn req_17_extreme_nesting_is_an_invalid_json_and_not_a_stack_overflow() {
        let deep = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
        let error = View::parse(&deep).unwrap_err();
        assert!(matches!(error.cause, Cause::InvalidJson { .. }));
    }
}
