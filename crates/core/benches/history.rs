//! Benchmark de `build_history` sobre una historia sintética de 5000 commits, el
//! máximo de la ventana, con 3000 archivos y entre 1 y 50 archivos por commit.
//!
//! Mide solo el cálculo (ventana, churn, percentiles, autores y acoplamiento);
//! el coste de leer la historia con `git` se mide aparte (ver `docs/bitacora.md`).

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use debtscope_core::{
    Author, Commit, FileChange, FileMetrics, HistoryOptions, LineCounts, build_history,
};

const FILES: usize = 3000;
const COMMITS: usize = 5000;
const END: i64 = 1_800_000_000;

/// Generador congruencial: reproducible y sin dependencias.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 33) as usize) % bound
    }
}

fn fixture() -> (Vec<FileMetrics>, Vec<Commit>) {
    let files = (0..FILES)
        .map(|index| FileMetrics {
            path: format!("d{}/f{index}.rs", index % 40),
            language: "Rust".to_string(),
            counts: LineCounts {
                code: (index % 700 + 1) as u64,
                comments: 0,
                blank: 0,
            },
            generated: false,
            complexity: None,
        })
        .collect();

    let mut random = Lcg(42);
    let commits = (0..COMMITS)
        .map(|index| {
            // Los archivos "populares" (los 200 primeros) cambian mucho más.
            let size = 1 + random.next(50);
            let mut touched: Vec<usize> = (0..size)
                .map(|_| {
                    if random.next(3) == 0 {
                        random.next(FILES)
                    } else {
                        random.next(200)
                    }
                })
                .collect();
            touched.sort_unstable();
            touched.dedup();
            Commit {
                id: format!("{index:08x}"),
                time: END - (index as i64) * 3600,
                author: Author {
                    name: format!("Author {}", random.next(30)),
                    email: format!("author{}@example.com", random.next(30)),
                },
                files_changed: touched.len(),
                changes: touched
                    .into_iter()
                    .map(|file| FileChange {
                        path: format!("d{}/f{file}.rs", file % 40),
                        previous_path: None,
                        added: 1 + random.next(40) as u64,
                        deleted: random.next(20) as u64,
                    })
                    .collect(),
            }
        })
        .collect();
    (files, commits)
}

fn bench_history(criterion: &mut Criterion) {
    let (files, commits) = fixture();
    let options = HistoryOptions::default();
    criterion.bench_function("build_history_5000_commits_3000_files", |bench| {
        bench.iter(|| black_box(build_history(&files, &commits, &options)));
    });
}

criterion_group!(benches, bench_history);
criterion_main!(benches);
