//! Archivos generados o vendorizados, que no deben entrar en hotspots, autores
//! ni acoplamiento.

/// Carpetas cuyo contenido no es código propio.
const EXCLUDED_DIRECTORIES: &[&str] = &["node_modules", "vendor", "dist", "build", "target"];

/// Archivos de bloqueo de dependencias.
const LOCKFILES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "poetry.lock",
    "uv.lock",
    "Pipfile.lock",
    "pdm.lock",
    "Package.resolved",
    "gradle.lockfile",
];

/// Sufijos de archivos minificados.
const MINIFIED_SUFFIXES: &[&str] = &[".min.js", ".min.css"];

/// Texto que, en las primeras líneas, delata un archivo generado.
const GENERATED_MARKERS: &[&str] = &["@generated", "DO NOT EDIT", "Code generated"];

/// Líneas iniciales que se examinan en busca de una marca de archivo generado.
pub const GENERATED_HEADER_LINES: usize = 10;

/// Si la ruta (relativa, con `/`) está dentro de una carpeta vendorizada o de
/// compilación (`node_modules`, `vendor`, `dist`, `build` o `target`, a cualquier
/// profundidad pero no por prefijo). El nombre del archivo no cuenta.
pub fn is_vendored_path(path: &str) -> bool {
    let mut directories = path.split('/');
    // El último tramo es el archivo.
    directories.next_back();
    directories.any(|directory| EXCLUDED_DIRECTORIES.contains(&directory))
}

/// Si el archivo es una plantilla de configuración, no una configuración real: `*.example`,
/// `*.sample` y `.env.template`. El nombre completo cuenta, no la ruta.
pub fn is_example_path(path: &str) -> bool {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    file_name.ends_with(".example")
        || file_name.ends_with(".sample")
        || file_name == ".env.template"
}

/// Carpetas de pruebas y de datos de prueba.
const TEST_DIRECTORIES: &[&str] = &["test", "tests", "__tests__", "spec", "fixtures", "testdata"];

/// Si la ruta (relativa, con `/`) es de un archivo de pruebas: está dentro de una carpeta
/// `test`, `tests`, `__tests__`, `spec`, `fixtures` o `testdata` (el nombre completo de la
/// carpeta, a cualquier profundidad: `latest/` no cuenta) o se llama `*_test.*`,
/// `*.test.*`, `*.spec.*`, `*Test.java` o `*Tests.swift`.
pub fn is_test_path(path: &str) -> bool {
    let mut parts = path.split('/');
    let file_name = parts.next_back().unwrap_or("");
    parts.any(|directory| TEST_DIRECTORIES.contains(&directory))
        || file_name.contains("_test.")
        || file_name.contains(".test.")
        || file_name.contains(".spec.")
        || file_name.ends_with("Test.java")
        || file_name.ends_with("Tests.swift")
}

/// Si la ruta (relativa, con `/`) es de una carpeta vendorizada, un lockfile o un
/// archivo minificado.
pub fn is_excluded_path(path: &str) -> bool {
    if is_vendored_path(path) {
        return true;
    }
    let file_name = path.rsplit('/').next().unwrap_or(path);
    let lowercase = file_name.to_ascii_lowercase();
    LOCKFILES.contains(&file_name)
        || MINIFIED_SUFFIXES
            .iter()
            .any(|suffix| lowercase.ends_with(suffix))
}

/// Si las primeras líneas del texto contienen una marca de archivo generado.
pub fn is_generated_text(text: &str) -> bool {
    text.lines()
        .take(GENERATED_HEADER_LINES)
        .any(|line| GENERATED_MARKERS.iter().any(|marker| line.contains(marker)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_13_only_the_folders_of_a_path_make_it_vendored() {
        for vendored in [
            "node_modules/x/package.json",
            "a/vendor/b.js",
            "target/debug/x",
            "src/dist/y/z",
            "a/b/build/c",
        ] {
            assert!(is_vendored_path(vendored), "{vendored}");
        }
        // El nombre del archivo, un prefijo o un lockfile no bastan.
        for own in [
            "vendor",
            "build",
            "src/build",
            "vendors/a.js",
            "mybuild/a",
            "Cargo.lock",
            "target.rs",
            "src/target.txt",
            "",
        ] {
            assert!(!is_vendored_path(own), "{own}");
        }
        assert!(is_excluded_path("Cargo.lock") && !is_vendored_path("Cargo.lock"));
    }

    #[test]
    fn req_07_vendored_directories_are_excluded_at_any_depth_but_not_by_prefix() {
        for path in [
            "vendor/lib.js",
            "node_modules/a/b.js",
            "web/dist/app.js",
            "a/build/x.rs",
            "crates/x/target/debug/y.rs",
        ] {
            assert!(is_excluded_path(path), "{path}");
        }
        for path in [
            "vendors.rs",
            "src/vendor_notes.md",
            "distance/a.rs",
            "src/build.rs",
            "src/target.rs",
        ] {
            assert!(!is_excluded_path(path), "{path}");
        }
    }

    #[test]
    fn req_07_a_directory_name_as_the_file_name_does_not_exclude() {
        assert!(!is_excluded_path("vendor"));
        assert!(!is_excluded_path("src/build"));
    }

    #[test]
    fn req_07_lockfiles_and_minified_files_are_excluded_by_name() {
        for path in [
            "Cargo.lock",
            "app/package-lock.json",
            "pnpm-lock.yaml",
            "yarn.lock",
            "poetry.lock",
            "uv.lock",
            "web/app.min.js",
            "a/site.MIN.css",
        ] {
            assert!(is_excluded_path(path), "{path}");
        }
        for path in [
            "admin.js",
            "src/lock.rs",
            "cargo.lock.md",
            "min.js",
            "app.min.json",
        ] {
            assert!(!is_excluded_path(path), "{path}");
        }
    }

    #[test]
    fn req_07_generated_headers_are_detected_only_in_the_first_ten_lines() {
        for header in [
            "// Code generated by x. DO NOT EDIT.",
            "# @generated",
            "/* DO NOT EDIT */",
        ] {
            assert!(
                is_generated_text(&format!("{header}\nfn a() {{}}\n")),
                "{header}"
            );
        }

        let late = |line: usize| {
            let mut lines = ["fn a() {}"; 12];
            lines[line - 1] = "// DO NOT EDIT";
            lines.join("\n")
        };
        assert!(is_generated_text(&late(10)));
        assert!(!is_generated_text(&late(11)));
    }

    #[test]
    fn req_07_markers_are_case_sensitive_and_plain_code_is_not_generated() {
        assert!(!is_generated_text("// do not edit\n"));
        assert!(!is_generated_text("fn generated() {}\n"));
        assert!(!is_generated_text(""));
    }

    #[test]
    fn req_15_test_files_are_recognized_by_folder_and_by_name() {
        for test in [
            "test/a.rs",
            "tests/a.rs",
            "src/__tests__/a.js",
            "spec/a.rb",
            "a/b/fixtures/key.txt",
            "testdata/x",
            "src/test/java/A.java",
            "pkg/foo_test.go",
            "a.test.ts",
            "src/a.spec.js",
            "src/FooTest.java",
            "Test.java",
            "Sources/FooTests.swift",
            "x/y/Tests.swift",
        ] {
            assert!(is_test_path(test), "{test}");
        }
    }

    #[test]
    fn req_15_paths_that_only_look_like_tests_are_not() {
        for other in [
            "latest/a.rs",
            "contest.rs",
            "src/contest/a.rs",
            "testing/a.rs",
            "mytests/a.rs",
            "specs/a.rb",
            "fixture/a",
            "src/attest.rs",
            "test.rs",
            "foo_test",
            "foo.tests.js",
            "FooTest.kt",
            "FooTests.java",
            "FooTest.swift",
            "src/main.rs",
            "",
        ] {
            assert!(!is_test_path(other), "{other}");
        }
        // Solo cuentan las carpetas, no el nombre del archivo.
        assert!(!is_test_path("src/test"));
    }

    #[test]
    fn req_15_templates_are_recognized_by_the_name_of_the_file() {
        for template in [
            ".env.example",
            ".env.sample",
            ".env.template",
            "config/app.example",
            "a/b/settings.sample",
            "x.example",
        ] {
            assert!(is_example_path(template), "{template}");
        }
        for real in [
            ".env",
            ".env.local",
            "example.rs",
            "examples/a.rs",
            "a.example.rs",
            "sample/a.txt",
            "notes.template",
            "dir.example/real.env",
            "",
        ] {
            assert!(!is_example_path(real), "{real}");
        }
    }

    #[test]
    fn req_15_every_lockfile_the_spec_names_is_excluded() {
        for lockfile in [
            "Cargo.lock",
            "package-lock.json",
            "pnpm-lock.yaml",
            "yarn.lock",
            "poetry.lock",
            "uv.lock",
            "Pipfile.lock",
            "pdm.lock",
            "Package.resolved",
            "gradle.lockfile",
            "app/Package.resolved",
        ] {
            assert!(is_excluded_path(lockfile), "{lockfile}");
        }
    }
}
