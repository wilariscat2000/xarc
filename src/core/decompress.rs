use std::io::{self, BufRead, Write};

use zstd::stream::read::Decoder;

/// Refuses to forward more than `remaining` bytes, so a hostile header or
/// decompression bomb cannot make us write unbounded output.
struct LimitedWriter<W> {
    inner: W,
    remaining: u64,
}

impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() as u64 > self.remaining {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decompressed data exceeds the size declared in the header",
            ));
        }
        let written = self.inner.write(buf)?;
        self.remaining -= written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Decodes exactly one Zstandard frame from `reader` into `writer`.
///
/// Fails if more than `limit` bytes would be produced, or if any data
/// follows the frame. Returns the number of bytes written.
pub fn decompress<R: BufRead, W: Write>(mut reader: R, writer: W, limit: u64) -> io::Result<u64> {
    let mut writer = LimitedWriter {
        inner: writer,
        remaining: limit,
    };

    let written = {
        let mut decoder = Decoder::with_buffer(&mut reader)?.single_frame();
        io::copy(&mut decoder, &mut writer)?
    };

    if !reader.fill_buf()?.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected data after the compressed frame",
        ));
    }
    Ok(written)
}
