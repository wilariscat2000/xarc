use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::core::{self, ArchiveInfo};

#[derive(Debug, Parser)]
#[command(
    name = "xarc",
    version,
    about = "XARC — experimental fast archive format",
    long_about = "XARC v0.1: single-file Zstandard archive prototype. Encryption is not implemented yet."
)]
pub struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Compress one file into an XARC archive.
    Pack {
        input: PathBuf,
        output: PathBuf,
        /// Zstandard compression level (-7..=22; higher is usually slower).
        #[arg(
            short,
            long,
            default_value_t = 1,
            allow_negative_numbers = true,
            value_parser = clap::value_parser!(i32).range(-7..=22)
        )]
        level: i32,
        /// Allow replacing an existing output file.
        #[arg(short, long)]
        force: bool,
    },
    /// Decompress an XARC archive into one file.
    Unpack {
        input: PathBuf,
        output: PathBuf,
        /// Allow replacing an existing output file.
        #[arg(short, long)]
        force: bool,
    },
    /// Display basic XARC archive information.
    Info { input: PathBuf },
    /// Verify an archive's integrity without writing any output.
    Test { input: PathBuf },
}

fn ratio_percent(info: &ArchiveInfo) -> Option<f64> {
    if info.original_size > 0 {
        Some(info.archive_size as f64 / info.original_size as f64 * 100.0)
    } else {
        None
    }
}

pub fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Pack {
            input,
            output,
            level,
            force,
        } => {
            core::pack_file(&input, &output, level, force)?;
            let info = core::inspect_archive(&output)?;
            print!(
                "Packed: {} -> {} ({} -> {} bytes",
                input.display(),
                output.display(),
                info.original_size,
                info.archive_size
            );
            match ratio_percent(&info) {
                Some(ratio) => println!(", {ratio:.2}%)"),
                None => println!(")"),
            }
        }
        Command::Unpack {
            input,
            output,
            force,
        } => {
            core::unpack_file(&input, &output, force)?;
            println!("Unpacked: {} -> {}", input.display(), output.display());
        }
        Command::Info { input } => {
            let info = core::inspect_archive(&input)?;
            println!("Format:          XARC");
            println!("Version:         {}", info.version);
            println!("Original size:   {} bytes", info.original_size);
            println!("Archive size:    {} bytes", info.archive_size);
            println!("Payload size:    {} bytes", info.payload_size());
            if let Some(ratio) = ratio_percent(&info) {
                println!("Size ratio:      {ratio:.2}%");
            }
        }
        Command::Test { input } => {
            let info = core::test_archive(&input)?;
            println!(
                "OK: {} ({} bytes verified)",
                input.display(),
                info.original_size
            );
        }
    }
    Ok(())
}
