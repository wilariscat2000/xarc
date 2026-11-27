mod common;

use std::fs;

use common::{sample_data, TempDir};
use xarc::core::{inspect_archive, pack_file, unpack_file};

#[test]
fn pack_unpack_roundtrip_preserves_bytes() {
    let dir = TempDir::new();
    let (input, archive, output) = (dir.path("in.bin"), dir.path("a.xarc"), dir.path("out.bin"));

    let data = sample_data(250_000);
    fs::write(&input, &data).unwrap();

    pack_file(&input, &archive, 1, false).unwrap();
    unpack_file(&archive, &output, false).unwrap();

    assert_eq!(fs::read(&output).unwrap(), data);
}

#[test]
fn roundtrip_empty_file() {
    let dir = TempDir::new();
    let (input, archive, output) = (dir.path("in.bin"), dir.path("a.xarc"), dir.path("out.bin"));

    fs::write(&input, b"").unwrap();
    pack_file(&input, &archive, 1, false).unwrap();
    unpack_file(&archive, &output, false).unwrap();

    assert_eq!(fs::read(&output).unwrap(), b"");
    assert_eq!(inspect_archive(&archive).unwrap().original_size, 0);
}

#[test]
fn roundtrip_at_various_levels() {
    let dir = TempDir::new();
    let input = dir.path("in.bin");
    let data = sample_data(100_000);
    fs::write(&input, &data).unwrap();

    for level in [-7, 1, 9, 19] {
        let archive = dir.path(&format!("l{level}.xarc"));
        let output = dir.path(&format!("l{level}.out"));
        pack_file(&input, &archive, level, false).unwrap();
        unpack_file(&archive, &output, false).unwrap();
        assert_eq!(fs::read(&output).unwrap(), data, "level {level}");
    }
}

#[test]
fn header_records_actual_size_and_compressible_data_shrinks() {
    let dir = TempDir::new();
    let (input, archive) = (dir.path("in.bin"), dir.path("a.xarc"));
    fs::write(&input, vec![0u8; 1_000_000]).unwrap();

    pack_file(&input, &archive, 3, false).unwrap();

    let info = inspect_archive(&archive).unwrap();
    assert_eq!(info.original_size, 1_000_000);
    assert!(info.archive_size < 10_000, "archive was {}", info.archive_size);
}

#[test]
fn pack_refuses_to_overwrite_without_force() {
    let dir = TempDir::new();
    let (input, archive) = (dir.path("in.bin"), dir.path("a.xarc"));
    fs::write(&input, b"hello").unwrap();
    fs::write(&archive, b"precious").unwrap();

    assert!(pack_file(&input, &archive, 1, false).is_err());
    assert_eq!(fs::read(&archive).unwrap(), b"precious");
}

#[test]
fn pack_force_replaces_existing_output() {
    let dir = TempDir::new();
    let (input, archive, output) = (dir.path("in.bin"), dir.path("a.xarc"), dir.path("out.bin"));
    fs::write(&input, b"hello").unwrap();
    fs::write(&archive, b"old contents").unwrap();

    pack_file(&input, &archive, 1, true).unwrap();
    unpack_file(&archive, &output, false).unwrap();

    assert_eq!(fs::read(&output).unwrap(), b"hello");
}

#[test]
fn unpack_refuses_to_overwrite_without_force_but_force_works() {
    let dir = TempDir::new();
    let (input, archive, output) = (dir.path("in.bin"), dir.path("a.xarc"), dir.path("out.bin"));
    fs::write(&input, b"hello").unwrap();
    pack_file(&input, &archive, 1, false).unwrap();
    fs::write(&output, b"precious").unwrap();

    assert!(unpack_file(&archive, &output, false).is_err());
    assert_eq!(fs::read(&output).unwrap(), b"precious");

    unpack_file(&archive, &output, true).unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"hello");
}

#[test]
fn input_and_output_must_be_different_files() {
    let dir = TempDir::new();
    let input = dir.path("in.bin");
    fs::write(&input, b"hello").unwrap();

    // Same path.
    assert!(pack_file(&input, &input, 1, true).is_err());
    // Same file spelled differently (`<dir>/./in.bin`).
    let alias = dir.path(".").join("in.bin");
    assert!(pack_file(&input, &alias, 1, true).is_err());

    assert_eq!(fs::read(&input).unwrap(), b"hello");
}

#[test]
fn pack_rejects_directory_and_missing_input_without_creating_output() {
    let dir = TempDir::new();
    let archive = dir.path("a.xarc");

    assert!(pack_file(&dir.path("."), &archive, 1, false).is_err());
    assert!(pack_file(&dir.path("missing.bin"), &archive, 1, false).is_err());
    assert!(!archive.exists());
}

#[test]
fn failed_pack_with_force_keeps_existing_output() {
    let dir = TempDir::new();
    let archive = dir.path("a.xarc");
    fs::write(&archive, b"precious").unwrap();

    assert!(pack_file(&dir.path("missing.bin"), &archive, 1, true).is_err());
    assert_eq!(fs::read(&archive).unwrap(), b"precious");
}

#[test]
fn no_temporary_files_are_left_behind() {
    let dir = TempDir::new();
    let (input, archive, output) = (dir.path("in.bin"), dir.path("a.xarc"), dir.path("out.bin"));
    fs::write(&input, sample_data(10_000)).unwrap();

    pack_file(&input, &archive, 1, false).unwrap();
    unpack_file(&archive, &output, false).unwrap();

    assert_eq!(dir.entries(), ["a.xarc", "in.bin", "out.bin"]);
}
