use std::io;

/// Errors that describe a malformed or unsupported XARC container.
#[derive(Debug)]
pub enum XarcError {
    /// The input is shorter than the fixed 16-byte header.
    TooShort,
    InvalidMagic,
    UnsupportedVersion(u8),
    UnsupportedFlags(u8),
    /// The reserved header bytes must be zero in v1.
    NonZeroReserved,
    SizeMismatch { expected: u64, actual: u64 },
    Io(io::Error),
}

impl std::fmt::Display for XarcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "file is too short to be an XARC archive"),
            Self::InvalidMagic => write!(f, "not an XARC archive (invalid magic bytes)"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported XARC version: {v}"),
            Self::UnsupportedFlags(v) => write!(f, "unsupported XARC flags: {v:#04x}"),
            Self::NonZeroReserved => write!(f, "reserved header bytes must be zero"),
            Self::SizeMismatch { expected, actual } => write!(
                f,
                "decompressed size mismatch: header says {expected} bytes, got {actual}"
            ),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for XarcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for XarcError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}
