//! L02-cgap: loud skip marker for `l02_pccf_court` when the `aoq4-frame`
//! feature is off. The PCCF court needs the alloc + aes-gcm frame layer; a
//! default-feature run cannot exercise it, so this test names that fact
//! instead of letting the court vanish silently. With the feature on, this
//! file asserts nothing (the real court runs).

#[cfg(not(feature = "aoq4-frame"))]
#[test]
fn pccf_court_skipped_feature_off() {
    eprintln!(
        "[SKIP] l02_pccf_court: feature `aoq4-frame` is off; run \
         `cargo test -p cgap-aoq --features aoq4-frame --test l02_pccf_court`"
    );
}
