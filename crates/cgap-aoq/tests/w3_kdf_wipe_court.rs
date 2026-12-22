//! W3-02 / B55 court: aoq4_kdf wipes its secret-bearing intermediates.
//!
//! 1. Known-answer regression (RFC 4231 HMAC-SHA-512 cases 1, 2, 6; HKDF block
//!    structure) proves the zeroizing refactor kept outputs byte-identical.
//! 2. Observed wipe: a `Sha512` that absorbed key material is dropped in place
//!    (`ManuallyDrop` + `drop_in_place`) and its bytes are re-read with
//!    `read_volatile`; only struct padding may remain nonzero.
//! 3. Source gate: each intermediate that cannot be observed from outside
//!    (key block, ipad, opad, inner digest, T block, schedule, compress copy)
//!    must be declared `Zeroizing`; the scanner is proven non-vacuous by
//!    running it on a planted-fault copy of the source.
//!
//! UNOBSERVABLE honestly: the HMAC/HKDF stack locals (`k`, `ipad`, `opad`,
//! `inner_d`, `t`, `w`) die with their frames; reading a dead frame is
//! undefined, so for those the source gate is the only witness. The array
//! returned by `hmac_sha512` / `hkdf_extract_sha512` is a plain copy owned by
//! the caller; `hkdf_extract_sha512_z` returns the wiped-on-drop form.

use cgap_aoq::aoq4_kdf::*;
use std::mem::{size_of, ManuallyDrop};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

const SRC: &str = include_str!("../../cgap-sha512/src/lib.rs");

#[test]
fn rfc4231_hmac_sha512_known_answers() {
    assert_eq!(
        hex(&hmac_sha512(&[0x0b; 20], b"Hi There")),
        "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cde\
         daa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854"
    );
    assert_eq!(
        hex(&hmac_sha512(b"Jefe", b"what do ya want for nothing?")),
        "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea250554\
         9758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"
    );
    // Case 6: key longer than the block (hash-the-key path).
    assert_eq!(
        hex(&hmac_sha512(
            &[0xaa; 131],
            b"Test Using Larger Than Block-Size Key - Hash Key First"
        )),
        "80b24263c7c1a3ebb71493c1dd7be8b49b46d1f41b4aeec1121b013783f8f352\
         6b56d037e05f2598bd0fd2215d6a1e5295e64f73f63f0aec8b915a985d786598"
    );
}

#[test]
fn hkdf_blocks_follow_rfc5869_structure() {
    let ikm = [0x0bu8; 22];
    let salt: Vec<u8> = (0u8..13).collect();
    let info = b"w3-02 info";
    let prk = hkdf_extract_sha512(&salt, &ikm);
    assert_eq!(prk, hmac_sha512(&salt, &ikm), "extract is HMAC(salt, ikm)");
    assert_eq!(prk, *hkdf_extract_sha512_z(&salt, &ikm), "wrapped PRK is byte-identical");
    // empty salt == HashLen zero bytes
    assert_eq!(hkdf_extract_sha512(b"", &ikm), hmac_sha512(&[0u8; 64], &ikm));

    let mut okm = vec![0u8; 150];
    hkdf_expand_sha512(&prk, info, &mut okm).unwrap();
    let mut m1 = info.to_vec();
    m1.push(1);
    let t1 = hmac_sha512(&prk, &m1);
    assert_eq!(&okm[..64], &t1[..]);
    let mut m2 = t1.to_vec();
    m2.extend_from_slice(info);
    m2.push(2);
    let t2 = hmac_sha512(&prk, &m2);
    assert_eq!(&okm[64..128], &t2[..]);
    let mut m3 = t2.to_vec();
    m3.extend_from_slice(info);
    m3.push(3);
    let t3 = hmac_sha512(&prk, &m3);
    assert_eq!(&okm[128..], &t3[..22]);
}

/// Volatile byte snapshot of the whole struct (live storage under ManuallyDrop).
fn snap(p: &ManuallyDrop<Sha512>) -> Vec<u8> {
    let base = &**p as *const Sha512 as *const u8;
    (0..size_of::<Sha512>())
        // SAFETY: the value is still live storage (ManuallyDrop); u8 reads.
        .map(|i| unsafe { core::ptr::read_volatile(base.add(i)) })
        .collect()
}

/// Byte ranges of each secret-bearing field, located empirically (the fields
/// are private and repr(Rust), so `offset_of!` is unreachable from here).
struct Layout {
    h: core::ops::Range<usize>,
    buf: core::ops::Range<usize>,
    fill: core::ops::Range<usize>,
    total: core::ops::Range<usize>,
}

/// Loaded state: buf[..77] = 77 x 0xC3, buf[77..] = 51 x 0x00, fill = 77, total = 205, h = mixed chaining.
fn loaded() -> ManuallyDrop<Sha512> {
    let mut s = ManuallyDrop::new(Sha512::new());
    s.update(&[0xC3u8; 77]);
    s.update(&[0xC3u8; 51]); // fill hits BLOCK: compress, self.buf.zeroize(), fill = 0
    s.update(&[0xC3u8; 77]); // fill = 77
    s
}

fn locate() -> Layout {
    // Fresh state: only `h` (H0 words) is nonzero, so its span is exactly 64 bytes.
    let fresh = ManuallyDrop::new(Sha512::new());
    let f = snap(&fresh);
    let nz: Vec<usize> = (0..f.len()).filter(|&i| f[i] != 0).collect();
    let h = nz[0]..nz[nz.len() - 1] + 1;
    assert_eq!(h.len(), 64, "fresh nonzero span is not the 64-byte chaining state");
    assert_eq!(h.start % core::mem::align_of::<u64>(), 0);

    let s = snap(&loaded());
    let run = (0..=s.len() - 128)
        .filter(|&o| {
            s[o..o + 77].iter().all(|&b| b == 0xC3) && s[o + 77..o + 128].iter().all(|&b| b == 0)
        })
        .collect::<Vec<_>>();
    assert_eq!(run.len(), 1, "buf run of 77 x 0xC3 + 51 x 0x00 not unique: {run:?}");
    let buf = run[0]..run[0] + 128;
    let word = |o: usize| usize::from_le_bytes(s[o..o + 8].try_into().unwrap());
    let fills: Vec<usize> = (0..=s.len() - 8).step_by(8).filter(|&o| word(o) == 77).collect();
    assert_eq!(fills.len(), 1, "fill slot not unique: {fills:?}");
    let fill = fills[0]..fills[0] + core::mem::size_of::<usize>();
    let wide = |o: usize| u128::from_le_bytes(s[o..o + 16].try_into().unwrap());
    let totals: Vec<usize> = (0..=s.len() - 16).step_by(8).filter(|&o| wide(o) == 205).collect();
    assert_eq!(totals.len(), 1, "total slot not unique: {totals:?}");
    let total = totals[0]..totals[0] + 16;
    let rs = [&h, &buf, &fill, &total];
    for (i, a) in rs.iter().enumerate() {
        for b in rs.iter().skip(i + 1) {
            assert!(a.end <= b.start || b.end <= a.start, "field ranges overlap: {a:?} {b:?}");
        }
    }
    Layout { h, buf, fill, total }
}

fn zero_in(s: &[u8], r: &core::ops::Range<usize>) -> bool {
    s[r.clone()].iter().all(|&b| b == 0)
}

#[test]
fn sha512_every_secret_field_is_wiped_on_drop_with_undropped_control() {
    let l = locate();
    let mut dropped = loaded();
    let control = loaded(); // same state, never dropped
    let ctl_before = snap(&control);
    let pre = snap(&dropped);
    for (name, r) in [("h", &l.h), ("buf", &l.buf), ("fill", &l.fill), ("total", &l.total)] {
        assert!(!zero_in(&pre, r), "non-vacuity: field {name} holds secret bytes before drop");
    }
    assert!(pre[l.buf.start..l.buf.start + 77].iter().all(|&b| b == 0xC3));
    assert!(pre[l.buf.start + 77..l.buf.end].iter().all(|&b| b == 0));
    // SAFETY: dropped exactly once; storage stays valid under ManuallyDrop.
    unsafe { ManuallyDrop::drop(&mut dropped) };
    let post = snap(&dropped);
    for (name, r) in [("h", &l.h), ("buf", &l.buf), ("fill", &l.fill), ("total", &l.total)] {
        assert!(zero_in(&post, r), "Sha512.{name} not wiped on drop: {:?}", &post[r.clone()]);
    }
    // Undropped control: identical state, same read path, still holds the secret.
    let ctl_after = snap(&control);
    assert_eq!(ctl_before, ctl_after, "control storage changed without a drop");
    for (name, r) in [("h", &l.h), ("buf", &l.buf), ("fill", &l.fill), ("total", &l.total)] {
        assert!(!zero_in(&ctl_after, r), "RED WITNESS: undropped {name} must stay nonzero");
    }
}

/// Strip `//` and `/* */` comments, leaving string literals intact.
fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'"' {
            out.push(b[i]);
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' && i + 1 < b.len() {
                    out.push(b[i]);
                    i += 1;
                }
                out.push(b[i]);
                i += 1;
            }
            if i < b.len() {
                out.push(b[i]);
                i += 1;
            }
        } else if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).expect("utf8")
}

/// Span of `fn <sig>` through its matching closing brace (signature included).
fn fn_span(src: &str, sig: &str) -> Option<(usize, usize)> {
    let start = src.find(sig)?;
    let open = start + src[start..].find('{')?;
    let mut depth = 0usize;
    for (i, c) in src[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((start, open + i + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// (function signature prefix, needle, exact occurrence count inside that function).
const ENTRIES: [(&str, &str, usize); 15] = [
    ("fn compress(", "let mut w = Zeroizing::new(", 1),
    ("fn update(", "let b = Zeroizing::new(self.buf)", 1),
    ("fn update(", "self.buf.zeroize();", 1),
    ("fn hmac_parts(", "let mut k = Zeroizing::new(", 1),
    ("fn hmac_parts(", "let kd = Zeroizing::new(sha512(key))", 1),
    ("fn hmac_parts(", "let mut ipad = Zeroizing::new(", 1),
    ("fn hmac_parts(", "let mut opad = Zeroizing::new(", 1),
    ("fn hmac_parts(", "let inner_d = Zeroizing::new(", 1),
    ("fn hmac_parts(", "-> Zeroizing<[u8; HASH_LEN]>", 1),
    ("fn hkdf_extract_sha512_z(", "-> Zeroizing<[u8; HASH_LEN]>", 1),
    ("fn hkdf_expand_sha512(", "let mut t = Zeroizing::new(", 1),
    ("fn drop(", "self.h.zeroize();", 1),
    ("fn drop(", "self.buf.zeroize();", 1),
    ("fn drop(", "self.fill.zeroize();", 1),
    ("fn drop(", "self.total.zeroize();", 1),
];

fn verdict(src: &str) -> Result<(), String> {
    let s = strip_comments(src);
    if s.matches("impl Drop for Sha512").count() != 1 {
        return Err("impl Drop for Sha512 count != 1".into());
    }
    for (sig, needle, want) in ENTRIES {
        let (a, b) = fn_span(&s, sig).ok_or_else(|| format!("{sig} not found"))?;
        let got = s[a..b].matches(needle).count();
        if got != want {
            return Err(format!("{sig} `{needle}`: {got} occurrences, want {want}"));
        }
    }
    Ok(())
}

/// Plant a fault inside one function only: `f(needle)` replaces its first occurrence.
fn plant(src: &str, sig: &str, needle: &str, with: &str) -> String {
    let s = strip_comments(src);
    let (a, b) = fn_span(&s, sig).expect("fn present");
    let body = s[a..b].replacen(needle, with, 1);
    format!("{}{}{}", &s[..a], body, &s[b..])
}

#[test]
fn intermediates_are_declared_zeroizing_per_function_and_every_entry_flips() {
    assert_eq!(verdict(SRC), Ok(()), "real cgap-sha512/src/lib.rs must pass the per-function gate");
    for (sig, needle, _) in ENTRIES {
        // Fault 1: wrapper / wipe call removed.
        let removed = plant(SRC, sig, needle, "/*removed*/");
        assert!(verdict(&removed).is_err(), "RED WITNESS: removing `{needle}` in {sig} not refused");
        // Fault 2: needle survives only inside a comment (whole-file substring would pass).
        let commented = plant(SRC, sig, needle, &format!("/* {needle} */"));
        let hidden = verdict(&commented);
        assert!(hidden.is_err(), "RED WITNESS: comment-only `{needle}` in {sig} accepted");
        // Fault 3: duplicated elsewhere does not mask a removal (count is per function).
        let moved = format!("{}\nfn decoy() {{ {needle} }}\n", plant(SRC, sig, needle, "/*removed*/"));
        assert!(verdict(&moved).is_err(), "RED WITNESS: decoy fn masked `{needle}` in {sig}");
    }
    // Specific shim: Drop without fill.zeroize() must be named.
    let no_fill = plant(SRC, "fn drop(", "self.fill.zeroize();", "");
    let e = verdict(&no_fill).unwrap_err();
    assert!(e.contains("self.fill.zeroize();"), "wrong refusal: {e}");
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    assert!(s.len() % 2 == 0, "odd hex");
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// Independent oracle: rows of the fmam python-hmac/hashlib HKDF cross file
/// (read from disk, fail-closed; never retyped here).
#[test]
fn hkdf_sha512_matches_fmam_oracle_rows_and_negative_control_fires() {
    let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fmam/crates/fmam-aoq4/tests/vectors/hkdf_sha512_cross.txt");
    let txt = std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("FAIL-CLOSED: {}: {e}", p.display()));
    let mut rows = 0;
    for l in txt.lines().filter(|l| l.starts_with("HKDF ")) {
        let f: Vec<&str> = l.split_whitespace().collect();
        assert_eq!(f.len(), 7, "{l}");
        let (ikm, salt, info) = (unhex(f[1]), unhex(f[2]), unhex(f[3]));
        let len: usize = f[4].parse().unwrap();
        let (want_prk, want_okm) = (unhex(f[5]), unhex(f[6]));
        let prk = hkdf_extract_sha512_z(&salt, &ikm);
        assert_eq!(prk.to_vec(), want_prk, "PRK row {rows}");
        let mut okm = vec![0u8; len];
        hkdf_expand_sha512(&prk, &info, &mut okm).unwrap();
        assert_eq!(okm, want_okm, "OKM row {rows}");
        // Negative control: one flipped expected bit must be detected.
        let mut bad = want_okm.clone();
        bad[0] ^= 1;
        assert_ne!(okm, bad, "RED WITNESS: flipped oracle byte went unnoticed");
        rows += 1;
    }
    assert!(rows >= 10, "vacuous: only {rows} HKDF rows");
}
