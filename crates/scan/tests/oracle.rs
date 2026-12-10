//! Oráculo: compara el conteo de líneas con `tokei` 15.0.0.
//!
//! La prueba normal usa la salida de `tokei` guardada en `oracle/tokei.json`,
//! así que no necesita `tokei` instalado. La comparación en vivo contra un
//! repositorio real se ejecuta con `just oracle <ruta>`.
//!
//! Al leer `tokei` se suman sus lenguajes incrustados (`blobs`) dentro de cada
//! archivo: `tokei` atribuye, por ejemplo, los comentarios de documentación de
//! Rust a Markdown.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use debtscope_core::{FileOutcome, LANGUAGES, detect_language};
use debtscope_scan::{ScanOptions, scan_repository};
use serde_json::Value;

type Counts = (u64, u64, u64);

/// Prefijo de las rutas del corpus en `tokei.json`, generado desde la raíz del workspace.
const CORPUS_PREFIX: &str = "crates/scan/tests/oracle/corpus/";

/// Lenguajes cuyo contenido incrustado `tokei` atribuye a otros lenguajes.
const EMBEDDING_LANGUAGES: [&str; 2] = ["Markdown", "HTML"];

/// Diferencia documentada con `tokei`: el valor esperado, verificado a mano.
struct Known {
    path: &'static str,
    ours: Counts,
}

/// Cada entrada está explicada en `oracle/KNOWN_DIFFERENCES.md`.
const KNOWN: &[Known] = &[
    Known {
        path: "rust/doc_comments.rs",
        ours: (1, 6, 1),
    },
    Known {
        path: "rust/char_quote.rs",
        ours: (4, 1, 2),
    },
    Known {
        path: "typescript/regex_quote.ts",
        ours: (2, 1, 2),
    },
    Known {
        path: "markdown/fences.md",
        ours: (0, 5, 2),
    },
    Known {
        path: "html/script_style.html",
        ours: (12, 0, 1),
    },
];

struct TokeiFile {
    /// Contadores del propio lenguaje del archivo.
    own: Counts,
    /// Contadores sumando los lenguajes incrustados.
    total: Counts,
}

fn oracle_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/oracle")
}

fn counters(stats: &Value) -> Counts {
    let get = |key: &str| stats[key].as_u64().unwrap_or(0);
    (get("code"), get("comments"), get("blanks"))
}

fn merged(stats: &Value) -> Counts {
    let mut total = counters(stats);
    for child in stats["blobs"]
        .as_object()
        .into_iter()
        .flat_map(|b| b.values())
    {
        let (code, comments, blank) = merged(child);
        total = (total.0 + code, total.1 + comments, total.2 + blank);
    }
    total
}

/// Archivos de una salida JSON de `tokei`, con la ruta sin `prefix`.
fn tokei_files(json: &Value, prefix: &str) -> BTreeMap<String, TokeiFile> {
    let mut files = BTreeMap::new();
    for (language, value) in json.as_object().expect("JSON de tokei") {
        if language == "Total" {
            continue;
        }
        for report in value["reports"].as_array().into_iter().flatten() {
            let name = report["name"].as_str().expect("nombre de archivo");
            let path = name.strip_prefix(prefix).unwrap_or(name).to_string();
            files.insert(
                path,
                TokeiFile {
                    own: counters(&report["stats"]),
                    total: merged(&report["stats"]),
                },
            );
        }
    }
    files
}

fn sum(counts: Counts) -> u64 {
    counts.0 + counts.1 + counts.2
}

/// Resultado de `debtscope` por archivo, con su lenguaje.
fn analyze(root: &Path) -> BTreeMap<String, (String, Counts)> {
    let mut files = BTreeMap::new();
    for outcome in scan_repository(root, &ScanOptions::default()).expect("análisis") {
        if let FileOutcome::Analyzed {
            path,
            language,
            analysis,
            ..
        } = outcome
        {
            let c = analysis.counts;
            files.insert(path, (language, (c.code, c.comments, c.blank)));
        }
    }
    files
}

#[test]
fn req_02_the_counter_matches_tokei_on_the_corpus_except_for_documented_differences() {
    let reference: Value =
        serde_json::from_str(&std::fs::read_to_string(oracle_dir().join("tokei.json")).unwrap())
            .unwrap();
    let tokei = tokei_files(&reference, CORPUS_PREFIX);
    let ours = analyze(&oracle_dir().join("corpus"));

    let mut problems = Vec::new();
    let ours_paths: BTreeSet<_> = ours.keys().collect();
    let tokei_paths: BTreeSet<_> = tokei.keys().collect();
    for path in ours_paths.symmetric_difference(&tokei_paths) {
        problems.push(format!("{path}: solo lo reconoce uno de los dos"));
    }

    for (path, (_, counts)) in &ours {
        let Some(theirs) = tokei.get(path) else {
            continue;
        };
        match KNOWN.iter().find(|known| known.path == path) {
            Some(known) => {
                if *counts != known.ours {
                    problems.push(format!(
                        "{path}: se esperaba {:?} (verificado a mano) y se obtuvo {counts:?}",
                        known.ours
                    ));
                }
                if theirs.own == *counts && theirs.total == *counts {
                    problems.push(format!(
                        "{path}: ya coincide con tokei; elimínelo de KNOWN y de KNOWN_DIFFERENCES.md"
                    ));
                }
            }
            None => {
                if theirs.own != *counts || theirs.total != *counts {
                    problems.push(format!(
                        "{path}: debtscope {counts:?}, tokei {:?} (con incrustados {:?})",
                        theirs.own, theirs.total
                    ));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "diferencias con tokei:\n{}",
        problems.join("\n")
    );
}

#[test]
fn req_02_every_known_difference_is_documented_and_exists_in_the_corpus() {
    let notes = std::fs::read_to_string(oracle_dir().join("KNOWN_DIFFERENCES.md")).unwrap();
    assert!(notes.contains("tokei 15.0.0"));
    for known in KNOWN {
        assert!(
            notes.contains(known.path),
            "falta documentar {}",
            known.path
        );
        assert!(
            oracle_dir().join("corpus").join(known.path).is_file(),
            "no existe {}",
            known.path
        );
    }
}

#[test]
fn req_02_the_crlf_fixture_really_has_crlf_line_endings() {
    let bytes = std::fs::read(oracle_dir().join("corpus/rust/crlf.rs")).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(
        text.contains("\r\n"),
        "Git normalizó los finales de línea del archivo"
    );
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
}

#[test]
fn req_02_the_corpus_has_a_file_for_every_language_in_the_table() {
    let corpus = analyze(&oracle_dir().join("corpus"));
    let covered: BTreeSet<_> = corpus
        .keys()
        .filter_map(|path| detect_language(path))
        .map(|spec| spec.name)
        .collect();
    let all: BTreeSet<_> = LANGUAGES.iter().map(|spec| spec.name).collect();
    assert_eq!(
        covered, all,
        "falta un archivo del corpus para algún lenguaje"
    );
}

#[derive(Default)]
struct Row {
    files: u64,
    ours_code: u64,
    tokei_code: u64,
    ours_total: u64,
    tokei_total: u64,
    /// Archivos con diferencia de código: (diferencia, ruta, debtscope, tokei).
    top: Vec<(u64, String, Counts, Counts)>,
}

fn percent(ours: u64, theirs: u64) -> f64 {
    if theirs == 0 {
        0.0
    } else {
        (ours as f64 - theirs as f64) / theirs as f64 * 100.0
    }
}

/// Compara con `tokei` en vivo sobre `ORACLE_PATH` y falla si algún lenguaje se
/// aparta más de `ORACLE_TOLERANCE` (por defecto, 2 %): en líneas de código, o en
/// líneas totales para Markdown y HTML. Muestra los archivos que más difieren.
#[test]
#[ignore = "compara con tokei en vivo: ejecute `just oracle <ruta>`"]
fn live_comparison_with_tokei() {
    let path = std::env::var("ORACLE_PATH").expect("defina ORACLE_PATH con la ruta a comparar");
    let tolerance: f64 = std::env::var("ORACLE_TOLERANCE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2.0);
    let output = Command::new("tokei")
        .arg(&path)
        .args(["--output", "json"])
        .output()
        .expect("tokei no está instalado");
    assert!(output.status.success(), "tokei falló");
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    let tokei = tokei_files(&json, &format!("{}/", path.trim_end_matches('/')));
    let ours = analyze(Path::new(&path));

    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    let (mut only_ours, mut only_tokei) = (0, 0);
    for (file, (language, counts)) in &ours {
        match tokei.get(file) {
            Some(theirs) => {
                let row = rows.entry(language.clone()).or_default();
                row.files += 1;
                row.ours_code += counts.0;
                row.tokei_code += theirs.own.0;
                row.ours_total += sum(*counts);
                row.tokei_total += sum(theirs.total);
                let difference = counts.0.abs_diff(theirs.own.0);
                if difference > 0 {
                    row.top
                        .push((difference, file.clone(), *counts, theirs.own));
                }
            }
            None => only_ours += 1,
        }
    }
    only_tokei += tokei
        .keys()
        .filter(|file| !ours.contains_key(*file))
        .count();

    println!(
        "\n{:<12}{:>7}{:>12}{:>12}{:>9}{:>13}{:>13}{:>9}",
        "Language",
        "Files",
        "Code ours",
        "Code tokei",
        "Diff %",
        "Lines ours",
        "Lines tokei",
        "Diff %"
    );
    let mut failures = Vec::new();
    for (language, row) in &mut rows {
        let code = percent(row.ours_code, row.tokei_code);
        let total = percent(row.ours_total, row.tokei_total);
        println!(
            "{language:<12}{:>7}{:>12}{:>12}{code:>+9.2}{:>13}{:>13}{total:>+9.2}",
            row.files, row.ours_code, row.tokei_code, row.ours_total, row.tokei_total
        );
        let embedding = EMBEDDING_LANGUAGES.contains(&language.as_str());
        let (measured, big_enough) = if embedding {
            (total, row.tokei_total >= 200)
        } else {
            (code, row.tokei_code >= 200)
        };
        if big_enough && measured.abs() > tolerance {
            failures.push(format!("{language}: {measured:+.2} %"));
            row.top.sort_by_key(|entry| std::cmp::Reverse(entry.0));
        } else {
            row.top.clear();
        }
    }
    println!(
        "\nSolo en debtscope: {only_ours} | solo en tokei: {only_tokei} (por ignores o lenguajes)"
    );
    for (language, row) in &rows {
        if row.top.is_empty() {
            continue;
        }
        println!(
            "\nArchivos de {language} con más diferencia de código (debtscope frente a tokei):"
        );
        for (difference, file, ours, theirs) in row.top.iter().take(3) {
            println!("  {difference:>6}  {file}\n          {ours:?} frente a {theirs:?}");
        }
    }
    assert!(
        failures.is_empty(),
        "fuera de la tolerancia del {tolerance} %: {failures:?}"
    );
}
