# XARC

XARC is an experimental archive format written in Rust. The first milestone focuses on a small, streaming single-file container using Zstandard.

## Current status: v0.1.1

- [x] Versioned binary header
- [x] Streaming Zstandard compression/decompression
- [x] CLI: `pack`, `unpack`, `info`, `test`
- [x] Refuse to overwrite output unless `--force` is supplied
- [x] Atomic output: results are written to a temporary file and renamed into place, so a failed run never destroys an existing output file or leaves a partial one
- [x] Integrity: Zstandard content checksum on new archives, header size verified, trailing data rejected
- [x] Decompression is capped at the size declared in the header (guards against decompression bombs)
- [x] Refuse to use the input file as the output (including via `./path`, symlinks, hard links)
- [ ] Multi-file archives and directory traversal
- [ ] Adaptive compression / store mode
- [ ] Authenticated encryption
- [ ] Parallel processing
- [ ] Benchmark suite

**Security note:** v0.1 archives are not encrypted and provide no cryptographic authenticity. The checksum only detects accidental corruption; anyone can modify an archive and recompute it. Do not use them to store secrets or treat them as tamper-proof.

## Build

Install Rust from https://rustup.rs, then:

```sh
cargo build --release
cargo test
```

## Usage

```sh
# Compress (levels -7..=22, default 1)
xarc pack input.bin output.xarc
xarc pack input.bin output.xarc --level 3
xarc pack input.bin output.xarc --level -3

# Decompress
xarc unpack output.xarc restored.bin

# Replace an existing output
xarc pack input.bin output.xarc --force

# Inspect header metadata
xarc info output.xarc

# Fully verify an archive (checksum + size) without writing anything
xarc test output.xarc
```

Errors are printed as `xarc: error: ...` and the process exits with a non-zero status.

## XARC v1 container layout

| Offset | Size | Field |
|---:|---:|---|
| 0 | 4 | Magic bytes: `XARC` |
| 4 | 1 | Format version (`1`) |
| 5 | 1 | Flags (zero in v1) |
| 6 | 2 | Reserved (zero) |
| 8 | 8 | Original size, unsigned little-endian |
| 16 | variable | One Zstandard frame through EOF |

The header is 16 bytes. The compressed payload is exactly one Zstandard frame and nothing may follow it. Version 1 stores one input file's bytes; its original filename is not stored yet.

`pack` writes the header last (it seeks back to patch the real size), so the recorded size always matches what was actually compressed. Archives written by v0.1.0 have the same layout; they simply lack the Zstandard content checksum and so get weaker corruption detection when read.

## Design constraints

Compression happens before encryption in the eventual encrypted format. Encryption will be added using a vetted authenticated-encryption library; XARC will not invent its own cipher or key-derivation function.
