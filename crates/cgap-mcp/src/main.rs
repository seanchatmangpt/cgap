//! cgap-mcpd — MCP-JSON <-> wire-shm translation daemon (line-delimited JSON-RPC 2.0).
//!
//! Usage: cgap-mcpd [RING_PATH]
//!   RING_PATH defaults to $CGAP_MCP_RING, else /tmp/cgap-mcpd-<pid>.ring

use cgap_mcp::{
    handle_line, open_ring, oversize_response, read_line_bounded, LineRead, MAX_LINE_BYTES,
};
use std::io::Write;
use std::path::{Path, PathBuf};

/// V2611-4167: refuse a ring path that is a symlink (live or dangling: a
/// dangling link would make `create` write through to the link target) or
/// an existing non-regular file. An existing regular file is opened by
/// `open_ring` (`WireRing::open`), never recreated/truncated here.
fn ring_path_refusal(path: &Path) -> Option<String> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Some("symlink".to_string()),
        Ok(m) if !m.file_type().is_file() => Some("not a regular file".to_string()),
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("stat failed: {}", e)),
    }
}

fn main() {
    let ring_path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| std::env::var("CGAP_MCP_RING").ok().map(PathBuf::from))
        .unwrap_or_else(|| std::env::temp_dir().join(format!("cgap-mcpd-{}.ring", std::process::id())));
    if let Some(why) = ring_path_refusal(&ring_path) {
        eprintln!("cgap-mcpd: ring path refused: {}", why);
        std::process::exit(2);
    }
    let mut ring = match open_ring(&ring_path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cgap-mcpd: ring open failed: {}", e);
            std::process::exit(2);
        }
    };
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut input = stdin.lock();
    loop {
        let line = match read_line_bounded(&mut input, MAX_LINE_BYTES) {
            Ok(LineRead::Text(l)) => l,
            Ok(LineRead::Oversize) => {
                if writeln!(stdout, "{}", oversize_response()).is_err() {
                    break;
                }
                let _ = stdout.flush();
                continue;
            }
            Ok(LineRead::Eof) => break,
            Err(e) => {
                eprintln!("cgap-mcpd: stdin read failed: {}", e);
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(resp) = handle_line(&line, &mut ring) {
            if writeln!(stdout, "{}", resp).is_err() {
                break;
            }
            let _ = stdout.flush();
        }
    }
}

#[cfg(test)]
mod ring_path_court {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cgap-mcp-w276-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("scratch dir");
        d
    }

    /// Anti-vacuity: deleting the `is_symlink` arm makes the symlink asserts
    /// (live and dangling) fail, since both would fall to `Ok(_) => None` /
    /// `NotFound => None` respectively.
    #[cfg(unix)]
    #[test]
    fn symlink_ring_paths_are_refused_and_target_untouched() {
        let d = scratch("sym");
        let target = d.join("victim");
        std::fs::write(&target, b"keep").expect("victim");
        let live = d.join("live.ring");
        std::os::unix::fs::symlink(&target, &live).expect("symlink");
        assert_eq!(ring_path_refusal(&live).as_deref(), Some("symlink"));
        let dangling = d.join("dangling.ring");
        std::os::unix::fs::symlink(d.join("absent"), &dangling).expect("symlink");
        assert_eq!(ring_path_refusal(&dangling).as_deref(), Some("symlink"));
        assert_eq!(std::fs::read(&target).expect("read"), b"keep");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn regular_missing_and_dir_paths_classify() {
        let d = scratch("cls");
        let f = d.join("r.ring");
        assert_eq!(ring_path_refusal(&f), None, "missing path is creatable");
        std::fs::write(&f, b"x").expect("file");
        assert_eq!(ring_path_refusal(&f), None, "regular file opens");
        assert_eq!(std::fs::read(&f).expect("read"), b"x", "not truncated");
        assert!(ring_path_refusal(&d).is_some(), "directory refused");
        let _ = std::fs::remove_dir_all(&d);
    }
}
