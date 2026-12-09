use clap::Parser;

/// Analizador de deuda técnica de repositorios.
#[derive(Debug, Parser)]
#[command(name = "debtscope", version, about, arg_required_else_help = true)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
