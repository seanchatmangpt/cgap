//! Parity and replay-refusal tests for `NullifierDirStore::spend_sha512` vs `spend`.
//! Requires `--features nullifier-fs`.

#![cfg(feature = "nullifier-fs")]

use cgap_aoq::aoq4_kdf::sha512;
use cgap_aoq::nullifier_dir_store::{NullifierDirStore, NullifierRefusal, E585_LEASE_SPENT};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SEQ: AtomicU64 = AtomicU64::new(0);

/// Owned unique temporary directory removed on drop.
struct UniqueTempDir(PathBuf);

impl UniqueTempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock after UNIX_EPOCH")
            .as_nanos();
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "cgap-aoq-spend-sha512-parity-{tag}-{}-{nanos}-{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create unique temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for UniqueTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[test]
fn spend_sha512_returns_full_64_byte_digest() {
    let tmp = UniqueTempDir::new("full-digest");
    let store = NullifierDirStore::open(tmp.path()).expect("open NullifierDirStore");
    let lease = b"cgap-aoq-spend-sha512-full-digest-lease";

    let digest: [u8; 64] = store.spend_sha512(lease).expect("first spend_sha512 succeeds");
    let expected = sha512(lease);

    assert_eq!(digest.len(), 64);
    assert_eq!(digest, expected);
    assert_ne!(&digest[32..64], &[0u8; 32], "upper 32 bytes must be full SHA-512 tail");

    let spent_file = tmp.path().join(format!("{}.spent", to_hex(&digest)));
    let persisted = std::fs::read(&spent_file).expect("spent file must exist");
    assert_eq!(persisted.as_slice(), &digest[..]);
}

#[test]
fn spend_sha512_second_spend_refuses_replay() {
    let tmp = UniqueTempDir::new("replay");
    let store = NullifierDirStore::open(tmp.path()).expect("open NullifierDirStore");
    let lease = b"cgap-aoq-spend-sha512-replay-lease";

    let first = store.spend_sha512(lease).expect("first spend_sha512 succeeds");
    assert_eq!(first, sha512(lease));

    let second = store.spend_sha512(lease);
    assert_eq!(second, Err(NullifierRefusal::LeaseSpent));
    assert_eq!(second.unwrap_err().code(), E585_LEASE_SPENT);

    let cross_spend = store.spend(lease);
    assert_eq!(cross_spend, Err(NullifierRefusal::LeaseSpent));
}

#[test]
fn spend_matches_first_32_bytes_of_spend_sha512() {
    let tmp = UniqueTempDir::new("parity");
    let dir_full = tmp.path().join("full");
    let dir_short = tmp.path().join("short");
    let store_full = NullifierDirStore::open(&dir_full).expect("open full store");
    let store_short = NullifierDirStore::open(&dir_short).expect("open short store");
    let lease = b"cgap-aoq-spend-sha512-prefix-parity-lease";

    let full_digest = store_full.spend_sha512(lease).expect("spend_sha512 succeeds");
    let short_digest = store_short.spend(lease).expect("spend succeeds");

    assert_eq!(short_digest, full_digest[..32]);
    assert_eq!(short_digest, sha512(lease)[..32]);
    assert_eq!(
        store_short.spend_sha512(lease),
        Err(NullifierRefusal::LeaseSpent),
        "spend() and spend_sha512() must share the same replay nullifier"
    );
}
