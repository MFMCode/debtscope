//! Benchmark del análisis: `--jobs 1` frente a `--jobs N`, y el recorrido aislado.
//!
//! Por defecto genera un árbol sintético reproducible. Con `DEBTSCOPE_BENCH_PATH`
//! se mide sobre un directorio real, por ejemplo:
//! `DEBTSCOPE_BENCH_PATH=~/proyectos/grande just bench`.

use std::fs;
use std::hint::black_box;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use debtscope_core::{analyze_text, detect_language};
use debtscope_scan::{ScanOptions, list_files, scan_repository};
use rayon::prelude::*;
use tempfile::TempDir;

/// Número de archivos del árbol sintético.
const SYNTHETIC_FILES: usize = 3000;

/// Directorio que se mide; conserva el temporal vivo mientras dura el benchmark.
struct Fixture {
    root: PathBuf,
    _guard: Option<TempDir>,
}

impl Fixture {
    fn new() -> Self {
        if let Some(path) = std::env::var_os("DEBTSCOPE_BENCH_PATH") {
            return Self {
                root: PathBuf::from(path),
                _guard: None,
            };
        }
        let dir = TempDir::new().expect("directorio temporal");
        generate_tree(dir.path(), SYNTHETIC_FILES);
        Self {
            root: dir.path().to_path_buf(),
            _guard: Some(dir),
        }
    }
}

/// Árbol determinista con varios lenguajes y carpetas anidadas.
fn generate_tree(root: &Path, files: usize) {
    for index in 0..files {
        let (extension, body) = match index % 6 {
            0 => ("rs", rust_source(index)),
            1 => ("py", python_source(index)),
            2 => ("js", javascript_source(index)),
            3 => ("md", markdown_source(index)),
            4 => ("toml", toml_source(index)),
            _ => ("json", json_source(index)),
        };
        let dir = root.join(format!("d{}/s{}", index % 23, index % 7));
        fs::create_dir_all(&dir).expect("crear carpeta");
        fs::write(dir.join(format!("file{index}.{extension}")), body).expect("escribir archivo");
    }
}

fn rust_source(seed: usize) -> String {
    (0..120)
        .map(|line| match line % 6 {
            0 => format!("// comment {seed} {line}\n"),
            1 => format!("fn f{seed}_{line}() {{ let x = \"// {line}\"; }}\n"),
            2 => "/* block\n   comment */\n".to_string(),
            3 => "\n".to_string(),
            4 => format!("    let y = {line}; // TODO: {seed}\n"),
            _ => "    println!(\"{}\", y);\n".to_string(),
        })
        .collect()
}

fn python_source(seed: usize) -> String {
    (0..120)
        .map(|line| match line % 5 {
            0 => format!("# comment {seed} {line}\n"),
            1 => format!("def f{seed}_{line}():\n"),
            2 => "    \"\"\"docstring\n    more\n    \"\"\"\n".to_string(),
            3 => "\n".to_string(),
            _ => format!("    return {line}  # trailing\n"),
        })
        .collect()
}

fn javascript_source(seed: usize) -> String {
    (0..120)
        .map(|line| match line % 5 {
            0 => format!("// comment {seed} {line}\n"),
            1 => format!("function f{seed}_{line}() {{ return `t {line}`; }}\n"),
            2 => "/* block\n * comment */\n".to_string(),
            3 => "\n".to_string(),
            _ => format!("const v{line} = {line}; // FIXME {seed}\n"),
        })
        .collect()
}

fn markdown_source(_seed: usize) -> String {
    (0..120)
        .map(|line| match line % 4 {
            0 => format!("# Heading {line}\n"),
            1 => "\n".to_string(),
            _ => format!("Some text of the paragraph {line}.\n"),
        })
        .collect()
}

fn toml_source(seed: usize) -> String {
    (0..120)
        .map(|line| match line % 4 {
            0 => format!("# comment {seed}\n"),
            1 => format!("key{line} = \"value {line}\"\n"),
            2 => "\n".to_string(),
            _ => format!("[section{line}]\n"),
        })
        .collect()
}

fn json_source(seed: usize) -> String {
    let items: Vec<String> = (0..120).map(|i| format!("  \"k{i}\": {seed}")).collect();
    format!("{{\n{}\n}}\n", items.join(",\n"))
}

fn job_counts() -> Vec<usize> {
    let available = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
    let mut counts = vec![1, 2, 4, available];
    counts.sort_unstable();
    counts.dedup();
    counts
}

fn benchmarks(c: &mut Criterion) {
    let fixture = Fixture::new();
    let files = list_files(&fixture.root, false)
        .expect("listar archivos")
        .files;
    eprintln!(
        "árbol medido: {} ({} archivos)",
        fixture.root.display(),
        files.len()
    );

    let mut group = c.benchmark_group("analysis");
    group.throughput(Throughput::Elements(files.len() as u64));
    group.sample_size(20);
    group.bench_function("walk_only", |b| {
        b.iter(|| black_box(list_files(&fixture.root, false).expect("listar archivos")));
    });
    for jobs in job_counts() {
        let options = ScanOptions {
            jobs: NonZeroUsize::new(jobs),
            ..ScanOptions::default()
        };
        group.bench_with_input(BenchmarkId::new("jobs", jobs), &options, |b, options| {
            b.iter(|| black_box(scan_repository(&fixture.root, options).expect("analizar")));
        });
    }
    group.finish();

    // Solo lectura: abrir y leer cada archivo, sin analizarlo.
    let mut group = c.benchmark_group("read_only");
    group.throughput(Throughput::Elements(files.len() as u64));
    group.sample_size(20);
    for jobs in job_counts() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build()
            .expect("pool de hilos");
        group.bench_with_input(BenchmarkId::new("jobs", jobs), &jobs, |b, _| {
            b.iter(|| {
                pool.install(|| {
                    files
                        .par_iter()
                        .map(|file| {
                            fs::read(fixture.root.join(file)).map_or(0, |bytes| bytes.len())
                        })
                        .sum::<usize>()
                })
            });
        });
    }
    group.finish();

    // Cómputo puro: los textos ya están en memoria, sin recorrido ni lectura.
    let inputs: Vec<_> = files
        .iter()
        .filter_map(|file| {
            let spec = detect_language(file)?;
            let text = fs::read_to_string(fixture.root.join(file)).ok()?;
            Some((spec, text))
        })
        .collect();
    let mut group = c.benchmark_group("compute_only");
    group.throughput(Throughput::Elements(inputs.len() as u64));
    group.sample_size(20);
    for jobs in job_counts() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build()
            .expect("pool de hilos");
        group.bench_with_input(BenchmarkId::new("jobs", jobs), &jobs, |b, _| {
            b.iter(|| {
                pool.install(|| {
                    black_box(
                        inputs
                            .par_iter()
                            .map(|(spec, text)| analyze_text(text, spec))
                            .collect::<Vec<_>>(),
                    )
                })
            });
        });
    }
    group.finish();
}

criterion_group!(benches, benchmarks);
criterion_main!(benches);
