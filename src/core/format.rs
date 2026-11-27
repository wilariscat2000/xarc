use std::io::{self, Read, Write};

use crate::error::XarcError;

pub const MAGIC: &[u8; 4] = b"XARC";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 16;

// v1 header:
// 0..4   magic ("XARC")
// 4      version
// 5      flags (must be zero in v1)
// 6..8   reserved (must be zero)
// 8..16  uncompressed size, little-endian u64
//
// The remainder of the file is exactly one Zstandard frame.
// There is deliberately no compressed-size field: the Zstd frame
// terminates itself, and the archive payload runs to EOF.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub version: u8,
    pub flags: u8,
    pub original_size: u64,
}

impl Header {
    pub fn new(original_size: u64) -> Self {
        Self {
            version: VERSION,
            flags: 0,
            original_size,
        }
    }

    pub fn to_bytes(&self) -> [u8; HEADER_LEN] {
        let mut bytes = [0u8; HEADER_LEN];
        bytes[0..4].copy_from_slice(MAGIC);
        bytes[4] = self.version;
        bytes[5] = self.flags;
        // bytes[6..8] stay zero (reserved)
        bytes[8..16].copy_from_slice(&self.original_size.to_le_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8; HEADER_LEN]) -> Result<Self, XarcError> {
        if bytes[0..4] != MAGIC[..] {
            return Err(XarcError::InvalidMagic);
        }
        let version = bytes[4];
        if version != VERSION {
            return Err(XarcError::UnsupportedVersion(version));
        }
        let flags = bytes[5];
        if flags != 0 {
            return Err(XarcError::UnsupportedFlags(flags));
        }
        if bytes[6] != 0 || bytes[7] != 0 {
            return Err(XarcError::NonZeroReserved);
        }

        let mut size = [0u8; 8];
        size.copy_from_slice(&bytes[8..16]);

        Ok(Self {
            version,
            flags,
            original_size: u64::from_le_bytes(size),
        })
    }

    pub fn write_to<W: Write>(&self, mut writer: W) -> io::Result<()> {
        writer.write_all(&self.to_bytes())
    }

    pub fn read_from<R: Read>(mut reader: R) -> Result<Self, XarcError> {
        let mut bytes = [0u8; HEADER_LEN];
        match reader.read_exact(&mut bytes) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                return Err(XarcError::TooShort);
            }
            Err(e) => return Err(e.into()),
        }
        Self::from_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_roundtrip() {
        let header = Header::new(0x0102_0304_0506_0708);
        let bytes = header.to_bytes();
        assert_eq!(&bytes[0..4], b"XARC");
        assert_eq!(Header::from_bytes(&bytes).unwrap(), header);
    }

    #[test]
    fn rejects_bad_magic() {
        let mut bytes = Header::new(1).to_bytes();
        bytes[0] = b'Z';
        assert!(matches!(
            Header::from_bytes(&bytes),
            Err(XarcError::InvalidMagic)
        ));
    }

    #[test]
    fn rejects_unknown_version_flags_and_reserved() {
        let mut bytes = Header::new(1).to_bytes();
        bytes[4] = 2;
        assert!(matches!(
            Header::from_bytes(&bytes),
            Err(XarcError::UnsupportedVersion(2))
        ));

        let mut bytes = Header::new(1).to_bytes();
        bytes[5] = 1;
        assert!(matches!(
            Header::from_bytes(&bytes),
            Err(XarcError::UnsupportedFlags(1))
        ));

        let mut bytes = Header::new(1).to_bytes();
        bytes[7] = 9;
        assert!(matches!(
            Header::from_bytes(&bytes),
            Err(XarcError::NonZeroReserved)
        ));
    }

    #[test]
    fn short_input_is_reported_as_too_short() {
        let result = Header::read_from(&b"XARC"[..]);
        assert!(matches!(result, Err(XarcError::TooShort)));
    }
}
