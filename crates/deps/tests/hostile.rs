//! Entrada hostil (F4-SC-12, RNF-04): los lectores terminan, con un resultado o con un
//! error, sin pánico, sin desbordar la pila y en un tiempo acotado.

use std::time::{Duration, Instant};

use debtscope_core::DepErrorReason;
use debtscope_deps::{FileKind, MAX_MANIFEST_BYTES, Parsed, ParsedFile, assemble::assemble, parse};

/// Hilo con una pila de 1 MiB, la mitad de la que tienen los hilos de `scan` (2 MiB por
/// defecto). `toml`, `serde_json` y `saphyr` son recursivos hasta un límite propio de
/// profundidad; en una compilación sin optimizar, `toml` necesita más de 256 KiB para
/// llegar a su límite con 100 000 niveles. Los lectores de este crate no recursan.
fn on_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(work)
        .unwrap()
        .join()
        .unwrap()
}

/// Lee `text` en un hilo de pila pequeña y comprueba que tarda menos de `limit`.
fn read_within(kind: FileKind, text: String, limit: Duration) -> Result<Parsed, DepErrorReason> {
    let started = Instant::now();
    let result = on_small_stack(move || parse(kind, &text).map_err(|e| e.reason));
    assert!(
        started.elapsed() < limit,
        "{kind:?} tardó {:?}",
        started.elapsed()
    );
    result
}

fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

#[test]
fn req_13_extreme_json_nesting_is_malformed_for_every_json_reader() {
    let deep = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
    let object = format!("{}1{}", "{\"a\":".repeat(100_000), "}".repeat(100_000));
    for kind in [FileKind::PackageJson, FileKind::PackageLock] {
        for text in [&deep, &object] {
            assert_eq!(
                read_within(kind, text.clone(), seconds(10)).unwrap_err(),
                DepErrorReason::Malformed,
                "{kind:?}"
            );
        }
    }
}

#[test]
fn req_13_extreme_toml_nesting_is_malformed_for_every_toml_reader() {
    let array = format!("a = {}1{}\n", "[".repeat(100_000), "]".repeat(100_000));
    let inline = format!("a = {}1{}\n", "{b=".repeat(100_000), "}".repeat(100_000));
    let header = format!(
        "[{}]\nx = 1\n",
        (0..50_000)
            .map(|i| format!("k{i}"))
            .collect::<Vec<_>>()
            .join(".")
    );
    for kind in [
        FileKind::CargoToml,
        FileKind::CargoLock,
        FileKind::PyprojectToml,
    ] {
        for text in [&array, &inline, &header] {
            assert_eq!(
                read_within(kind, text.clone(), seconds(10)).unwrap_err(),
                DepErrorReason::Malformed,
                "{kind:?}"
            );
        }
    }
}

#[test]
fn req_13_a_yaml_with_nested_aliases_is_malformed_and_fast() {
    let mut text = String::from(
        "lockfileVersion: '9.0'\na: &a [\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\"]\n",
    );
    let mut previous = 'a';
    for level in 0..10u8 {
        let name = char::from(b'b' + level);
        text.push_str(&format!(
            "{name}: &{name} [{}]\n",
            format!("*{previous},").repeat(9)
        ));
        previous = name;
    }
    assert_eq!(
        read_within(FileKind::PnpmLock, text, seconds(5)).unwrap_err(),
        DepErrorReason::Malformed
    );
    let deep = format!(
        "lockfileVersion: '9.0'\nx: {}1{}\n",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert_eq!(
        read_within(FileKind::PnpmLock, deep, seconds(5)).unwrap_err(),
        DepErrorReason::Malformed
    );
}

#[test]
fn req_13_a_file_over_the_size_limit_is_too_large_without_being_parsed() {
    let text = "x".repeat(MAX_MANIFEST_BYTES + 1);
    for kind in [
        FileKind::CargoToml,
        FileKind::CargoLock,
        FileKind::PackageJson,
        FileKind::PackageLock,
        FileKind::PnpmLock,
        FileKind::RequirementsTxt,
        FileKind::PyprojectToml,
    ] {
        assert_eq!(
            read_within(kind, text.clone(), seconds(5)).unwrap_err(),
            DepErrorReason::TooLarge,
            "{kind:?}"
        );
    }
    // Justo en el límite se intenta leer.
    let at_limit = "#".repeat(MAX_MANIFEST_BYTES);
    assert!(read_within(FileKind::RequirementsTxt, at_limit, seconds(10)).is_ok());
}

#[test]
fn req_13_a_manifest_with_a_huge_number_of_dependencies_is_read_in_linear_time() {
    let count = 100_000;
    let cargo: String = std::iter::once("[dependencies]\n".to_string())
        .chain((0..count).map(|i| format!("d{i} = \"1\"\n")))
        .collect();
    let node = format!(
        "{{\"dependencies\": {{{}}}}}",
        (0..count)
            .map(|i| format!("\"d{i}\": \"^1\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    let requirements: String = (0..count).map(|i| format!("d{i}>=1\n")).collect();
    let pyproject = format!(
        "[project]\ndependencies = [{}]\n",
        (0..count)
            .map(|i| format!("\"d{i}>=1\""))
            .collect::<Vec<_>>()
            .join(",")
    );
    for (kind, text) in [
        (FileKind::CargoToml, cargo),
        (FileKind::PackageJson, node),
        (FileKind::RequirementsTxt, requirements),
        (FileKind::PyprojectToml, pyproject),
    ] {
        let parsed = read_within(kind, text, seconds(20)).unwrap();
        let Parsed::Manifest(manifest) = parsed else {
            panic!("{kind:?}")
        };
        assert_eq!(manifest.declared.len(), count, "{kind:?}");
    }
}

#[test]
fn req_13_a_lockfile_with_a_huge_number_of_packages_is_read_in_linear_time() {
    let count = 100_000;
    let npm = format!(
        "{{\"lockfileVersion\": 3, \"packages\": {{\"\": {{}}, {}}}}}",
        (0..count)
            .map(|i| format!("\"node_modules/p{i}\": {{\"version\": \"1.0.{i}\"}}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let cargo: String = (0..count)
        .map(|i| format!("[[package]]\nname = \"p{i}\"\nversion = \"1.0.{i}\"\n"))
        .collect();
    let pnpm: String = std::iter::once("lockfileVersion: '9.0'\npackages:\n".to_string())
        .chain((0..count).map(|i| format!("  p{i}@1.0.{i}:\n    resolution: {{}}\n")))
        .collect();
    for (kind, text) in [
        (FileKind::PackageLock, npm),
        (FileKind::CargoLock, cargo),
        (FileKind::PnpmLock, pnpm),
    ] {
        let parsed = read_within(kind, text, seconds(30)).unwrap();
        let Parsed::Lock(lock) = parsed else {
            panic!("{kind:?}")
        };
        assert_eq!(lock.packages.len(), count, "{kind:?}");
    }
}

#[test]
fn req_13_a_requirements_file_of_one_enormous_line_or_endless_continuations_is_read() {
    let one_line = format!("pkg=={}\n", "9".repeat(1_000_000));
    let continuations = "a \\\n".repeat(300_000);
    let options = " --hash=sha256:aaaa".repeat(50_000);
    let brackets = format!("pkg[{}]", "[".repeat(200_000));
    for text in [
        one_line,
        continuations,
        format!("pkg>=1{options}\n"),
        brackets,
    ] {
        let started = Instant::now();
        let _ = on_small_stack(move || parse(FileKind::RequirementsTxt, &text).is_ok());
        assert!(started.elapsed() < seconds(10), "{:?}", started.elapsed());
    }
}

fn file(path: &str, kind: FileKind, text: &str) -> ParsedFile {
    ParsedFile {
        path: path.to_string(),
        kind,
        parsed: parse(kind, text).unwrap(),
    }
}

#[test]
fn req_13_assembling_a_workspace_with_tens_of_thousands_of_members_is_fast() {
    let members = 20_000;
    let mut files = Vec::new();
    let mut lock = String::from("version = 4\n");
    for i in 0..members {
        files.push(file(
            &format!("crates/m{i}/Cargo.toml"),
            FileKind::CargoToml,
            &format!("[package]\nname = \"m{i}\"\n[dependencies]\nserde = \"1\"\n"),
        ));
        lock.push_str(&format!(
            "[[package]]\nname = \"m{i}\"\nversion = \"0.1.0\"\ndependencies = [\"serde\"]\n"
        ));
    }
    lock.push_str("[[package]]\nname = \"serde\"\nversion = \"1.0.1\"\nsource = \"x\"\n");
    files.push(file("Cargo.lock", FileKind::CargoLock, &lock));
    let started = Instant::now();
    let report = on_small_stack(move || assemble(files, Vec::new()));
    assert!(started.elapsed() < seconds(10), "{:?}", started.elapsed());
    assert_eq!(report.manifests.len(), members);
    assert_eq!(
        report.manifests[0].declared[0].resolved.as_deref(),
        Some("1.0.1")
    );
}

#[test]
fn req_13_gradle_and_swift_text_of_one_enormous_line_or_endless_nesting_is_read_fast() {
    let calls = "implementation(".repeat(100_000);
    let quotes = "\"".repeat(300_000);
    let packages = ".package(url: ".repeat(100_000);
    let nested = format!(".package({}", "(".repeat(200_000));
    let one_line = format!("implementation(\"a:b:{}\")", "9".repeat(1_000_000));
    let comments = "/*".repeat(200_000);
    for (kind, text) in [
        (FileKind::GradleBuild, calls),
        (FileKind::GradleBuild, quotes.clone()),
        (FileKind::GradleBuild, one_line),
        (FileKind::GradleBuild, comments.clone()),
        (FileKind::PackageSwift, packages),
        (FileKind::PackageSwift, nested),
        (FileKind::PackageSwift, quotes),
        (FileKind::PackageSwift, comments),
    ] {
        let started = Instant::now();
        let parsed = on_small_stack(move || parse(kind, &text).is_ok());
        assert!(parsed, "{kind:?} nunca falla");
        assert!(
            started.elapsed() < seconds(10),
            "{kind:?} {:?}",
            started.elapsed()
        );
    }
}

#[test]
fn req_13_a_catalog_or_resolved_file_with_extreme_nesting_or_size_is_malformed_or_fast() {
    let deep = format!("{}1{}", "[".repeat(100_000), "]".repeat(100_000));
    assert_eq!(
        read_within(FileKind::PackageResolved, deep, seconds(10)).unwrap_err(),
        DepErrorReason::Malformed
    );
    let tables = format!("a = {}1{}", "{ b = ".repeat(100_000), "}".repeat(100_000));
    assert_eq!(
        read_within(FileKind::GradleCatalog, tables, seconds(10)).unwrap_err(),
        DepErrorReason::Malformed
    );
    let pins: Vec<String> = (0..100_000)
        .map(|i| format!("{{\"identity\":\"p{i}\",\"state\":{{\"version\":\"1.0.{i}\"}}}}"))
        .collect();
    let resolved = format!("{{\"version\":2,\"pins\":[{}]}}", pins.join(","));
    match read_within(FileKind::PackageResolved, resolved, seconds(10)) {
        Ok(Parsed::Lock(lock)) => assert_eq!(lock.packages.len(), 100_000),
        other => panic!("{:?}", other.map(|_| ())),
    }
}

#[test]
fn req_13_assembling_many_gradle_builds_against_a_huge_catalog_is_linear() {
    let libraries: String = (0..50_000)
        .map(|i| format!("lib-{i} = \"org.example:lib{i}:1.{i}\"\n"))
        .collect();
    let catalog = format!("[libraries]\n{libraries}");
    let build = format!(
        "dependencies {{\n{}}}\n",
        (0..50_000)
            .map(|i| format!("  implementation(libs.lib.{i})\n"))
            .collect::<String>()
    );
    let mut files = vec![file(
        "gradle/libs.versions.toml",
        FileKind::GradleCatalog,
        &catalog,
    )];
    for module in 0..4 {
        files.push(file(
            &format!("m{module}/build.gradle"),
            FileKind::GradleBuild,
            &build,
        ));
    }
    let started = Instant::now();
    let report = assemble(files, Vec::new());
    assert!(started.elapsed() < seconds(20), "{:?}", started.elapsed());
    assert_eq!(report.manifests.len(), 4);
    assert_eq!(report.manifests[0].declared.len(), 50_000);
    assert!(
        report.manifests[0]
            .declared
            .iter()
            .all(|d| d.resolved.is_some())
    );
}
