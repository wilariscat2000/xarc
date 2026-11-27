mod common;

use std::{fs, process::Command};

use common::TempDir;

fn xarc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_xarc"))
}

#[test]
fn pack_info_test_unpack_via_cli() {
    let dir = TempDir::new();
    let (input, archive, output) = (dir.path("in.txt"), dir.path("a.xarc"), dir.path("out.txt"));
    fs::write(&input, b"hello hello hello hello").unwrap();

    let status = xarc().arg("pack").arg(&input).arg(&archive).status().unwrap();
    assert!(status.success());

    let info = xarc().arg("info").arg(&archive).output().unwrap();
    assert!(info.status.success());
    assert!(String::from_utf8_lossy(&info.stdout).contains("Original size:   23 bytes"));

    assert!(xarc().arg("test").arg(&archive).status().unwrap().success());

    let status = xarc().arg("unpack").arg(&archive).arg(&output).status().unwrap();
    assert!(status.success());
    assert_eq!(fs::read(&output).unwrap(), b"hello hello hello hello");
}

#[test]
fn negative_levels_are_accepted_and_out_of_range_rejected() {
    let dir = TempDir::new();
    let (input, archive) = (dir.path("in.txt"), dir.path("a.xarc"));
    fs::write(&input, b"data data data").unwrap();

    let ok = xarc()
        .arg("pack")
        .arg(&input)
        .arg(&archive)
        .args(["--level", "-3"])
        .status()
        .unwrap();
    assert!(ok.success());

    let bad = xarc()
        .arg("pack")
        .arg(&input)
        .arg(dir.path("b.xarc"))
        .args(["--level", "99"])
        .status()
        .unwrap();
    assert!(!bad.success());
}

#[test]
fn errors_print_a_message_and_exit_nonzero() {
    let dir = TempDir::new();
    let out = xarc()
        .arg("unpack")
        .arg(dir.path("missing.xarc"))
        .arg(dir.path("out.bin"))
        .output()
        .unwrap();

    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("xarc: error:"));
}
