mod common;

use std::{fs, path::PathBuf};

use common::{sample_data, TempDir};
use xarc::core::{pack_file, test_archive, unpack_file};

const LEN: usize = 100_000;

/// Packs `LEN` bytes of sample data into `<dir>/good.xarc` and returns its path.
fn good_archive(dir: &TempDir) -> PathBuf {
    let input = dir.path("in.bin");
    let archive = dir.path("good.xarc");
    fs::write(&input, sample_data(LEN)).unwrap();
    pack_file(&input, &archive, 1, false).unwrap();
    fs::remove_file(&input).unwrap();
    archive
}

/// Applies `mutate` to a copy of the good archive and returns the new path.
fn tampered(dir: &TempDir, mutate: impl FnOnce(&mut Vec<u8>)) -> PathBuf {
    let good = good_archive(dir);
    let mut bytes = fs::read(&good).unwrap();
    mutate(&mut bytes);
    let bad = dir.path("bad.xarc");
    fs::write(&bad, bytes).unwrap();
    bad
}

/// Asserts that unpacking fails and leaves nothing but `bad.xarc`/`good.xarc` behind.
fn assert_unpack_fails_cleanly(dir: &TempDir, bad: &PathBuf) {
    let output = dir.path("out.bin");
    assert!(unpack_file(bad, &output, false).is_err());
    assert!(!output.exists(), "failed unpack must not leave an output file");
    assert_eq!(dir.entries(), ["bad.xarc", "good.xarc"]);
}

#[test]
fn good_archive_verifies() {
    let dir = TempDir::new();
    let archive = good_archive(&dir);
    let info = test_archive(&archive).unwrap();
    assert_eq!(info.original_size, LEN as u64);
}

#[test]
fn rejects_wrong_magic_and_short_files() {
    let dir = TempDir::new();
    let _ = good_archive(&dir);

    let bad = dir.path("bad.xarc");
    fs::write(&bad, b"definitely not an xarc archive").unwrap();
    assert_unpack_fails_cleanly(&dir, &bad);

    fs::write(&bad, b"XA").unwrap();
    assert_unpack_fails_cleanly(&dir, &bad);
}

#[test]
fn rejects_unsupported_version_flags_and_reserved_bytes() {
    for (index, value) in [(4usize, 2u8), (5, 1), (6, 1), (7, 1)] {
        let dir = TempDir::new();
        let bad = tampered(&dir, |b| b[index] = value);
        assert_unpack_fails_cleanly(&dir, &bad);
    }
}

#[test]
fn rejects_header_claiming_smaller_size() {
    let dir = TempDir::new();
    let bad = tampered(&dir, |b| b[8..16].copy_from_slice(&10u64.to_le_bytes()));
    assert_unpack_fails_cleanly(&dir, &bad);
    assert!(test_archive(&bad).is_err());
}

#[test]
fn rejects_header_claiming_larger_size() {
    let dir = TempDir::new();
    let bad = tampered(&dir, |b| {
        b[8..16].copy_from_slice(&(LEN as u64 + 1).to_le_bytes())
    });
    assert_unpack_fails_cleanly(&dir, &bad);
    assert!(test_archive(&bad).is_err());
}

#[test]
fn rejects_truncated_payload() {
    let dir = TempDir::new();
    let bad = tampered(&dir, |b| {
        let keep = b.len() - 8;
        b.truncate(keep);
    });
    assert_unpack_fails_cleanly(&dir, &bad);
    assert!(test_archive(&bad).is_err());
}

#[test]
fn rejects_corrupted_checksum_byte() {
    let dir = TempDir::new();
    let bad = tampered(&dir, |b| {
        let last = b.len() - 1;
        b[last] ^= 0xFF;
    });
    assert_unpack_fails_cleanly(&dir, &bad);
    assert!(test_archive(&bad).is_err());
}

#[test]
fn rejects_corrupted_payload_body() {
    let dir = TempDir::new();
    let bad = tampered(&dir, |b| {
        let mid = b.len() / 2;
        for byte in &mut b[mid..mid + 4] {
            *byte ^= 0xFF;
        }
    });
    assert_unpack_fails_cleanly(&dir, &bad);
    assert!(test_archive(&bad).is_err());
}

#[test]
fn rejects_trailing_data_after_frame() {
    let dir = TempDir::new();
    let bad = tampered(&dir, |b| b.extend_from_slice(b"junk"));
    assert_unpack_fails_cleanly(&dir, &bad);
    assert!(test_archive(&bad).is_err());
}

#[test]
fn failed_unpack_with_force_keeps_existing_output() {
    let dir = TempDir::new();
    let bad = tampered(&dir, |b| {
        let last = b.len() - 1;
        b[last] ^= 0xFF;
    });
    let output = dir.path("out.bin");
    fs::write(&output, b"precious").unwrap();

    assert!(unpack_file(&bad, &output, true).is_err());

    assert_eq!(fs::read(&output).unwrap(), b"precious");
    assert_eq!(dir.entries(), ["bad.xarc", "good.xarc", "out.bin"]);
}
