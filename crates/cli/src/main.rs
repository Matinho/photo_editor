mod edit;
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
    /// Edit one photo for a picture frame
    Edit(Box<edit::Args>),
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Sheet(args) => sheet::run(&args),
        Command::Edit(args) => edit::run(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
