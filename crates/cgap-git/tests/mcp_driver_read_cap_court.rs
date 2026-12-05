//! READ cap court (W205): `Driver::dispatch` READ refuses oversized and
//! non-regular files and still serves a small regular file (control).
//! Real files in a real temp dir; FIFO leg uses the real `mkfifo` binary
//! (no libc dev-dep) and records a loud skip if it is unavailable.

#![cfg(feature = "std")]

use cgap_git::mcp_driver::{Driver, ProtocolError, MAX_READ};
use std::path::PathBuf;

fn sandbox(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cgap-w205-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("sandbox dir");
    dir
}

#[test]
fn small_regular_file_is_served() {
    let dir = sandbox("ok");
    std::fs::write(dir.join("small.bin"), b"hello").expect("write");
    let mut d = Driver::new(dir.to_str().expect("utf8"));
    let out = d.dispatch(b"READ small.bin\n").expect("control read");
    assert_eq!(out.read.as_deref(), Some(&b"hello"[..]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_at_cap_plus_one_is_refused_too_large() {
    let dir = sandbox("big");
    let f = std::fs::File::create(dir.join("big.bin")).expect("create");
    f.set_len(MAX_READ + 1).expect("sparse len");
    drop(f);
    let mut d = Driver::new(dir.to_str().expect("utf8"));
    let err = d
        .dispatch(b"READ big.bin\n")
        .expect_err("oversized refused");
    assert_eq!(err, ProtocolError::TooLarge(MAX_READ + 1));
    // Boundary control: exactly MAX_READ is accepted.
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(dir.join("big.bin"))
        .expect("reopen");
    f.set_len(MAX_READ).expect("shrink");
    drop(f);
    let out = d.dispatch(b"READ big.bin\n").expect("at-cap read");
    assert_eq!(out.read.map(|v| v.len() as u64), Some(MAX_READ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn fifo_is_refused_without_blocking() {
    let dir = sandbox("fifo");
    let fifo = dir.join("pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !made {
        let _ = std::fs::remove_dir_all(&dir);
        if std::env::var("CGAP_ALLOW_SKIP_PREREQ").as_deref() == Ok("1") {
            println!("[SKIP] mkfifo unavailable — FIFO leg unexecuted");
            return;
        }
        panic!("MISSING PREREQUISITE: mkfifo binary");
    }
    let mut d = Driver::new(dir.to_str().expect("utf8"));
    let err = d.dispatch(b"READ pipe\n").expect_err("fifo refused");
    assert_eq!(err, ProtocolError::EmptyField);
    let _ = std::fs::remove_dir_all(&dir);
}
