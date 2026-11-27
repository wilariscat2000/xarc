use std::io::{self, Read, Write};

use zstd::stream::write::Encoder;

/// Compresses `reader` into one Zstandard frame and returns the number of
/// uncompressed bytes that were actually read.
///
/// The frame carries a content checksum, so corruption of the payload is
/// detected on decompression even when the decoded length happens to match.
pub fn compress<R: Read, W: Write>(mut reader: R, writer: W, level: i32) -> io::Result<u64> {
    let mut encoder = Encoder::new(writer, level)?;
    encoder.include_checksum(true)?;
    let read = io::copy(&mut reader, &mut encoder)?;
    encoder.finish()?;
    Ok(read)
}
