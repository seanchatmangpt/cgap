//! L02-cgap court: `zeroize` is a RUNTIME dependency of cgap-crypto.
//!
//! The pre-L02 manifest carried `zeroize` only under `[dev-dependencies]`
//! (kept for the lease.rs AE8 court's rlib scan) while `mldsa.rs` used a
//! hand-rolled wipe module. Secret wiping is a runtime property, so the
//! manifest must declare it in `[dependencies]`, without default features
//! (the crate is `no_std`).
//!
//! The court reads the REAL `Cargo.toml` and also runs the same section
//! parser over planted-fault manifests (Red Witnesses): a dev-only
//! declaration and a default-features declaration must both be refused, so
//! the check cannot pass vacuously. It also pins that no second hand-rolled
//! wipe implementation remains in `src/`.

use std::path::Path;

/// Lines of a TOML table, excluding the header, up to the next `[`-header.
fn section<'a>(manifest: &'a str, header: &str) -> Vec<&'a str> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == header;
            continue;
        }
        if inside && !t.is_empty() && !t.starts_with('#') {
            out.push(t);
        }
    }
    out
}

/// `Ok` iff `[dependencies]` declares zeroize with `default-features = false`.
fn zeroize_runtime_verdict(manifest: &str) -> Result<(), String> {
    let deps = section(manifest, "[dependencies]");
    let Some(line) = deps.iter().find(|l| l.starts_with("zeroize")) else {
        return Err("zeroize absent from [dependencies]".into());
    };
    if !line.contains("default-features = false") {
        return Err(format!("zeroize must be default-features = false: {line}"));
    }
    Ok(())
}

#[test]
fn zeroize_is_a_runtime_dependency_in_the_real_manifest() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let manifest = std::fs::read_to_string(&path).expect("read cgap-crypto Cargo.toml");
    assert_eq!(zeroize_runtime_verdict(&manifest), Ok(()), "{}", path.display());
}

#[test]
fn court_refuses_planted_dev_only_zeroize() {
    let planted = "[package]\nname = \"x\"\n\n[dependencies]\ncgap-blake3 = \"1\"\n\n\
                   [dev-dependencies]\nzeroize = { version = \"1\", default-features = false }\n";
    assert!(
        zeroize_runtime_verdict(planted).is_err(),
        "VACUOUS COURT: dev-only zeroize accepted as runtime"
    );
}

#[test]
fn court_refuses_planted_default_features_zeroize() {
    let planted = "[dependencies]\nzeroize = \"1\"\n";
    assert!(
        zeroize_runtime_verdict(planted).is_err(),
        "VACUOUS COURT: default-features zeroize accepted"
    );
}

#[test]
fn no_hand_rolled_wipe_primitive_remains() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mldsa = std::fs::read_to_string(src.join("mldsa.rs")).expect("read mldsa.rs");
    assert!(
        !mldsa.contains("compiler_fence") && !mldsa.contains("black_box(&*self)"),
        "mldsa.rs still carries the hand-rolled volatile wipe"
    );
    assert!(
        mldsa.contains("pub use zeroize::Zeroizing"),
        "mldsa.rs wipe module must alias zeroize::Zeroizing"
    );
}
