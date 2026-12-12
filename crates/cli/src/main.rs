use std::fs::File;
use std::io::{self, ErrorKind, Read, Write};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind as UsageError};
use debtscope_core::time::{SECONDS_PER_DAY, parse_date};
use debtscope_core::{
    DEFAULT_MAX_COMMITS, DEFAULT_MAX_FILES_PER_COMMIT, DEFAULT_MIN_COMMITS, DEFAULT_THRESHOLD,
    HalfLife, History, HistoryError, HistoryOptions, HistorySource, Report, Reporter, ToolInfo,
    TrackedFiles, UnavailableReason, WindowParams, WindowRequest, build_history, build_report,
    fetch_commits,
};
use debtscope_history::GitCli;
use debtscope_report::{JsonReporter, TerminalReporter};
use debtscope_scan::{DEFAULT_MAX_FILE_SIZE, ScanOptions, scan};
use debtscope_secrets::redact;

// Los `///` de este archivo son el texto de ayuda de `clap`: es texto de
// producto y se mantiene en inglés (decisión 15 de la especificación).
/// Technical debt analyzer for repositories.
#[derive(Debug, Parser)]
#[command(name = "debtscope", version, about, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Analyze a directory and print a report.
    Analyze(AnalyzeArgs),
    /// Turn the JSON of `analyze --format json` into a self-contained HTML report.
    Report(ReportArgs),
}

/// The largest JSON `report` reads.
const MAX_REPORT_INPUT: u64 = 64 * 1024 * 1024;

#[derive(Debug, Args)]
struct ReportArgs {
    /// JSON file written by `debtscope analyze --format json`.
    input: PathBuf,

    /// Write the HTML to this file instead of the standard output.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct AnalyzeArgs {
    /// Directory to analyze.
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Output format.
    #[arg(short, long, value_enum, default_value_t = Format::Terminal)]
    format: Format,

    /// Number of worker threads (default: the available parallelism).
    #[arg(short, long, value_name = "N")]
    jobs: Option<NonZeroUsize>,

    /// Skip files larger than this many bytes.
    #[arg(long, value_name = "BYTES", default_value_t = DEFAULT_MAX_FILE_SIZE)]
    max_file_size: u64,

    /// Also analyze hidden files and directories.
    #[arg(long)]
    hidden: bool,

    /// Also look for secrets in test files (tests/, *_test.*, fixtures/...), skipped by default.
    #[arg(long)]
    include_tests: bool,

    /// Do not read the Git history.
    #[arg(long)]
    no_history: bool,

    /// First day of the history window, as YYYY-MM-DD (default: automatic window).
    #[arg(long, value_name = "DATE", value_parser = parse_since)]
    since: Option<i64>,

    /// Last day of the history window, included, as YYYY-MM-DD (default: last commit).
    #[arg(long, value_name = "DATE", value_parser = parse_until)]
    until: Option<i64>,

    /// Maximum number of commits to analyze, the most recent ones.
    #[arg(long, value_name = "N", default_value_t = nonzero(DEFAULT_MAX_COMMITS))]
    max_commits: NonZeroUsize,

    /// Days after which a change weighs half as much.
    #[arg(long, value_name = "DAYS", default_value = "90", value_parser = parse_half_life)]
    half_life: HalfLife,

    /// Ignore commits that touch more files than this (formatting, mass renames).
    #[arg(long, value_name = "N", default_value_t = nonzero(DEFAULT_MAX_FILES_PER_COMMIT))]
    max_files_per_commit: NonZeroUsize,

    /// Percentile from which churn and complexity count as high (0 to 1, both excluded).
    #[arg(long, value_name = "P", default_value_t = DEFAULT_THRESHOLD, value_parser = parse_threshold)]
    hotspot_threshold: f64,

    /// Replace author names with author-1, author-2...
    #[arg(long)]
    anonymize_authors: bool,

    /// Seconds to wait for the Git history before giving up (0: no limit).
    #[arg(long, value_name = "SECONDS", default_value = "120", value_parser = parse_git_timeout)]
    git_timeout: GitTimeout,

    /// How the Git history is read.
    #[arg(long, value_enum, default_value_t = GitBackend::Git)]
    git_backend: GitBackend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum GitBackend {
    /// Run the `git` program (default).
    Git,
    /// Use the gix library (needs the `gix` build feature).
    #[cfg(feature = "gix")]
    Gix,
}

/// Plazo de la lectura de la historia; `None` si no hay límite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GitTimeout(Option<Duration>);

fn parse_git_timeout(text: &str) -> Result<GitTimeout, String> {
    let seconds: u64 = text
        .parse()
        .map_err(|_| format!("`{text}` is not a whole number of seconds"))?;
    Ok(GitTimeout(
        (seconds > 0).then(|| Duration::from_secs(seconds)),
    ))
}

fn nonzero(value: usize) -> NonZeroUsize {
    NonZeroUsize::new(value).unwrap_or(NonZeroUsize::MIN)
}

fn parse_since(text: &str) -> Result<i64, String> {
    parse_date(text).map_err(|error| error.to_string())
}

/// El día indicado se incluye entero: hasta las 23:59:59.
fn parse_until(text: &str) -> Result<i64, String> {
    parse_since(text).map(|start| start + SECONDS_PER_DAY - 1)
}

fn parse_threshold(text: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(value) if value > 0.0 && value < 1.0 => Ok(value),
        _ => Err(format!(
            "`{text}` is not a number between 0 and 1 (both excluded)"
        )),
    }
}

fn parse_half_life(text: &str) -> Result<HalfLife, String> {
    let days: f64 = text
        .parse()
        .map_err(|_| format!("`{text}` is not a number of days"))?;
    HalfLife::new(days).map_err(|error| error.to_string())
}

impl AnalyzeArgs {
    /// Comprobaciones que dependen de más de una opción.
    fn validate(&self) -> Result<(), String> {
        match (self.since, self.until) {
            (Some(since), Some(until)) if since > until => {
                Err("--since must not be later than --until".to_string())
            }
            _ => Ok(()),
        }
    }

    fn history_options(&self) -> HistoryOptions {
        let request = if self.since.is_some() || self.until.is_some() {
            WindowRequest::Range {
                since: self.since,
                until: self.until,
            }
        } else {
            WindowRequest::Auto
        };
        HistoryOptions {
            window: WindowParams {
                request,
                min_commits: DEFAULT_MIN_COMMITS,
                max_commits: self.max_commits.get(),
            },
            max_files_per_commit: self.max_files_per_commit.get(),
            half_life: self.half_life,
            anonymize_authors: self.anonymize_authors,
            hotspot_threshold: self.hotspot_threshold,
            ..HistoryOptions::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Format {
    /// Plain-text table.
    Terminal,
    /// Versioned JSON, see docs/report-schema.json.
    Json,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Command::Analyze(args) = &cli.command
        && let Err(message) = args.validate()
    {
        Cli::command()
            .error(UsageError::ValueValidation, message)
            .exit();
    }
    match run(cli, &mut io::stdout().lock(), &mut io::stderr().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {}", redact(&format!("{error:#}")));
            ExitCode::from(1)
        }
    }
}

/// Las comprobaciones de higiene del repositorio. Los archivos versionados salen de `git`; sin
/// él o sin repositorio, esa comprobación no es aplicable.
fn evaluate_repository_hygiene(
    scan: &debtscope_scan::HygieneScan,
    args: &AnalyzeArgs,
) -> debtscope_core::HygieneReport {
    let listed = GitCli::new(&args.path)
        .with_timeout(args.git_timeout.0)
        .tracked_files();
    // Sin repositorio o sin `git` la comprobación no es aplicable; cualquier otro fallo no
    // permite darla por buena.
    let tracked_failed = !matches!(
        listed,
        Ok(_) | Err(HistoryError::NotARepository | HistoryError::GitNotFound)
    );
    let tracked = listed.ok();
    let ignores = |path: &str| scan.gitignore.ignores(path);
    let checks = debtscope_core::evaluate_hygiene(&debtscope_core::HygieneInput {
        paths: &scan.paths,
        ecosystems: &scan.ecosystems,
        lockable: scan.locks.lockable,
        lockless: &scan.locks.lockless,
        ignores: &ignores,
        tracked: tracked.as_deref(),
        tracked_failed,
    });
    debtscope_core::HygieneReport::new(checks)
}

fn run(cli: Cli, out: &mut impl Write, err: &mut impl Write) -> Result<()> {
    match cli.command {
        Command::Report(args) => report(&args, out),
        Command::Analyze(args) => match args.git_backend {
            GitBackend::Git => {
                let git = GitCli::new(&args.path).with_timeout(args.git_timeout.0);
                analyze(&args, out, err, &git)
            }
            #[cfg(feature = "gix")]
            GitBackend::Gix => {
                let gix = debtscope_history::Gix::new(&args.path).with_timeout(args.git_timeout.0);
                analyze(&args, out, err, &gix)
            }
        },
    }
}

/// Lee el JSON de `analyze` y escribe el HTML. Los mensajes de error dicen qué falló y dónde,
/// nunca qué contenía el archivo.
fn report(args: &ReportArgs, out: &mut impl Write) -> Result<()> {
    let json = read_report_input(&args.input)?;
    let html = debtscope_report::html::render(&json).map_err(|error| {
        anyhow::anyhow!(
            "cannot render the report: {}: {error}",
            args.input.display()
        )
    })?;
    // La misma última barrera que en `analyze`.
    let html = redact(&html);
    match &args.output {
        Some(path) => std::fs::write(path, html.as_bytes())
            .with_context(|| format!("could not write {}", path.display())),
        None => match out.write_all(html.as_bytes()).and_then(|()| out.flush()) {
            Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
            result => result.context("could not write the report"),
        },
    }
}

fn read_report_input(path: &std::path::Path) -> Result<String> {
    let unreadable = || format!("could not read {}", path.display());
    let file = File::open(path).with_context(unreadable)?;
    let mut bytes = Vec::new();
    file.take(MAX_REPORT_INPUT + 1)
        .read_to_end(&mut bytes)
        .with_context(unreadable)?;
    if bytes.len() as u64 > MAX_REPORT_INPUT {
        anyhow::bail!(
            "{} is larger than {} MiB",
            path.display(),
            MAX_REPORT_INPUT / (1024 * 1024)
        );
    }
    decode_report_input(&bytes)
        .ok_or_else(|| anyhow::anyhow!("{} is not valid UTF-8 or UTF-16", path.display()))
}

/// El texto del JSON. Se acepta UTF-8 (con o sin marca BOM) y UTF-16 con BOM, que es lo que
/// escribe `>` en el PowerShell de Windows (5.1).
fn decode_report_input(bytes: &[u8]) -> Option<String> {
    let utf16 = |big_endian: bool, body: &[u8]| {
        if !body.len().is_multiple_of(2) {
            return None;
        }
        let units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| {
                if big_endian {
                    u16::from_be_bytes(pair)
                } else {
                    u16::from_le_bytes(pair)
                }
            })
            .collect();
        String::from_utf16(&units).ok()
    };
    match bytes {
        [0xFF, 0xFE, body @ ..] => utf16(false, body),
        [0xFE, 0xFF, body @ ..] => utf16(true, body),
        [0xEF, 0xBB, 0xBF, body @ ..] => String::from_utf8(body.to_vec()).ok(),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
}

/// Si la historia no se puede leer, el análisis sigue y el informe lo indica.
fn attach_history(
    report: &mut Report,
    args: &AnalyzeArgs,
    source: &dyn HistorySource,
    err: &mut impl Write,
) {
    if args.no_history {
        return;
    }
    let options = args.history_options();
    let read = fetch_commits(source, &options.window, options.max_files_per_commit);
    report.history = match read {
        Ok(commits) => build_history(&report.files, &commits, &options),
        Err(error) => {
            let hint = if matches!(error, HistoryError::TimedOut(_)) {
                " (try --max-commits, --since, --git-timeout or --no-history)"
            } else {
                ""
            };
            // Un fallo al escribir el aviso no debe impedir el informe.
            let message = format!("note: history not available: {error}{hint}");
            let _ = writeln!(err, "{}", redact(&message));
            History::Unavailable {
                reason: UnavailableReason::from(&error),
            }
        }
    };
}

fn analyze(
    args: &AnalyzeArgs,
    out: &mut impl Write,
    err: &mut impl Write,
    source: &dyn HistorySource,
) -> Result<()> {
    let options = ScanOptions {
        max_file_size: args.max_file_size,
        include_hidden: args.hidden,
        jobs: args.jobs,
        include_tests: args.include_tests,
    };
    let scanned = scan(&args.path, &options)?;
    let mut report = build_report(
        scanned.outcomes,
        ToolInfo {
            name: "debtscope".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        },
    );
    report.dependencies = scanned.dependencies;
    report.secrets = scanned.secrets;
    report.hygiene = evaluate_repository_hygiene(&scanned.hygiene, args);
    attach_history(&mut report, args, source, err);
    let text = match args.format {
        Format::Terminal => TerminalReporter.render(&report),
        Format::Json => JsonReporter.render(&report),
    }?;

    // Última barrera de REQ-15.4: una clave que aparezca en una ruta, un nombre o un
    // comentario sale enmascarada, nunca entera.
    let text = redact(&text);

    // Un cierre anticipado de la salida (`debtscope analyze | head`) no es un error.
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => result.context("could not write the report"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use debtscope_core::{Author, Commit, FileChange, HistoryQuery, InMemoryHistory};
    use std::fs;
    use tempfile::TempDir;

    struct FailingWriter(ErrorKind);

    impl Write for FailingWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(self.0))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(self.0))
        }
    }

    fn args_for(dir: &TempDir) -> AnalyzeArgs {
        AnalyzeArgs {
            path: dir.path().to_path_buf(),
            format: Format::Json,
            jobs: None,
            max_file_size: DEFAULT_MAX_FILE_SIZE,
            hidden: false,
            include_tests: false,
            no_history: false,
            since: None,
            until: None,
            max_commits: nonzero(DEFAULT_MAX_COMMITS),
            half_life: HalfLife::default(),
            max_files_per_commit: nonzero(DEFAULT_MAX_FILES_PER_COMMIT),
            hotspot_threshold: DEFAULT_THRESHOLD,
            git_timeout: GitTimeout(None),
            anonymize_authors: false,
            git_backend: GitBackend::Git,
        }
    }

    fn tree() -> TempDir {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("a.rs"), "fn a() {}\n").unwrap();
        dir
    }

    fn analyze_with(args: &AnalyzeArgs, source: &dyn HistorySource) -> (String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        analyze(args, &mut out, &mut err, source).unwrap();
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn commit(id: &str, time: i64) -> Commit {
        Commit {
            id: id.to_string(),
            time,
            author: Author {
                name: "Ana".to_string(),
                email: "ana@example.com".to_string(),
            },
            files_changed: 1,
            changes: vec![FileChange {
                path: "a.rs".to_string(),
                previous_path: None,
                added: 3,
                deleted: 1,
            }],
        }
    }

    /// Fuente que registra todas las consultas recibidas y responde siempre lo mismo.
    struct Spy(std::cell::RefCell<Vec<HistoryQuery>>, Vec<Commit>);

    impl HistorySource for Spy {
        fn commits(
            &self,
            query: &HistoryQuery,
        ) -> Result<Vec<Commit>, debtscope_core::HistoryError> {
            self.0.borrow_mut().push(query.clone());
            Ok(self.1.clone())
        }
    }

    #[test]
    fn req_18_a_closed_output_pipe_is_not_an_error() {
        let dir = tree();
        let mut out = FailingWriter(ErrorKind::BrokenPipe);
        let result = analyze(
            &args_for(&dir),
            &mut out,
            &mut Vec::new(),
            &InMemoryHistory::default(),
        );
        assert!(result.is_ok());
    }

    #[test]
    fn req_18_other_write_errors_are_reported() {
        let dir = tree();
        let mut out = FailingWriter(ErrorKind::PermissionDenied);
        let error = analyze(
            &args_for(&dir),
            &mut out,
            &mut Vec::new(),
            &InMemoryHistory::default(),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("could not write the report"));
    }

    #[test]
    fn req_04_the_report_is_written_to_the_given_output() {
        let dir = tree();
        let mut out = Vec::new();
        run(
            Cli {
                command: Command::Analyze(args_for(&dir)),
            },
            &mut out,
            &mut Vec::new(),
        )
        .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("{\n  \"schema_version\": 4,"), "{text}");
    }

    #[test]
    fn req_06_the_analysis_does_not_depend_on_the_concrete_history_adapter() {
        let dir = tree();
        let source = InMemoryHistory::new(vec![
            commit("one", 1_700_000_000),
            commit("two", 1_700_100_000),
        ]);
        let (out, err) = analyze_with(&args_for(&dir), &source);
        assert_eq!(err, "");
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(report["history"]["status"], "available");
        assert_eq!(report["history"]["commits"]["used"], 2);
        assert_eq!(report["history"]["files"][0]["path"], "a.rs");
    }

    #[test]
    fn req_06_a_history_that_cannot_be_read_is_reported_but_does_not_stop_the_analysis() {
        let dir = tree();
        let (out, err) = analyze_with(&args_for(&dir), &InMemoryHistory::default());
        assert_eq!(
            err,
            "note: history not available: the repository has no commits\n"
        );
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            report["history"],
            serde_json::json!({"status": "unavailable", "reason": "no_commits"})
        );
        assert_eq!(report["summary"]["files"], 1);
    }

    #[test]
    fn req_06_no_history_neither_asks_the_source_nor_prints_anything() {
        let dir = tree();
        let spy = Spy(std::cell::RefCell::new(Vec::new()), vec![commit("one", 1)]);
        let mut args = args_for(&dir);
        args.no_history = true;
        let (out, err) = analyze_with(&args, &spy);
        assert!(spy.0.borrow().is_empty());
        assert_eq!(err, "");
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(report["history"]["reason"], "disabled");
    }

    #[test]
    fn req_06_the_options_reach_the_query_and_the_window() {
        let dir = tree();
        let spy = Spy(
            std::cell::RefCell::new(Vec::new()),
            vec![commit("one", 1_700_000_000)],
        );
        let mut args = args_for(&dir);
        args.since = Some(1_699_000_000);
        args.until = Some(1_701_000_000);
        args.max_commits = nonzero(7);
        args.max_files_per_commit = nonzero(9);
        args.half_life = HalfLife::new(30.0).unwrap();
        let (out, _) = analyze_with(&args, &spy);
        assert_eq!(
            *spy.0.borrow(),
            [HistoryQuery {
                since: Some(1_699_000_000),
                until: Some(1_701_000_000),
                max_commits: 8,
                max_files_per_commit: 9
            }]
        );
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(report["history"]["window"]["reason"], "user_range");
        assert_eq!(report["history"]["window"]["half_life_days"], 30.0);
        assert_eq!(report["history"]["commits"]["max_files_per_commit"], 9);
    }

    #[test]
    fn req_06_a_single_date_is_enough_to_make_the_window_manual() {
        let dir = tree();
        for (since, until) in [(Some(1_699_000_000), None), (None, Some(1_701_000_000))] {
            let source = InMemoryHistory::new(vec![commit("one", 1_700_000_000)]);
            let mut args = args_for(&dir);
            args.since = since;
            args.until = until;
            let (out, _) = analyze_with(&args, &source);
            let report: serde_json::Value = serde_json::from_str(&out).unwrap();
            assert_eq!(
                report["history"]["window"]["reason"], "user_range",
                "{since:?} {until:?}"
            );
        }
    }

    #[test]
    fn req_06_without_dates_the_window_is_automatic_and_reads_only_the_last_year() {
        let dir = tree();
        let spy = Spy(
            std::cell::RefCell::new(Vec::new()),
            vec![commit("one", 1_700_000_000)],
        );
        let (out, _) = analyze_with(&args_for(&dir), &spy);
        let queries = spy.0.borrow();
        let shape: Vec<_> = queries
            .iter()
            .map(|q| (q.since, q.until, q.max_commits))
            .collect();
        // Apoyo, últimos 12 meses y, como hay menos de 100 commits, ampliación al mínimo.
        assert_eq!(
            shape,
            [
                (None, None, 1),
                (Some(1_700_000_000 - 365 * 86_400), None, 5001),
                (None, None, 100)
            ]
        );
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(report["history"]["window"]["reason"], "whole_history");
    }

    #[test]
    fn req_08_anonymize_authors_reaches_the_report() {
        let dir = tree();
        let source = InMemoryHistory::new(vec![commit("one", 1_700_000_000)]);
        let mut args = args_for(&dir);
        args.anonymize_authors = true;
        let (out, _) = analyze_with(&args, &source);
        assert!(out.contains("author-1") && !out.contains("Ana"));
    }

    #[test]
    fn req_06_since_cannot_be_later_than_until() {
        let dir = tree();
        let mut args = args_for(&dir);
        assert_eq!(args.validate(), Ok(()));
        args.since = Some(200);
        args.until = Some(100);
        assert!(args.validate().unwrap_err().contains("--since"));
        args.until = Some(200);
        assert_eq!(args.validate(), Ok(()));
        args.since = None;
        assert_eq!(args.validate(), Ok(()));
    }

    #[test]
    fn req_18_the_git_timeout_is_a_whole_number_of_seconds_and_zero_means_no_limit() {
        assert_eq!(
            parse_git_timeout("120"),
            Ok(GitTimeout(Some(Duration::from_secs(120))))
        );
        assert_eq!(
            parse_git_timeout("1"),
            Ok(GitTimeout(Some(Duration::from_secs(1))))
        );
        assert_eq!(parse_git_timeout("0"), Ok(GitTimeout(None)));
        for bad in ["", "abc", "-1", "1.5", "1s", " 5"] {
            assert!(parse_git_timeout(bad).unwrap_err().contains(bad), "{bad:?}");
        }
    }

    struct SlowGit;

    impl HistorySource for SlowGit {
        fn commits(&self, _: &HistoryQuery) -> Result<Vec<Commit>, HistoryError> {
            Err(HistoryError::TimedOut(Duration::from_secs(5)))
        }
    }

    #[test]
    fn req_18_a_timed_out_history_is_reported_with_a_hint_and_the_line_counts_stay_complete() {
        let dir = tree();
        let (out, err) = analyze_with(&args_for(&dir), &SlowGit);
        assert_eq!(
            err,
            "note: history not available: reading the history took longer than 5 s \
             (try --max-commits, --since, --git-timeout or --no-history)\n"
        );
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            report["history"],
            serde_json::json!({"status": "unavailable", "reason": "timed_out"})
        );
        assert_eq!(report["summary"]["files"], 1);
    }

    #[test]
    fn req_18_other_unavailable_reasons_get_no_timeout_hint() {
        let dir = tree();
        let (_, err) = analyze_with(&args_for(&dir), &InMemoryHistory::default());
        assert!(!err.contains("--git-timeout"), "{err}");
    }

    #[test]
    fn req_07_the_threshold_must_be_strictly_between_zero_and_one() {
        assert_eq!(parse_threshold("0.9"), Ok(0.9));
        assert_eq!(parse_threshold("0.01"), Ok(0.01));
        for bad in ["0", "1", "-0.5", "1.5", "abc", "NaN", ""] {
            assert!(parse_threshold(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn req_07_the_threshold_reaches_the_quadrants() {
        let dir = tree();
        let source = InMemoryHistory::new(vec![commit("one", 1_700_000_000)]);
        let mut args = args_for(&dir);
        let report = |args: &AnalyzeArgs| -> serde_json::Value {
            serde_json::from_str(&analyze_with(args, &source).0).unwrap()
        };
        // Un solo archivo elegible tiene percentil 0,5 en los dos ejes.
        assert_eq!(report(&args)["history"]["quadrants"]["stable"], 1);
        args.hotspot_threshold = 0.4;
        assert_eq!(report(&args)["history"]["quadrants"]["hotspot"], 1);
    }

    #[test]
    fn req_06_dates_half_lives_and_counts_are_validated() {
        assert_eq!(parse_since("1970-01-02"), Ok(86_400));
        assert_eq!(parse_until("1970-01-02"), Ok(2 * 86_400 - 1));
        assert!(
            parse_since("2025-02-30")
                .unwrap_err()
                .contains("2025-02-30")
        );
        assert_eq!(parse_half_life("45").unwrap().days(), 45.0);
        assert_eq!(parse_half_life("0.5").unwrap().days(), 0.5);
        for bad in ["0", "-3", "abc", "NaN", "inf", ""] {
            assert!(parse_half_life(bad).is_err(), "{bad}");
        }
    }
}
