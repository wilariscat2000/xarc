use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{bail, Context, Result};

use super::{
    compress, decompress,
    format::{Header, HEADER_LEN},
};
use crate::error::XarcError;

#[derive(Debug)]
pub struct ArchiveInfo {
    pub version: u8,
    pub original_size: u64,
    pub archive_size: u64,
}

impl ArchiveInfo {
    /// Size of the compressed payload (archive size minus the fixed header).
    pub fn payload_size(&self) -> u64 {
        self.archive_size.saturating_sub(HEADER_LEN as u64)
    }
}

// ---------------------------------------------------------------------------
// Safe output handling
// ---------------------------------------------------------------------------

/// Output file that only appears at its final path once it is complete.
///
/// Data is written to a temporary file next to the destination and renamed
/// into place by `commit`. If anything fails (or the value is dropped without
/// committing) the temporary file is removed and a pre-existing destination
/// is left untouched. Without `overwrite`, the destination name is reserved
/// atomically up front, so an existing file is never replaced.
struct AtomicOutput {
    writer: Option<BufWriter<File>>,
    tmp: PathBuf,
    dest: PathBuf,
    reserved: bool,
    tmp_exists: bool,
    committed: bool,
}

impl AtomicOutput {
    fn create(dest: &Path, overwrite: bool) -> Result<Self> {
        let mut reserved = false;

        if overwrite {
            if let Ok(meta) = fs::metadata(dest) {
                if !meta.is_file() {
                    bail!("output exists and is not a regular file: {}", dest.display());
                }
            }
        } else {
            match OpenOptions::new().write(true).create_new(true).open(dest) {
                Ok(_) => reserved = true,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    bail!(
                        "output already exists: {} (use --force to overwrite)",
                        dest.display()
                    );
                }
                Err(e) => {
                    return Err(e).with_context(|| {
                        format!("cannot create output file: {}", dest.display())
                    });
                }
            }
        }

        // From here on `Drop` cleans up the reservation if anything fails.
        let mut output = Self {
            writer: None,
            tmp: temp_path_for(dest),
            dest: dest.to_path_buf(),
            reserved,
            tmp_exists: false,
            committed: false,
        };

        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output.tmp)
            .with_context(|| {
                format!("cannot create temporary file: {}", output.tmp.display())
            })?;
        output.tmp_exists = true;
        output.writer = Some(BufWriter::new(file));
        Ok(output)
    }

    fn writer(&mut self) -> &mut BufWriter<File> {
        self.writer
            .as_mut()
            .expect("writer is present until commit")
    }

    fn commit(mut self) -> Result<()> {
        let mut writer = self.writer.take().expect("writer is present until commit");
        writer.flush().context("cannot flush output")?;
        let file = writer
            .into_inner()
            .map_err(|e| e.into_error())
            .context("cannot flush output")?;
        file.sync_all().context("cannot sync output to disk")?;
        drop(file);

        fs::rename(&self.tmp, &self.dest)
            .with_context(|| format!("cannot write output file: {}", self.dest.display()))?;

        self.tmp_exists = false;
        self.committed = true;
        Ok(())
    }
}

impl Drop for AtomicOutput {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        // Close the file handle before removing it (required on Windows).
        self.writer.take();
        if self.tmp_exists {
            let _ = fs::remove_file(&self.tmp);
        }
        if self.reserved {
            let _ = fs::remove_file(&self.dest);
        }
    }
}

fn temp_path_for(dest: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut name = OsString::from(".");
    name.push(dest.file_name().unwrap_or_else(|| OsStr::new("xarc")));
    name.push(format!(".{}.{}.tmp", std::process::id(), nanos));
    dest.with_file_name(name)
}

#[cfg(unix)]
fn same_file(a: &Path, b: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let (a, b) = (fs::metadata(a)?, fs::metadata(b)?);
    Ok(a.dev() == b.dev() && a.ino() == b.ino())
}

#[cfg(not(unix))]
fn same_file(a: &Path, b: &Path) -> io::Result<bool> {
    Ok(fs::canonicalize(a)? == fs::canonicalize(b)?)
}

/// Rejects an output that is the input under another name (`./a`, a
/// symlink, a hard link), which could otherwise destroy the input.
fn ensure_distinct(input: &Path, output: &Path) -> Result<()> {
    if input == output || (output.exists() && same_file(input, output).unwrap_or(false)) {
        bail!("input and output must be different files");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Public operations
// ---------------------------------------------------------------------------

pub fn pack_file(input: &Path, output: &Path, level: i32, overwrite: bool) -> Result<()> {
    let input_meta = fs::metadata(input)
        .with_context(|| format!("cannot read input: {}", input.display()))?;
    if input_meta.is_dir() {
        bail!(
            "input is a directory: {} (v0.1 packs a single file)",
            input.display()
        );
    }
    ensure_distinct(input, output)?;

    let input_file = File::open(input)
        .with_context(|| format!("cannot open input: {}", input.display()))?;
    let mut out = AtomicOutput::create(output, overwrite)?;

    {
        let writer = out.writer();

        // The real size is only known after reading the whole input, so write
        // a placeholder header now and patch it afterwards. This stays correct
        // even if the input file changes while it is being compressed.
        Header::new(0)
            .write_to(&mut *writer)
            .context("cannot write archive header")?;

        let original_size =
            compress::compress(BufReader::new(input_file), &mut *writer, level)
                .context("compression failed")?;

        writer
            .seek(SeekFrom::Start(0))
            .context("cannot rewind output to finalize header")?;
        Header::new(original_size)
            .write_to(&mut *writer)
            .context("cannot write archive header")?;
    }

    out.commit()
}

pub fn unpack_file(input: &Path, output: &Path, overwrite: bool) -> Result<()> {
    let (mut reader, header, _) = open_archive(input)?;
    ensure_distinct(input, output)?;

    let mut out = AtomicOutput::create(output, overwrite)?;
    let actual = decompress::decompress(&mut reader, out.writer(), header.original_size)
        .context("decompression failed")?;

    if actual != header.original_size {
        return Err(XarcError::SizeMismatch {
            expected: header.original_size,
            actual,
        }
        .into());
    }
    out.commit()
}

/// Fully decodes the archive without writing any output, verifying the
/// Zstandard checksum and the size recorded in the header.
pub fn test_archive(input: &Path) -> Result<ArchiveInfo> {
    let (mut reader, header, archive_size) = open_archive(input)?;

    let actual = decompress::decompress(&mut reader, io::sink(), header.original_size)
        .context("decompression failed")?;
    if actual != header.original_size {
        return Err(XarcError::SizeMismatch {
            expected: header.original_size,
            actual,
        }
        .into());
    }

    Ok(ArchiveInfo {
        version: header.version,
        original_size: header.original_size,
        archive_size,
    })
}

pub fn inspect_archive(input: &Path) -> Result<ArchiveInfo> {
    let (_, header, archive_size) = open_archive(input)?;
    Ok(ArchiveInfo {
        version: header.version,
        original_size: header.original_size,
        archive_size,
    })
}

/// Opens an archive and parses its header, leaving the reader positioned at
/// the start of the compressed payload.
fn open_archive(input: &Path) -> Result<(BufReader<File>, Header, u64)> {
    let file = File::open(input)
        .with_context(|| format!("cannot open archive: {}", input.display()))?;
    let archive_size = file.metadata()?.len();
    let mut reader = BufReader::new(file);
    let header = Header::read_from(&mut reader).context("invalid XARC header")?;
    Ok((reader, header, archive_size))
}
