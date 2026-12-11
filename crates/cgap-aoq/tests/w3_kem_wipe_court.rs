//! W3-01 / B54 court: the cgap-aoq KEM facade returns shared secrets inside
//! `Zeroizing`, so the storage is wiped on drop. Real ML-KEM-768 kernel.
//!
//! Method (mirrors l02_session_wipe_court): the secret lives in a
//! `ManuallyDrop` slot so its backing storage outlives the drop glue; the
//! test runs the real drop (`ManuallyDrop::drop`) and reads the same storage
//! back with a volatile read.
//!
//! Red Witness: a control slot holding a bare `[u8; 32]` copy of the same
//! secret (exactly what the pre-B54 facade returned) is dropped the same way
//! and MUST still hold the secret. A wipe check that passes on the bare copy
//! would be vacuous. A second witness feeds a planted bare-return source
//! line to the static gate, which MUST refuse it.

use cgap_aoq::kem::{decapsulate, encapsulate_with_entropy, SharedSecret};
use cgap_crypto::kem as kernel;
use cgap_crypto::zeroize::Zeroizing;
use core::mem::ManuallyDrop;

fn keypair() -> ([u8; kernel::EK_LEN], [u8; kernel::DK_LEN]) {
    let mut ek = [0u8; kernel::EK_LEN];
    let mut dk = [0u8; kernel::DK_LEN];
    kernel::keygen(&[7u8; 32], &[9u8; 32], &mut ek, &mut dk);
    (ek, dk)
}

/// Compile-time type pin: only a `Zeroizing<[u8; 32]>` satisfies this.
fn pin(_: &Zeroizing<[u8; 32]>) {}

/// Read the 32 bytes behind a `ManuallyDrop` slot after its drop glue ran.
fn read_back<T>(slot: &ManuallyDrop<T>, offset_of_array: impl Fn(&T) -> *const u8) -> [u8; 32] {
    let p = offset_of_array(&**slot);
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        // SAFETY: the slot is a live stack allocation owned by the caller;
        // ManuallyDrop::drop ran destructors but did not free the storage.
        *b = unsafe { core::ptr::read_volatile(p.add(i)) };
    }
    out
}

#[test]
fn return_types_are_zeroizing() {
    let (ek, dk) = keypair();
    let (ct, ss) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    pin(&ss);
    let dec = decapsulate(1, &dk, &ct).expect("decaps");
    pin(&dec);
    let _alias: &SharedSecret = &dec;
    assert_eq!(*dec, *ss, "roundtrip secret must agree through Deref");
    assert_ne!(*ss, [0u8; 32], "secret must be live before drop");
}

#[test]
fn encaps_and_decaps_secrets_are_zeroed_on_drop() {
    let (ek, dk) = keypair();
    let (ct, ss_enc) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    let ss_dec = decapsulate(1, &dk, &ct).expect("decaps");
    assert_eq!(*ss_enc, *ss_dec);
    let live = *ss_dec;
    assert_ne!(live, [0u8; 32]);

    for secret in [ss_enc, ss_dec] {
        let mut slot = ManuallyDrop::new(secret);
        assert_eq!(read_back(&slot, |s| (&**s).as_ptr()), live, "live before drop");
        // SAFETY: dropped exactly once; storage read back afterwards only.
        unsafe { ManuallyDrop::drop(&mut slot) };
        assert_eq!(
            read_back(&slot, |s| (&**s).as_ptr()),
            [0u8; 32],
            "shared secret storage must be zero after drop"
        );
    }
}

/// Red Witness: the bare `[u8; 32]` the old facade returned is NOT wiped by
/// the same drop sequence, so the zero check above is non-vacuous.
#[test]
fn red_witness_bare_array_survives_drop() {
    let (ek, _dk) = keypair();
    let (_ct, ss) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    let bare: [u8; 32] = *ss;
    assert_ne!(bare, [0u8; 32]);
    let mut slot = ManuallyDrop::new(bare);
    // SAFETY: dropped exactly once; a [u8; 32] has no drop glue.
    unsafe { ManuallyDrop::drop(&mut slot) };
    assert_eq!(
        read_back(&slot, |s| s.as_ptr()),
        bare,
        "RED WITNESS: a bare array keeps the secret; the wipe check can fail"
    );
}

/// Undropped Zeroizing control: two `Zeroizing` secrets built from the same
/// encapsulation; one is dropped, the other is held in a `ManuallyDrop` slot
/// that is never dropped. The same read path must see zeros in the first and
/// the full secret in the second, so a read that always returns zeros (or a
/// drop that wipes shared storage) cannot pass.
#[test]
fn undropped_zeroizing_control_keeps_secret_while_dropped_twin_is_wiped() {
    let (ek, dk) = keypair();
    let (ct, ss_enc) = encapsulate_with_entropy(1, &ek, &[1u8; 32]).expect("encaps");
    let twin = decapsulate(1, &dk, &ct).expect("decaps");
    let live = *ss_enc;
    assert_ne!(live, [0u8; 32]);
    assert_eq!(*twin, live);

    let mut dropped = ManuallyDrop::new(twin);
    let control = ManuallyDrop::new(ss_enc); // never dropped
    // SAFETY: dropped exactly once; storage read back afterwards only.
    unsafe { ManuallyDrop::drop(&mut dropped) };
    assert_eq!(read_back(&dropped, |s| (&**s).as_ptr()), [0u8; 32], "dropped twin must be wiped");
    assert_eq!(
        read_back(&control, |s| (&**s).as_ptr()),
        live,
        "RED WITNESS: undropped Zeroizing control must still hold the secret"
    );
}

// ---- B111: compile-time pin (no text scan, no parser) ---------------------
//
// `Wiped` is test-local, so nothing outside this file can implement it. It is
// implemented ONLY for `Zeroizing<[u8; 32]>`, for `Result<T, E>` with
// `T: Wiped`, and for 2-tuples `(P, S)` with `P: Public`, `S: Wiped`.
// `Public` is implemented ONLY for the exact ciphertext array type. A bare
// `[u8; 32]` anywhere in a return type therefore fails to compile at the
// `assert_wiped` call sites below.

trait Wiped {}
trait Public {}

impl Wiped for Zeroizing<[u8; 32]> {}
impl<T: Wiped, E> Wiped for Result<T, E> {}
impl<P: Public, S: Wiped> Wiped for (P, S) {}
impl Public for [u8; kernel::CT_LEN] {}

fn assert_wiped<R: Wiped>(_: &R) {}

/// Runtime view of the same trait bound (inherent-over-trait method
/// priority): `probe!(T)` is true iff `T: Wiped`. Used only for Red Witnesses
/// that a non-wiped shape is NOT accepted by the pin.
struct Probe<T>(core::marker::PhantomData<T>);
trait NotWiped {
    fn is_wiped(&self) -> bool {
        false
    }
}
impl<T> NotWiped for Probe<T> {}
impl<T: Wiped> Probe<T> {
    fn is_wiped(&self) -> bool {
        true
    }
}
macro_rules! probe {
    ($t:ty) => {
        Probe::<$t>(core::marker::PhantomData).is_wiped()
    };
}

#[test]
fn real_return_values_satisfy_compile_time_wiped_pin() {
    let (ek, dk) = keypair();
    let enc = encapsulate_with_entropy(1, &ek, &[1u8; 32]);
    assert_wiped(&enc);
    let (ct, ss) = enc.expect("encaps");
    let dec = decapsulate(1, &dk, &ct);
    assert_wiped(&dec);
    assert_eq!(*dec.expect("decaps"), *ss, "pinned values must be live and agree");
}

/// Red Witness: the pin is non-vacuous. The pre-B54 shapes (bare secret,
/// bare tuple element, bare Result payload) are NOT `Wiped`, while the real
/// shapes are.
#[test]
fn red_witness_wiped_pin_rejects_bare_shapes() {
    assert!(probe!(Zeroizing<[u8; 32]>), "control: Zeroizing secret must be Wiped");
    assert!(probe!(Result<Zeroizing<[u8; 32]>, ()>), "control: Result of Zeroizing");
    assert!(probe!(Result<([u8; kernel::CT_LEN], Zeroizing<[u8; 32]>), ()>), "control: real encaps shape");
    assert!(!probe!([u8; 32]), "RED WITNESS: bare secret must not be Wiped");
    assert!(!probe!(Result<[u8; 32], ()>), "RED WITNESS: bare Result payload");
    assert!(!probe!(Result<([u8; kernel::CT_LEN], [u8; 32]), ()>), "RED WITNESS: bare tuple element");
    assert!(!probe!(([u8; 32], Zeroizing<[u8; 32]>)), "RED WITNESS: bare secret in public slot");
}

/// Every `pub fn` in `src/kem.rs` must be named here; a new one fails the
/// court until it is pinned (and given an `assert_wiped` call if it returns
/// a secret).
const PINNED_PUB_FNS: [&str; 2] = ["encapsulate_with_entropy", "decapsulate"];

fn pub_fn_names(src: &str) -> Vec<String> {
    let code: String = src
        .lines()
        .filter(|l| !l.trim().starts_with("//"))
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut names = Vec::new();
    let mut pos = 0usize;
    while let Some(after_fn) = find_pub_fn(&code, pos) {
        let name: String = code[after_fn..]
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        names.push(name);
        pos = after_fn;
    }
    names
}

fn enumeration_verdict(src: &str) -> Result<(), String> {
    let found = pub_fn_names(src);
    for n in &found {
        if !PINNED_PUB_FNS.contains(&n.as_str()) {
            return Err(format!("unpinned pub fn in kem.rs: {n}"));
        }
    }
    for p in PINNED_PUB_FNS {
        if !found.iter().any(|n| n == p) {
            return Err(format!("pinned pub fn missing from kem.rs: {p}"));
        }
    }
    Ok(())
}

#[test]
fn pub_fn_enumeration_is_pinned_and_refuses_planted_fn() {
    let src = include_str!("../src/kem.rs");
    assert_eq!(enumeration_verdict(src), Ok(()), "real kem.rs pub fns must all be pinned");

    // Red Witness: a planted extra pub fn (plain and qualified) is refused.
    for planted in [
        "pub fn extra_secret() -> u8 { 0 }",
        "pub const fn extra_const() -> u8 { 0 }",
        "pub unsafe fn extra_unsafe() -> u8 { 0 }",
    ] {
        let extra = format!("{src}\n{planted}\n");
        let err = enumeration_verdict(&extra).expect_err("RED WITNESS: planted pub fn must be refused");
        assert!(err.contains("unpinned pub fn") && err.contains("extra_"), "wrong reason: {err}");
    }
    // Red Witness: a pinned fn that vanished is also refused.
    let renamed = src.replace("pub fn decapsulate", "fn decapsulate");
    assert_ne!(renamed, src);
    let err = enumeration_verdict(&renamed).expect_err("missing pinned fn must be refused");
    assert!(err.contains("missing") && err.contains("decapsulate"), "wrong reason: {err}");
}

/// Static gate: no `pub fn` in the facade returns a bare `[u8; 32]` secret.
/// `Ok(())` iff the source has no bare-secret return.
///
/// Two structural checks, neither a literal-substring match on a signature:
/// 1. the `SharedSecret` alias line itself must be exactly
///    `pub type SharedSecret = Zeroizing<[u8; 32]>;` (whitespace-insensitive);
/// 2. every `pub fn` signature is parsed across lines (text from `pub fn` to
///    the first `{`, whitespace removed) and its return type (after `->`)
///    must not contain a bare `[u8; 32]` / `[u8; kernel::SS_LEN]`; the two
///    secret-returning facade fns must return `SharedSecret`.
/// B109: locate the next `pub` item whose qualifier chain ends in `fn`
/// (`pub fn`, `pub const fn`, `pub unsafe fn`, `pub async fn`,
/// `pub unsafe extern "C" fn`, any whitespace incl. newlines between the
/// tokens). Returns the index just after the `fn` token. `pub(crate)` is out
/// of scope (the `(` fails the whitespace requirement after `pub`).
fn find_pub_fn(code: &str, from: usize) -> Option<usize> {
    let b = code.as_bytes();
    let mut at = from;
    while let Some(p) = code[at..].find("pub") {
        let s = at + p;
        at = s + 3;
        if s > 0 && (b[s - 1].is_ascii_alphanumeric() || b[s - 1] == b'_') {
            continue;
        }
        let mut i = s + 3;
        if i >= b.len() || !b[i].is_ascii_whitespace() {
            continue;
        }
        loop {
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let ws = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            match &code[ws..i] {
                "fn" => return Some(i),
                "const" | "unsafe" | "async" | "safe" => {}
                "extern" => {
                    while i < b.len() && b[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if i < b.len() && b[i] == b'"' {
                        i += 1;
                        while i < b.len() && b[i] != b'"' {
                            i += 1;
                        }
                        i = (i + 1).min(b.len());
                    }
                }
                _ => break,
            }
        }
    }
    None
}

fn bare_return_verdict(src: &str) -> Result<(), String> {
    let code: String = src
        .lines()
        .filter(|l| !l.trim().starts_with("//"))
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");

    let aliases: Vec<String> = code
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("pub type SharedSecret"))
        .map(|l| l.chars().filter(|c| !c.is_whitespace()).collect())
        .collect();
    if aliases.len() != 1 {
        return Err(format!("SharedSecret alias: want exactly one line, found {}", aliases.len()));
    }
    if aliases[0] != "pubtypeSharedSecret=Zeroizing<[u8;32]>;" {
        return Err(format!("SharedSecret alias is not Zeroizing<[u8; 32]>: {}", aliases[0]));
    }

    let mut seen_secret_fns = 0usize;
    let mut pos = 0usize;
    while let Some(after_fn) = find_pub_fn(&code, pos) {
        let tail = &code[after_fn..];
        let Some(end) = tail.find('{') else {
            return Err("pub fn signature without a body brace".into());
        };
        let sig: String = tail[..end].chars().filter(|c| !c.is_whitespace()).collect();
        let name = sig.split('(').next().unwrap_or("").to_string();
        let ret = sig.split_once("->").map_or("", |(_, r)| r);
        if ret.contains("[u8;32]") || ret.contains("[u8;kernel::SS_LEN]") {
            return Err(format!("pub fn {name}: bare [u8; 32] secret in return type: {ret}"));
        }
        if name == "encapsulate_with_entropy" || name == "decapsulate" {
            seen_secret_fns += 1;
            if !ret.contains("SharedSecret") {
                return Err(format!("pub fn {name}: return type does not carry SharedSecret: {ret}"));
            }
        }
        pos = after_fn + end;
    }
    if seen_secret_fns != 2 {
        return Err(format!("expected 2 secret-returning facade fns, parsed {seen_secret_fns}"));
    }
    Ok(())
}

#[test]
fn static_gate_accepts_real_source_and_refuses_planted_fault() {
    let src = include_str!("../src/kem.rs");
    assert_eq!(bare_return_verdict(src), Ok(()), "real kem.rs must pass");

    // Red Witness: plant the pre-B54 signature; the gate must fire.
    let planted = src.replace("Result<SharedSecret, AoqError>", "Result<[u8; 32], AoqError>");
    assert_ne!(planted, src, "plant must change the source");
    let err = bare_return_verdict(&planted).expect_err("RED WITNESS: planted bare return must be refused");
    assert!(err.contains("pub fn decapsulate"), "refused for the wrong reason: {err}");

    let planted_enc = src.replace(
        "[u8; kernel::CT_LEN], SharedSecret)",
        "[u8; kernel::CT_LEN], [u8; 32])",
    );
    assert_ne!(planted_enc, src);
    let err = bare_return_verdict(&planted_enc).expect_err("planted bare tuple element must be refused");
    assert!(err.contains("pub fn encapsulate_with_entropy"), "wrong reason: {err}");

    // Red Witness (multi-line): the bare element split across lines, which no
    // single-line substring match sees.
    let planted_multi = src.replace(
        "Result<([u8; kernel::CT_LEN], SharedSecret), AoqError>",
        "Result<(\n        [u8; kernel::CT_LEN],\n        [u8; 32],\n    ), AoqError>",
    );
    assert_ne!(planted_multi, src);
    let err = bare_return_verdict(&planted_multi).expect_err("multi-line bare return must be refused");
    assert!(err.contains("pub fn encapsulate_with_entropy"), "wrong reason: {err}");

    // Red Witness (alias): every signature still says SharedSecret, so only
    // the alias-line check can refuse this plant.
    let planted_alias = src.replace(
        "pub type SharedSecret = Zeroizing<[u8; 32]>;",
        "pub type SharedSecret = [u8; 32];",
    );
    assert_ne!(planted_alias, src);
    let err = bare_return_verdict(&planted_alias).expect_err("bare alias must be refused");
    assert!(err.contains("SharedSecret alias"), "alias plant refused by another layer: {err}");

    // B109 Red Witnesses (qualifier chains): the bare return is planted in
    // `decapsulate` AND its `pub fn` prefix is rewritten to a qualified form.
    // The old literal `pub fn ` scan never sees the fn (it would fail only with
    // "expected 2 secret-returning facade fns"), so the assertion pins the
    // bare-return reason on the named fn: only the qualifier-aware scan passes.
    let bare_dec = src.replace("Result<SharedSecret, AoqError>", "Result<[u8; 32], AoqError>");
    assert_ne!(bare_dec, src);
    for qual in [
        "pub const fn decapsulate",
        "pub unsafe fn decapsulate",
        "pub async fn decapsulate",
        "pub const unsafe fn decapsulate",
        "pub unsafe extern \"C\" fn decapsulate",
        "pub\n    const\n    fn decapsulate",
    ] {
        let planted_q = bare_dec.replace("pub fn decapsulate", qual);
        assert_ne!(planted_q, bare_dec, "plant must change the source: {qual}");
        let err = bare_return_verdict(&planted_q)
            .expect_err("qualified bare return must be refused");
        assert!(
            err.contains("bare [u8; 32] secret in return type") && err.contains("decapsulate"),
            "{qual:?}: refused for the wrong reason: {err}"
        );
    }
    // Red Witness (extra fn): an appended qualified fn with a bare return is
    // refused by name; the real source plus a clean qualified fn stays Ok.
    let extra = format!("{src}\npub async fn leak_secret() -> [u8; 32] {{ [0u8; 32] }}\n");
    let err = bare_return_verdict(&extra).expect_err("appended pub async bare return must be refused");
    assert!(err.contains("leak_secret"), "wrong reason: {err}");
    let clean_extra = format!("{src}\npub const fn harmless() -> u8 {{ 0 }}\n");
    assert_eq!(bare_return_verdict(&clean_extra), Ok(()), "qualified clean fn must pass");
}
