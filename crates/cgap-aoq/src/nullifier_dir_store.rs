// Lane C03 cgap-nullifier-store: cross-process Phi_lease spend store (port of fmam-aoq4 nullifier.rs).
// One <sha512_hex>.spent file per spent lease, created O_CREAT|O_EXCL. Requires std (host-only module).
extern crate std;

use crate::aoq4_kdf::sha512;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::string::String;

/// AOQ4 refusal E585: lease already spent.
pub const E585_LEASE_SPENT: u16 = 0xE585;
/// AOQ4 refusal E586: budget/capacity (io failure on the store).
pub const E586_BUDGET: u16 = 0xE586;

/// Spend refusal carrying its AOQ4 wire code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullifierRefusal {
    LeaseSpent,
    Io,
}

impl NullifierRefusal {
    pub const fn code(self) -> u16 {
        match self {
            Self::LeaseSpent => E585_LEASE_SPENT,
            Self::Io => E586_BUDGET,
        }
    }
}

/// Directory-backed spend store; the filesystem is the cross-process arbiter.
#[derive(Debug, Clone)]
pub struct NullifierDirStore {
    dir: PathBuf,
}

fn hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 15) as usize] as char);
    }
    s
}

impl NullifierDirStore {
    /// Open (creating if needed) the spend directory.
    pub fn open(dir: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        Ok(Self { dir: dir.to_path_buf() })
    }

    /// Spend a lease. Returns the full 64-byte SHA-512(phi_lease) digest.
    /// Already spent -> E585; any other io failure -> E586.
    pub fn spend_sha512(&self, phi_lease: &[u8]) -> Result<[u8; 64], NullifierRefusal> {
        let digest = sha512(phi_lease);
        let path = self.dir.join(std::format!("{}.spent", hex(&digest)));
        let mut f = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(NullifierRefusal::LeaseSpent)
            }
            Err(_) => return Err(NullifierRefusal::Io),
        };
        let io_fail = |_: io::Error| NullifierRefusal::Io;
        f.write_all(&digest).map_err(io_fail)?;
        f.sync_all().map_err(io_fail)?;
        drop(f);
        File::open(&self.dir).and_then(|d| d.sync_all()).map_err(io_fail)?;
        Ok(digest)
    }

    /// Spend a lease. Returns lease_nullifier_256 = SHA-512(phi_lease)[0..32].
    /// Already spent -> E585; any other io failure -> E586.
    pub fn spend(&self, phi_lease: &[u8]) -> Result<[u8; 32], NullifierRefusal> {
        let digest = self.spend_sha512(phi_lease)?;
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest[..32]);
        Ok(out)
    }
}
