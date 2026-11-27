use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let args = xarc::cli::Cli::parse();
    match xarc::cli::run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // `{:#}` prints the whole context chain on one line.
            eprintln!("xarc: error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
