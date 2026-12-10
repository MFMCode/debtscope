use std::io::{self, ErrorKind, Write};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use debtscope_core::{Reporter, ToolInfo, build_report};
use debtscope_report::{JsonReporter, TerminalReporter};
use debtscope_scan::{DEFAULT_MAX_FILE_SIZE, ScanOptions, scan_repository};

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
    match run(cli, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli, out: &mut impl Write) -> Result<()> {
    match cli.command {
        Command::Analyze(args) => analyze(&args, out),
    }
}

fn analyze(args: &AnalyzeArgs, out: &mut impl Write) -> Result<()> {
    let options = ScanOptions {
        max_file_size: args.max_file_size,
        include_hidden: args.hidden,
        jobs: args.jobs,
    };
    let outcomes = scan_repository(&args.path, &options)?;
    let report = build_report(
        outcomes,
        ToolInfo {
            name: "debtscope".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        },
    );
    let text = match args.format {
        Format::Terminal => TerminalReporter.render(&report),
        Format::Json => JsonReporter.render(&report),
    }?;

    // Un cierre anticipado de la salida (`debtscope analyze | head`) no es un error.
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => Ok(()),
        result => result.context("could not write the report"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        }
    }

    fn tree() -> TempDir {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("a.rs"), "fn a() {}\n").unwrap();
        dir
    }

    #[test]
    fn req_18_a_closed_output_pipe_is_not_an_error() {
        let dir = tree();
        let mut out = FailingWriter(ErrorKind::BrokenPipe);
        assert!(analyze(&args_for(&dir), &mut out).is_ok());
    }

    #[test]
    fn req_18_other_write_errors_are_reported() {
        let dir = tree();
        let mut out = FailingWriter(ErrorKind::PermissionDenied);
        let error = analyze(&args_for(&dir), &mut out).unwrap_err();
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
        )
        .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("{\n  \"schema_version\": 1,"), "{text}");
    }
}
