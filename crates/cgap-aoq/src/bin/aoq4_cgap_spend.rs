// Lane C03 cgap-nullifier-store: CLI helper for the multi-process spend court.
// Usage: aoq4_cgap_spend <dir> <lease-hex> [<gate-file>]; exit 0 ADMITTED, 85 REFUSED E585, 2 other.
use cgap_aoq::nullifier_dir_store::{NullifierDirStore, NullifierRefusal};
use std::path::Path;
use std::time::{Duration, Instant};

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("usage: aoq4_cgap_spend <dir> <lease-hex> [<gate-file>]");
        std::process::exit(2);
    }
    let Some(lease) = unhex(&a[2]) else {
        eprintln!("bad lease hex");
        std::process::exit(2);
    };
    if let Some(gate) = a.get(3) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !Path::new(gate).exists() {
            if Instant::now() >= deadline {
                eprintln!("gate timeout");
                std::process::exit(2);
            }
            std::thread::yield_now();
        }
    }
    let store = match NullifierDirStore::open(Path::new(&a[1])) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("open failed: {e}");
            std::process::exit(2);
        }
    };
    match store.spend(&lease) {
        Ok(_) => println!("ADMITTED"),
        Err(NullifierRefusal::LeaseSpent) => {
            println!("REFUSED 0x{:04X}", NullifierRefusal::LeaseSpent.code());
            std::process::exit(85);
        }
        Err(e) => {
            println!("REFUSED 0x{:04X}", e.code());
            std::process::exit(2);
        }
    }
}
