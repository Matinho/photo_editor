mod sheet;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about = "Photo prints for picture frames")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Lay out finished photos on letter sheets, as a PDF
    Sheet(sheet::Args),
}

fn main() -> ExitCode {
    let Command::Sheet(args) = Cli::parse().command;
    match sheet::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
