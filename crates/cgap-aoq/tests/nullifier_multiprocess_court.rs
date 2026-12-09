// Lane C03 cgap-nullifier-store: real multi-process race on one NullifierDirStore dir.
use std::path::PathBuf;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_aoq4_cgap_spend");

fn tmp(tag: &str) -> PathBuf {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("aoq4-cgap-null-{tag}-{}-{n}", std::process::id()))
}

/// Spawn one child per lease, all blocked on a gate file; release; return (code, stdout) each.
fn race(dir: &PathBuf, leases: &[String]) -> Vec<(i32, String)> {
    std::fs::create_dir_all(dir).unwrap();
    let gate = dir.join("GATE");
    let kids: Vec<_> = leases
        .iter()
        .map(|l| {
            Command::new(BIN)
                .arg(dir.join("store"))
                .arg(l)
                .arg(&gate)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    std::fs::write(&gate, b"go").unwrap();
    kids.into_iter()
        .map(|k| {
            let o = k.wait_with_output().unwrap();
            (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
        })
        .collect()
}

#[test]
fn eight_processes_one_lease_exactly_one_admitted() {
    let dir = tmp("one");
    let lease = "ab".repeat(32);
    let res = race(&dir, &vec![lease; 8]);
    let admitted = res.iter().filter(|(c, s)| *c == 0 && s.trim() == "ADMITTED").count();
    let refused = res.iter().filter(|(c, s)| *c == 85 && s.trim() == "REFUSED 0xE585").count();
    let spent = std::fs::read_dir(dir.join("store")).unwrap().count();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((admitted, refused, spent), (1, 7, 1), "{res:?}");
}

#[test]
fn sixty_four_distinct_leases_all_admitted() {
    let dir = tmp("many");
    let leases: Vec<String> = (0..64u32).map(|i| format!("{i:08x}{}", "cd".repeat(28))).collect();
    let res = race(&dir, &leases);
    let admitted = res.iter().filter(|(c, s)| *c == 0 && s.trim() == "ADMITTED").count();
    let spent = std::fs::read_dir(dir.join("store")).unwrap().count();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((admitted, spent), (64, 64), "{res:?}");
}

// Differential vs the canonical fmam-aoq4 store: same SHA-512(lease)-hex file name and the full
// 64-byte digest as content. Golden derived with python3 hashlib (lease = b"golden-lease-aoq4-differential"):
//   python3 -c "import hashlib;print(hashlib.sha512(b'golden-lease-aoq4-differential').hexdigest())"
#[test]
fn spent_file_name_and_content_match_the_canonical_store_golden() {
    const LEASE_HEX: &str = "676f6c64656e2d6c656173652d616f71342d646966666572656e7469616c";
    const DIGEST_HEX: &str = "126c4c16cc9ea57ee41623fcfbb041c38ad09abec1ab1c9d30dc7bf0f82562454a3ed652ba3426ee7a5d1b45c6d289087c58e3a1007f242bd1a5900ba816e404";
    let dir = tmp("golden");
    let res = race(&dir, &[LEASE_HEX.to_string()]);
    assert_eq!(res[0].0, 0, "{res:?}");
    let store = dir.join("store");
    let names: Vec<String> = std::fs::read_dir(&store)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, vec![format!("{DIGEST_HEX}.spent")]);
    let content = std::fs::read(store.join(&names[0])).unwrap();
    let want: Vec<u8> = (0..64)
        .map(|i| u8::from_str_radix(&DIGEST_HEX[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(content, want);
}
