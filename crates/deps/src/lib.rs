//! Lectores de manifiestos y lockfiles de dependencias.
//!
//! Reciben texto y devuelven valores: no abren archivos, no ejecutan nada y no
//! hacen red (REQ-13.4 y REQ-19.1). Un fallo de lectura nunca incluye texto del
//! archivo, solo una categoría y, si se conoce, la línea y la columna: lo que
//! cuentan los mensajes de los analizadores podría ser un secreto.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use debtscope_core::{DepError, DepErrorReason, Dependency, Pin};

pub mod assemble;
pub mod cargo;
pub mod gradle;
mod location;
pub mod locks;
pub mod node;
pub mod pin;
pub mod pnpm;
pub mod python;
pub mod swift;

/// Si la clase de archivo es un lockfile.
pub(crate) fn is_lock(kind: FileKind) -> bool {
    matches!(
        kind,
        FileKind::CargoLock
            | FileKind::PackageLock
            | FileKind::PnpmLock
            | FileKind::PackageResolved
    )
}

/// Si `version` es la de un paquete del registro. Una URL, una ruta o una referencia de
/// Git (`git+https://…`, `file:…`) lleva `:` y podría llevar credenciales: no se
/// trata como versión ni llega a ningún campo del informe.
pub(crate) fn is_registry_version(version: &str) -> bool {
    !version.is_empty() && !version.contains(':')
}

/// Tamaño máximo, en bytes, de un manifiesto o lockfile. Es mayor que el límite general
/// de archivos porque un `package-lock.json` supera con facilidad 1 MiB. `scan` lo comprueba
/// tras una lectura acotada a este tamaño más un byte y `parse` lo vuelve a comprobar.
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;

/// Qué clase de archivo es, según su nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    CargoToml,
    CargoLock,
    PackageJson,
    PackageLock,
    PnpmLock,
    RequirementsTxt,
    PyprojectToml,
    /// `libs.versions.toml`: solo es una fuente de datos para los `build.gradle`.
    GradleCatalog,
    GradleBuild,
    PackageSwift,
    PackageResolved,
}

/// Reconoce un manifiesto o un lockfile por el nombre de su archivo (la última
/// parte de la ruta, distinguiendo mayúsculas).
pub fn classify(path: &str) -> Option<FileKind> {
    match path.rsplit('/').next()? {
        "Cargo.toml" => Some(FileKind::CargoToml),
        "Cargo.lock" => Some(FileKind::CargoLock),
        "package.json" => Some(FileKind::PackageJson),
        "package-lock.json" => Some(FileKind::PackageLock),
        "pnpm-lock.yaml" => Some(FileKind::PnpmLock),
        "requirements.txt" => Some(FileKind::RequirementsTxt),
        "pyproject.toml" => Some(FileKind::PyprojectToml),
        "libs.versions.toml" => Some(FileKind::GradleCatalog),
        "build.gradle" | "build.gradle.kts" => Some(FileKind::GradleBuild),
        "Package.swift" => Some(FileKind::PackageSwift),
        "Package.resolved" => Some(FileKind::PackageResolved),
        _ => None,
    }
}

/// Por qué falló una lectura. No lleva texto del archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub reason: DepErrorReason,
    pub line: Option<u32>,
    pub column: Option<u32>,
}

impl ParseError {
    pub(crate) fn malformed() -> Self {
        Self {
            reason: DepErrorReason::Malformed,
            line: None,
            column: None,
        }
    }

    pub(crate) fn too_large() -> Self {
        Self {
            reason: DepErrorReason::TooLarge,
            line: None,
            column: None,
        }
    }

    pub(crate) fn unsupported_version() -> Self {
        Self {
            reason: DepErrorReason::UnsupportedVersion,
            line: None,
            column: None,
        }
    }

    /// El error del informe para el archivo `path`.
    pub fn into_dep_error(self, path: &str) -> DepError {
        let detail = match (self.line, self.column) {
            (Some(line), Some(column)) => Some(format!("line {line}, column {column}")),
            (Some(line), None) => Some(format!("line {line}")),
            _ => None,
        };
        DepError {
            path: path.to_string(),
            reason: self.reason,
            detail,
        }
    }
}

/// Lo que se lee de un manifiesto.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedManifest {
    /// Nombre del paquete, si el manifiesto define uno (no lo tiene un
    /// *workspace* virtual).
    pub package: Option<String>,
    /// Dependencias directas, por sección y, dentro de ella, por nombre.
    pub declared: Vec<Dependency>,
    /// Posiciones de `declared` cuyo requisito hay que tomar del
    /// `workspace.dependencies` de un manifiesto ancestro.
    pub inherited: Vec<usize>,
    /// `workspace.dependencies` por el nombre con el que se heredan.
    pub workspace: BTreeMap<String, Dependency>,
    /// Bibliotecas de un catálogo de Gradle (`libs.versions.toml`), por alias. Los
    /// `build.gradle` las referencian como `libs.alias` y `assemble` las resuelve.
    pub catalog: Vec<CatalogEntry>,
}

/// Una biblioteca de un catálogo de versiones de Gradle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    /// El alias tal como está en el catálogo (`some-lib`, `some.lib`).
    pub alias: String,
    /// `grupo:artefacto`.
    pub name: String,
    /// La versión declarada, ya resuelta con `[versions]`; ausente si no tiene o no
    /// se puede resolver.
    pub requirement: Option<String>,
    /// `Any` si la biblioteca no declara versión; ausente si no se pudo resolver.
    pub pin: Option<Pin>,
}

/// Un paquete del lockfile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedPackage {
    pub name: String,
    pub version: String,
}

/// Las versiones que el lockfile fija a las dependencias directas de un proyecto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedProject {
    /// Cómo se reconoce el proyecto: el nombre del paquete en Cargo, la carpeta
    /// relativa al lockfile en Node.
    pub key: String,
    /// Dependencia → versión. Solo las que el lockfile resuelve sin ambigüedad.
    pub resolved: BTreeMap<String, String>,
}

/// Lo que se lee de un lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedLock {
    /// Todos los paquetes, directos y transitivos.
    pub packages: Vec<LockedPackage>,
    pub projects: Vec<LockedProject>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    Manifest(ParsedManifest),
    Lock(ParsedLock),
}

/// Un archivo ya leído, con su ruta relativa a la raíz (con `/` como separador).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFile {
    pub path: String,
    pub kind: FileKind,
    pub parsed: Parsed,
}

/// Lee `text` como un archivo de la clase `kind`.
pub fn parse(kind: FileKind, text: &str) -> Result<Parsed, ParseError> {
    if text.len() > MAX_MANIFEST_BYTES {
        return Err(ParseError::too_large());
    }
    // Algunos editores de Windows empiezan los archivos con una marca de orden de bytes.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    match kind {
        FileKind::CargoToml => cargo::parse_manifest(text).map(Parsed::Manifest),
        FileKind::CargoLock => cargo::parse_lock(text).map(Parsed::Lock),
        FileKind::PackageJson => node::parse_manifest(text).map(Parsed::Manifest),
        FileKind::PackageLock => node::parse_lock(text).map(Parsed::Lock),
        FileKind::PnpmLock => pnpm::parse_lock(text).map(Parsed::Lock),
        FileKind::RequirementsTxt => Ok(Parsed::Manifest(python::parse_requirements(text))),
        FileKind::PyprojectToml => python::parse_pyproject(text).map(Parsed::Manifest),
        FileKind::GradleCatalog => gradle::parse_catalog(text).map(Parsed::Manifest),
        FileKind::GradleBuild => Ok(Parsed::Manifest(gradle::parse_build(text))),
        FileKind::PackageSwift => Ok(Parsed::Manifest(swift::parse_package(text))),
        FileKind::PackageResolved => swift::parse_resolved(text).map(Parsed::Lock),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_13_files_are_classified_by_their_exact_name() {
        assert_eq!(classify("Cargo.toml"), Some(FileKind::CargoToml));
        assert_eq!(classify("crates/a/Cargo.toml"), Some(FileKind::CargoToml));
        assert_eq!(classify("Cargo.lock"), Some(FileKind::CargoLock));
        assert_eq!(classify("package.json"), Some(FileKind::PackageJson));
        assert_eq!(
            classify("web/package-lock.json"),
            Some(FileKind::PackageLock)
        );
        assert_eq!(classify("pnpm-lock.yaml"), Some(FileKind::PnpmLock));
        assert_eq!(
            classify("requirements.txt"),
            Some(FileKind::RequirementsTxt)
        );
        assert_eq!(
            classify("svc/pyproject.toml"),
            Some(FileKind::PyprojectToml)
        );
        assert_eq!(
            classify("gradle/libs.versions.toml"),
            Some(FileKind::GradleCatalog)
        );
        assert_eq!(classify("build.gradle"), Some(FileKind::GradleBuild));
        assert_eq!(
            classify("app/build.gradle.kts"),
            Some(FileKind::GradleBuild)
        );
        assert_eq!(classify("Package.swift"), Some(FileKind::PackageSwift));
        assert_eq!(
            classify("a/Package.resolved"),
            Some(FileKind::PackageResolved)
        );
        for other in [
            "cargo.toml",
            "Cargo.toml.bak",
            "MyCargo.toml",
            "Cargo.tom",
            "src/Cargo",
            "Package.json",
            "package.json5",
            "package-lock.json.bak",
            "npm-shrinkwrap.json",
            "pnpm-lock.yml",
            "pnpm-workspace.yaml",
            "requirements-dev.txt",
            "Requirements.txt",
            "pyproject.toml.bak",
            "libs.versions.toml.bak",
            "versions.toml",
            "Libs.versions.toml",
            "build.gradle.kt",
            "build.gradle.bak",
            "settings.gradle",
            "Build.gradle",
            "package.swift",
            "Package.swift.bak",
            "Package.resolved.bak",
            "package.resolved",
            "Package.pins",
        ] {
            assert_eq!(classify(other), None, "{other}");
        }
    }

    #[test]
    fn req_13_an_error_reports_only_the_category_and_the_position() {
        let error = ParseError {
            reason: DepErrorReason::Malformed,
            line: Some(3),
            column: Some(7),
        };
        let reported = error.into_dep_error("a/Cargo.toml");
        assert_eq!(reported.path, "a/Cargo.toml");
        assert_eq!(reported.reason, DepErrorReason::Malformed);
        assert_eq!(reported.detail.as_deref(), Some("line 3, column 7"));
        let bare = ParseError::unsupported_version().into_dep_error("x");
        assert_eq!(bare.detail, None);
        let line_only = ParseError {
            line: Some(9),
            ..ParseError::malformed()
        };
        assert_eq!(
            line_only.into_dep_error("x").detail.as_deref(),
            Some("line 9")
        );
    }

    #[test]
    fn req_13_the_manifest_limit_is_sixteen_mebibytes_and_the_limit_itself_is_read() {
        assert_eq!(MAX_MANIFEST_BYTES, 16_777_216);
        let padded = |size: usize| format!("{{}}{}", " ".repeat(size - 2));
        assert!(parse(FileKind::PackageJson, &padded(MAX_MANIFEST_BYTES)).is_ok());
        let error = parse(FileKind::PackageJson, &padded(MAX_MANIFEST_BYTES + 1)).unwrap_err();
        assert_eq!(error.reason, DepErrorReason::TooLarge);
    }
}
