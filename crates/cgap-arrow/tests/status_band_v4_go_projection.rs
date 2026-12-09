// AOQ4 v26.12.8 lane C01 go-b-band: Go projection court for the B-band (shells out to script).
//
//! Runs `scripts/aoq4_go_band_check.sh` (Go table parsed from `include/cgap_aoq4.h`
//! vs Rust table parsed from `status_band_v4.rs`). Script exit 77 = no go
//! toolchain: typed skip on stderr, never a pass claim. Any other nonzero
//! exit fails.

#![cfg(test)]
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate parent")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

#[test]
fn go_b_band_projection_matches_rust_table() {
    let script = root().join("scripts/aoq4_go_band_check.sh");
    let out = Command::new("bash")
        .arg(&script)
        .output()
        .expect("bash runs the go band script");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    match out.status.code() {
        Some(0) => {
            assert!(stdout.contains("OK: Go B-band table == Rust table"), "{stdout}");
        }
        Some(77) => {
            eprintln!("SKIP(BLOCKED no go toolchain): go B-band projection not run: {stderr}");
        }
        other => panic!("go B-band projection FAILED exit={other:?}\n{stdout}\n{stderr}"),
    }
}

#[test]
fn go_script_detects_mutated_rust_table() {
    // Anti-vacuity: a real temp copy of the Rust table with one word flipped must fail.
    let src = std::fs::read_to_string(root().join("crates/cgap-arrow/src/status_band_v4.rs"))
        .expect("rust table readable");
    let mutated = src.replacen("0x4347B003", "0x4347B0FF", 1);
    assert_ne!(src, mutated, "mutation applied");
    let dir = std::env::temp_dir().join(format!("aoq4_go_mut_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    let f = dir.join("status_band_v4.rs");
    std::fs::write(&f, mutated).expect("write mutant");
    let out = Command::new("bash")
        .arg(root().join("scripts/aoq4_go_band_check.sh"))
        .env("AOQ4_RS", &f)
        .output()
        .expect("bash runs");
    let _ = std::fs::remove_dir_all(&dir);
    match out.status.code() {
        Some(77) => eprintln!("SKIP(BLOCKED no go toolchain): mutation court not run"),
        Some(1) => {}
        other => panic!("mutated table must exit 1, got {other:?}"),
    }
}
