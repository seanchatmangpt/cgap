//! Purity gate for `cgap-aoq` (cgap-core `source_scan_gate.rs` model):
//! zero-allocation / no_std / no-sleep source scan over the lib target's
//! registered sources, with poison positive controls — a gate that cannot
//! fail is a VACUOUS GATE and must exit non-zero.
//!
//! Banned classes (E=0 externals + E=0 allocation; no-sleep doctrine):
//! heap allocation paths, std paths, timing assumptions, loud-unimplemented
//! holes, interior mutability without a court.

const BANNED: [(&str, &str); 9] = [
    ("alloc::", "heap allocation path"),
    ("vec!", "heap vector macro"),
    ("Box", "heap pointer type"),
    ("std::", "std path (kernel is core-only)"),
    ("sleep", "no-sleep doctrine: time is not a proxy for state"),
    ("todo!()", "unimplemented hole: use a typed refusal"),
    (
        "unimplemented!()",
        "unimplemented hole: use a typed refusal",
    ),
    ("static mut", "unsynchronized interior mutability"),
    ("UnsafeCell", "interior mutability requires a named court"),
];

/// One registered source. `exempt` lists gate-side, court-reviewed token
/// exemptions scoped to THAT file only (same law as the in-file
/// `SOURCE-SCAN-EXEMPT` markers, held in the gate's own data table so the
/// scanned source stays untouched by the gate lane).
struct Registered {
    name: &'static str,
    /// (banned token, justification >= 20 chars) pairs; an empty slice is
    /// the strict default — no exemptions.
    exempt: &'static [(&'static str, &'static str)],
}

/// Registered modules of the lib target (must match src/lib.rs `pub mod`,
/// cfg'd or not — the file-walk counts on-disk sources regardless of cfg).
const REGISTERED: [Registered; 23] = [
    Registered {
        name: "aead.rs",
        exempt: &[],
    },
    Registered {
        name: "chain.rs",
        exempt: &[],
    },
    Registered {
        name: "codec.rs",
        exempt: &[],
    },
    Registered {
        name: "error.rs",
        exempt: &[],
    },
    Registered {
        name: "generated_aoq_header_layout.rs",
        exempt: &[],
    },
    Registered {
        name: "header.rs",
        exempt: &[],
    },
    Registered {
        name: "kem.rs",
        exempt: &[],
    },
    Registered {
        name: "lib.rs",
        exempt: &[],
    },
    Registered {
        name: "session.rs",
        exempt: &[],
    },
    // [AF-43 SLA sync 2026-11-04] profile_guard.rs landed in src/ (registered
    // in lib.rs by its lane); adding it to the scanned set.
    Registered {
        name: "profile_guard.rs",
        exempt: &[],
    },
    // [AB-7 SLA sync 2026-11-03] AB-8 landed verify.rs/writer.rs mid-pass.
    Registered {
        name: "verify.rs",
        exempt: &[],
    },
    Registered {
        name: "writer.rs",
        exempt: &[],
    },
    // [D1 SLA sync 2026-11-04] rfc0089_certificate.rs landed in src/,
    // registered in lib.rs behind #[cfg(feature = "cert")]. The cert feature
    // is alloc-using by design (extern crate alloc; String/Vec certificate
    // types); the DEFAULT build stays core-only and zero-alloc because the
    // whole module is cfg'd out without `cert` (witness: cert = [] no default
    // deps in Cargo.toml). Its std::/vec! hits are #[cfg(test)] host-side
    // scaffolding (receipt parsing, scorecard table), never in the shipped
    // no_std surface.
    Registered {
        name: "rfc0089_certificate.rs",
        exempt: &[
            (
                "alloc::",
                "cert feature is alloc-using by design; default build remains zero-alloc",
            ),
            (
                "vec!",
                "cert feature is alloc-using by design; default build remains zero-alloc",
            ),
            (
                "std::",
                "cert feature is alloc-using by design; default build remains zero-alloc",
            ),
        ],
    },
    // [Q6 M2b SLA sync 2026-11-04] pin_table.rs landed in src/ (registered
    // in lib.rs by its lane); adding it to the scanned set (index 13; the
    // flips-both-ways court pins cert at REGISTERED[12]).
    Registered {
        name: "pin_table.rs",
        exempt: &[],
    },
    // [L56 SLA sync 2026-11-04] pqc_seal.rs landed in src/ (registered in
    // lib.rs behind #[cfg(feature = "pqc")]). Same alloc precedent as the
    // cert module: the `pqc` feature is alloc-using by design (`pqc_seal`
    // returns an owned buffer); the DEFAULT build stays core-only and
    // zero-alloc because the whole module is cfg'd out without `pqc`.
    Registered {
        name: "pqc_seal.rs",
        exempt: &[(
            "alloc::",
            "pqc feature is alloc-using by design; default build remains zero-alloc",
        )],
    },
    // [AOQ4 v26.12.8 wave-3 integrate] aoq4_header.rs / aoq4_kdf.rs are core-only: strict default.
    Registered {
        name: "aoq4_header.rs",
        exempt: &[],
    },
    Registered {
        name: "aoq4_kdf.rs",
        exempt: &[],
    },
    Registered {
        name: "aoq4_frame.rs",
        exempt: &[(
            "alloc::",
            "aoq4-frame feature is alloc-using by design (Vec frame buffers); default build stays zero-alloc",
        )],
    },
    Registered {
        name: "aoq4_gmac.rs",
        exempt: &[],
    },
    Registered {
        name: "aoq4_keyschedule.rs",
        exempt: &[(
            "alloc::",
            "aoq4-frame feature is alloc-using by design (Vec frame buffers); default build stays zero-alloc",
        )],
    },
    Registered {
        name: "aoq4_refusal.rs",
        exempt: &[],
    },
    Registered {
        name: "aoq4_session.rs",
        exempt: &[],
    },
    // nullifier_dir_store.rs is cfg'd behind `nullifier-fs` (std fs + fsync by design, same
    // gating precedent as cert/pqc); the DEFAULT build excludes it and stays core-only.
    Registered {
        name: "nullifier_dir_store.rs",
        exempt: &[(
            "std::",
            "nullifier-fs feature uses std fs + fsync by design; default build stays core-only",
        )],
    },
];

/// [FLIPPED 2026-11-03 by AB-7, disclosed in ab-7-chain-session.md] The
/// chain.rs collision ledger entry is closed: the header-agnostic rewrite
/// landed and is registered in lib.rs. No known-unregistered sources.
const KNOWN_UNREGISTERED: [&str; 0] = [];

/// A registration entry is lawful only if every exempt token is a known
/// banned token and every justification is at least 20 chars — the same
/// validity law as the in-file SOURCE-SCAN-EXEMPT markers (fail-loud on
/// an invalid registration, never a silent blanket pass).
fn validate_registration(entries: &[Registered]) -> Vec<String> {
    let mut bad = Vec::new();
    for entry in entries {
        if entry.exempt.is_empty() {
            continue;
        }
        for (token, just) in entry.exempt {
            if !BANNED.iter().any(|(t, _)| t == token) {
                bad.push(format!(
                    "{}: INVALID-REGISTRATION: exempt token {token:?} is not a banned token",
                    entry.name
                ));
            }
            if just.len() < 20 {
                bad.push(format!(
                    "{}: INVALID-REGISTRATION: justification under 20 chars: {just:?}",
                    entry.name
                ));
            }
        }
    }
    bad
}

/// Remove line/block comments keeping string/char literals intact (the
/// cgap-core scanner's proven algorithm, verbatim in structure).
fn strip_comments(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    let mut block_depth = 0usize;
    while i < b.len() {
        if block_depth > 0 {
            if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
                block_depth += 1;
                i += 2;
            } else if b[i] == b'*' && i + 1 < b.len() && b[i + 1] == b'/' {
                block_depth -= 1;
                i += 2;
            } else {
                if b[i] == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            continue;
        }
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            block_depth = 1;
            i += 2;
            continue;
        }
        if b[i] == b'"' {
            out.push(b'"');
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' && i + 1 < b.len() {
                    out.push(b[i]);
                    out.push(b[i + 1]);
                    i += 2;
                    continue;
                }
                out.push(b[i]);
                let close = b[i] == b'"';
                i += 1;
                if close {
                    break;
                }
            }
            continue;
        }
        if b[i] == b'\'' && i + 1 < b.len() {
            if b[i + 1] == b'\\' {
                out.push(b'\'');
                i += 1;
                while i < b.len() {
                    out.push(b[i]);
                    let c = b[i];
                    i += 1;
                    if c == b'\'' {
                        break;
                    }
                }
                continue;
            }
            if i + 2 < b.len() && b[i + 2] == b'\'' {
                out.push(b[i]);
                out.push(b[i + 1]);
                out.push(b[i + 2]);
                i += 3;
                continue;
            }
            out.push(b'\'');
            i += 1;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Boundary-aware token search: word-shaped tokens must not be glued into
/// longer identifiers (`Boxed`, `asleep`); punctuation-shaped tokens match
/// wherever they occur.
fn contains_token(haystack: &str, token: &str) -> bool {
    let bytes = haystack.as_bytes();
    let t = token.as_bytes();
    let word_start = t
        .first()
        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let word_end = t
        .last()
        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(token) {
        let at = from + pos;
        let before_ok = !word_start
            || at == 0
            || (!bytes[at - 1].is_ascii_alphanumeric() && bytes[at - 1] != b'_');
        let end = at + t.len();
        let after_ok = !word_end
            || end >= bytes.len()
            || (!bytes[end].is_ascii_alphanumeric() && bytes[end] != b'_');
        if before_ok && after_ok {
            return true;
        }
        from = at + 1;
    }
    false
}

/// Scan comment-stripped text; returns violating tokens.
fn scan_text(text: &str) -> Vec<&'static str> {
    let stripped = strip_comments(text);
    BANNED
        .iter()
        .filter(|(token, _)| contains_token(&stripped, token))
        .map(|(token, _)| *token)
        .collect()
}

/// Scan one registered file; violation lines name the file (fail-loud).
fn scan_file(path: &std::path::Path, text: &str) -> Vec<String> {
    scan_text(text)
        .into_iter()
        .map(|token| format!("{}: banned token {token:?}", path.display()))
        .collect()
}

/// Loud accounting over a directory: every .rs file must be either
/// registered or on the known-unregistered ledger — anything else is
/// named as UNREGISTERED (fail-closed). Extracted so the D1 court can
/// run the same law against a /tmp fixture without touching src/.
fn unregistered_sources(dir: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read scanned dir") {
        let path = entry.expect("dirent").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("utf8 name");
        if !REGISTERED.iter().any(|r| r.name == name) && !KNOWN_UNREGISTERED.contains(&name) {
            found.push(name.to_string());
        }
    }
    found.sort();
    found
}

#[test]
fn gate_exits_clean_on_registered_sources() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let src = std::path::Path::new(manifest).join("src");
    // The registration table itself is a court surface: an invalid
    // exemption (unknown token / sub-20-char reason) REFUSES the gate.
    let reg_bad = validate_registration(&REGISTERED);
    assert!(
        reg_bad.is_empty(),
        "INVALID REGISTRATION TABLE:\n{}",
        reg_bad.join("\n")
    );
    let mut violations = Vec::new();
    let mut scanned = 0usize;
    for entry in &REGISTERED {
        let path = src.join(entry.name);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("registered source under {} missing: ({e})", entry.name));
        violations.extend(gate_side_scan(&text, entry.name, entry.exempt));
        scanned += 1;
    }
    // Loud accounting: every .rs file under src/ must be either registered
    // or on the known unregistered ledger — anything else REFUSES.
    let strays = unregistered_sources(&src);
    assert!(
        strays.is_empty(),
        "UNREGISTERED SOURCE (fail-closed): {strays:?} is/are under src/ but \
         neither registered modules nor on the collision ledger"
    );
    assert_eq!(scanned, REGISTERED.len());
    assert!(
        violations.is_empty(),
        "SOURCE_SCAN_GATE_FAIL:\n{}",
        violations.join("\n")
    );
}

/// Scan one file honoring GATE-SIDE exemptions (the registration table's
/// form) UNIONED with the in-file SOURCE-SCAN-EXEMPT marker form — both
/// exemption channels are lawful; invalid in-file markers are reported,
/// never silently accepted. Invalid table rows are rejected upstream by
/// `validate_registration`.
fn gate_side_scan(text: &str, name: &str, exempt: &[(&'static str, &'static str)]) -> Vec<String> {
    let mut violations = Vec::new();
    let mut allowed: Vec<&'static str> = exempt.iter().map(|(t, _)| *t).collect();
    for (tok, just, valid) in parse_exemptions(text) {
        if valid {
            allowed.push(tok);
        } else {
            violations.push(format!(
                "{name}: INVALID-EXEMPTION: SOURCE-SCAN-EXEMPT: {tok} : {just}"
            ));
        }
    }
    for token in scan_text(text) {
        if !allowed.contains(&token) {
            violations.push(format!("{name}: banned token {token:?}"));
        }
    }
    violations
}

#[test]
fn gate_fails_on_injected_poison_file() {
    // Anti-vacuity, file level: a poisoned .rs dropped into the scanned
    // set must be found AND named by path.
    let dir = std::env::temp_dir().join(format!("cgap-aoq-gate-inject-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let clean = dir.join("clean.rs");
    std::fs::write(&clean, "pub fn f() -> u8 { 5 }\n").expect("write clean");
    let injected = dir.join("injected_vec.rs");
    std::fs::write(
        &injected,
        "pub fn g() -> Vec<u8> {\n    let v = vec![0u8; 8];\n    v\n}\n",
    )
    .expect("write poison");
    let mut violations = Vec::new();
    for name in ["clean.rs", "injected_vec.rs"] {
        let p = dir.join(name);
        let t = std::fs::read_to_string(&p).expect("read");
        violations.extend(scan_file(&p, &t));
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(violations.len(), 1, "exactly the poison file must trip");
    assert!(
        violations[0].contains("injected_vec.rs") && violations[0].contains("vec!"),
        "VACUOUS GATE: poison not named by path: {violations:?}"
    );
}

#[test]
fn gate_positive_control_poison_must_flip() {
    // Anti-vacuity: the scanner must flag EVERY banned class on poisoned
    // text; a gate that accepts the poison is vacuous.
    let poison = concat!(
        "use std::vec; ",
        "let v = vec![0u8; 4]; ",
        "let b = Box::new(0u8); ",
        "extern crate alloc; ",
        "let p = std::alloc::alloc(layout); ",
        "core::ptr::NonNull::new_unchecked(1usize as *mut u8); ",
        "thread::sleep(dur); ",
        "todo!(); ",
        "unimplemented!(); ",
        "static mut S: u8 = 0; ",
        "struct Q(core::cell::UnsafeCell<u8>); "
    );
    let hits = scan_text(poison);
    let missing: Vec<&str> = BANNED
        .iter()
        .filter(|(token, _)| !hits.contains(token))
        .map(|(token, _)| *token)
        .collect();
    assert_eq!(missing, Vec::<&str>::new(), "missed {missing:?}");
    assert_eq!(hits.len(), BANNED.len(), "partial flip: {hits:?}");
}

#[test]
fn gate_comment_stripping_is_not_a_hole() {
    // Tokens inside comments must not trip; the SAME tokens in code must.
    let commented =
        "// vec![0u8]; Box::new(1); std::mem; sleep(1); todo!(); static mut\nlet x = 5;";
    assert!(
        scan_text(commented).is_empty(),
        "comment tokens must not trip"
    );
    let in_code = "let y = 5; Box::new(1);";
    assert_eq!(scan_text(in_code), vec!["Box"]);
}

#[test]
fn word_boundary_glue_does_not_mask_or_launder() {
    // `Boxed`/`asleep` are NOT `Box`/`sleep` (no false positive); a real
    // `Box` glued into a longer name still cannot hide a bare one.
    assert!(scan_text("let boxed_val = Boxed::new();").is_empty());
    assert!(scan_text("fn asleep() {}").is_empty());
    assert_eq!(scan_text("let p = Box::leak();"), vec!["Box"]);
}

#[test]
fn chain_rs_collision_ledger_is_closed_and_registered() {
    // [FLIPPED 2026-11-03 by AB-7] Original court asserted chain.rs was
    // unregistered pending the coordinator rewrite; the header-agnostic
    // rewrite (R-H1) landed and is registered — the ledger closes. The
    // flip itself is the named transition this court existed to gate.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let chain = src.join("chain.rs");
    assert!(
        chain.exists(),
        "AB-7 chain.rs expected on disk (collision ledger closed)"
    );
    let lib = std::fs::read_to_string(src.join("lib.rs")).expect("read lib.rs");
    let registered_chain = lib.lines().any(|l| l.trim() == "pub mod chain;");
    assert!(
        registered_chain,
        "LEDGER NOT CLOSED: chain.rs exists but is not registered in lib.rs"
    );
}

/// Parse `SOURCE-SCAN-EXEMPT: <token> : <justification >= 20 chars>` from
/// RAW text (cgap-core model): a valid marker exempts ONE token in ONE
/// file; an invalid marker is itself a violation (INVALID-EXEMPTION).
fn parse_exemptions(text: &str) -> Vec<(&'static str, String, bool)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('/').trim();
        let Some(rest) = line.strip_prefix("SOURCE-SCAN-EXEMPT:") else {
            continue;
        };
        let rest = rest.trim();
        let Some((tok, just)) = rest.split_once(" : ") else {
            out.push(("", String::new(), false));
            continue;
        };
        let tok = tok.trim();
        let just = just.trim().to_string();
        let known = BANNED.iter().find(|(t, _)| *t == tok).map(|(t, _)| *t);
        let valid = known.is_some() && just.len() >= 20;
        out.push((known.unwrap_or(""), just, valid));
    }
    out
}

/// Scan one registered file honoring valid exemption markers; invalid
/// markers are reported, never silently accepted.
fn scan_file_exempt(text: &str, name: &str) -> Vec<String> {
    let mut violations = Vec::new();
    let mut exempt: Vec<&'static str> = Vec::new();
    for (tok, just, valid) in parse_exemptions(text) {
        if valid {
            exempt.push(tok);
        } else {
            violations.push(format!(
                "{name}: INVALID-EXEMPTION: SOURCE-SCAN-EXEMPT: {tok} : {just}"
            ));
        }
    }
    for token in scan_text(text) {
        if !exempt.contains(&token) {
            violations.push(format!("{name}: banned token {token:?}"));
        }
    }
    violations
}

#[test]
fn exemption_requires_justification_and_known_token() {
    let marker_bad = "// SOURCE-SCAN-EXEMPT: alloc:: : fixme\nlet x = 1;";
    let v = scan_file_exempt(marker_bad, "t.rs");
    assert!(
        v.iter().any(|s| s.contains("INVALID-EXEMPTION")),
        "sub-20-char justification must be flagged: {v:?}"
    );
    let marker_unknown = "// SOURCE-SCAN-EXEMPT: frobnicate : fully justified long enough text\n";
    let v = scan_file_exempt(marker_unknown, "t.rs");
    assert!(
        v.iter().any(|s| s.contains("INVALID-EXEMPTION"),),
        "unknown-token marker must be flagged: {v:?}"
    );
    let marker_good =
        "// SOURCE-SCAN-EXEMPT: alloc:: : path-included test-harness allocator, tests-only collaborator\n";
    let v = scan_file_exempt(marker_good, "t.rs");
    assert!(
        v.is_empty(),
        "valid marker on clean source must stay clean: {v:?}"
    );
}

#[test]
fn exemption_is_scoped_not_a_blanket_pass() {
    let src = concat!(
        "// SOURCE-SCAN-EXEMPT: alloc:: : path-included test-harness allocator, tests-only collaborator\n",
        "let v = vec![0u8; 1];\n",
    );
    let hits = scan_file_exempt(src, "t.rs");
    assert!(
        hits.iter().any(|s| s.contains("vec!")),
        "unmarked tokens must still trip alongside a valid exemption: {hits:?}"
    );
    assert!(
        !hits.iter().any(|s| s.contains("alloc::")),
        "marked token must be exempted: {hits:?}"
    );
}

/// D1 non-vacuity (the exact red that opened this lane): a source using
/// alloc that lands under src/ WITHOUT registration must be NAMED by the
/// file-walk — the gate that stayed green while rfc0089_certificate.rs
/// was unregistered must not exist again. Run against a /tmp fixture so
/// the shared tree is untouched.
#[test]
fn d1_unregistered_alloc_source_is_named_fail_closed() {
    let dir = std::env::temp_dir().join(format!("cgap-aoq-gate-d1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    // A registered file, present in the fixture (walk must ignore it)…
    std::fs::write(dir.join("lib.rs"), "pub mod inner;\n").expect("write registered");
    // …and the D1 poison: an alloc-using source registered NOWHERE.
    std::fs::write(
        dir.join("stray_cert.rs"),
        "extern crate alloc;\nuse alloc::vec::Vec;\npub fn g() -> Vec<u8> { vec![0u8; 1] }\n",
    )
    .expect("write stray");
    let strays = unregistered_sources(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(strays, vec!["stray_cert.rs".to_string()], "D1 flip");
}

/// Mutation court for the registration-table exemption attribute: an
/// alloc-using source registered with an EMPTY exempt list must FAIL the
/// scan (poison); the same token set under rfc0089_certificate.rs's
/// reviewed exemptions must pass (clean). A gate that accepts the former
/// is vacuous; a table that fails the latter is not a registration.
#[test]
fn registration_exemption_attribute_flips_both_ways() {
    let cert_like = concat!(
        "extern crate alloc;\n",
        "use alloc::{string::String, vec::Vec};\n",
        "fn t() { let v = vec![0u8; 1]; let s = String::new(); std::fs::read_to_string(\"x\"); }\n",
    );
    // POISON: same text, no exemptions — every banned token must trip.
    let poison = gate_side_scan(cert_like, "unflagged.rs", &[]);
    assert!(
        poison.iter().any(|v| v.contains("alloc::"))
            && poison.iter().any(|v| v.contains("vec!"))
            && poison.iter().any(|v| v.contains("std::")),
        "alloc-using source without the flag must fail: {poison:?}"
    );
    // CLEAN: the exact exemption set the certificate registration carries.
    let clean = gate_side_scan(cert_like, "rfc0089_certificate.rs", REGISTERED[12].exempt);
    assert!(
        clean.is_empty(),
        "flagged registration must pass on the same token set: {clean:?}"
    );
    // The exempt list must be per-token: exempting only alloc:: must leave
    // vec! and std:: loud.
    let partial = gate_side_scan(
        cert_like,
        "partial.rs",
        &[(
            "alloc::",
            "cert feature is alloc-using by design; default build remains zero-alloc",
        )],
    );
    assert_eq!(partial.len(), 2, "unexempted tokens stay loud: {partial:?}");
    // And the live registered file must itself pass under its own row.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let text = std::fs::read_to_string(src.join("rfc0089_certificate.rs")).expect("read cert src");
    assert!(gate_side_scan(&text, "rfc0089_certificate.rs", REGISTERED[12].exempt).is_empty());
}

/// Parse the `[features]` table of a Cargo.toml text into (name, items)
/// rows. Handles multi-line arrays and `#` comments; items are the quoted
/// strings of the array.
fn parse_features(manifest: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    // Normalised table path of the current section (`[features]` -> ["features"]).
    let mut section: Vec<String> = Vec::new();
    let mut cur: Option<(String, String)> = None;
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if let Some((_, buf)) = cur.as_mut() {
            buf.push(' ');
            buf.push_str(line);
        } else {
            if line.starts_with('[') {
                let inner = line.trim_start_matches('[').trim_end_matches(']');
                section = key_path(inner);
                continue;
            }
            if line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                // B109: quoted ("default"), literal ('default') and dotted
                // (`features.default` at the root) keys normalise to one path.
                let mut path = section.clone();
                path.extend(key_path(k));
                if path.len() >= 2 && path[0] == "features" {
                    cur = Some((path[1..].join("."), v.to_string()));
                }
            }
        }
        let done = cur.as_ref().is_some_and(|(_, buf)| {
            let opens = buf.matches('[').count();
            opens > 0 && opens == buf.matches(']').count()
        });
        if done {
            if let Some((k, buf)) = cur.take() {
                out.push((k, quoted_items(&buf)));
            }
        }
    }
    out
}

/// Split a TOML key into path segments, honouring `"..."` and `'...'`
/// quoting (a dot inside quotes is part of the segment) and trimming
/// whitespace around each segment.
fn key_path(raw: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in raw.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                '"' | '\'' => quote = Some(c),
                '.' => parts.push(std::mem::take(&mut cur).trim().to_string()),
                _ => cur.push(c),
            },
        }
    }
    parts.push(cur.trim().to_string());
    parts
}

/// Every basic- or literal-quoted string in an array value, in order.
fn quoted_items(buf: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in buf.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    items.push(std::mem::take(&mut cur));
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                }
            }
        }
    }
    items
}

/// The feature-table row an item can reach. Cargo item forms: `name`,
/// `dep:name`, `name/feat`, `name?/feat`. Fail-closed (conservative) for a
/// gate that proves a module is compiled out of the default build: every
/// form reaches `name`, so a false refusal is possible but a false pass on
/// these forms is not.
fn feature_target(item: &str) -> &str {
    let t = item.strip_prefix("dep:").unwrap_or(item);
    let t = t.split('/').next().unwrap_or(t);
    t.trim_end_matches('?')
}

/// Features reachable from `[features].default` (transitively), plus the
/// list of every defined feature name.
fn default_closure(manifest: &str) -> (Vec<String>, Vec<String>) {
    let table = parse_features(manifest);
    let defined: Vec<String> = table.iter().map(|(k, _)| k.clone()).collect();
    let mut reach: Vec<String> = Vec::new();
    let mut work: Vec<String> = table
        .iter()
        .filter(|(k, _)| k == "default")
        .flat_map(|(_, v)| v.iter().map(|i| feature_target(i).to_string()))
        .collect();
    while let Some(f) = work.pop() {
        if reach.contains(&f) {
            continue;
        }
        if let Some((_, items)) = table.iter().find(|(k, _)| *k == f) {
            work.extend(items.iter().map(|i| feature_target(i).to_string()));
        }
        reach.push(f);
    }
    (reach, defined)
}

/// B95: an exemption row is only lawful if the module it exempts is
/// compiled out of the default build. For every Registered row with a
/// non-empty exempt list, the line DIRECTLY above `pub mod <stem>;` in
/// lib.rs must be an attribute-only `#[cfg(feature = "<name>")]` line (no
/// other item on it, no comment between), and `<name>` must be a defined
/// feature that is not reachable from `[features].default` in the
/// `manifest` text (read from Cargo.toml at run time by the caller).
/// Returns one refusal per violation.
fn cfg_gate_violations(lib: &str, entries: &[Registered], manifest: &str) -> Vec<String> {
    let lines: Vec<&str> = lib.lines().collect();
    let (default_reach, defined) = default_closure(manifest);
    let mut bad = Vec::new();
    for entry in entries {
        if entry.exempt.is_empty() {
            continue;
        }
        let stem = entry.name.trim_end_matches(".rs");
        let decl = format!("pub mod {stem};");
        let Some(idx) = lines.iter().position(|l| l.trim() == decl) else {
            bad.push(format!(
                "{}: CFG-GATE: `{decl}` not found in lib.rs",
                entry.name
            ));
            continue;
        };
        let feature = idx
            .checked_sub(1)
            .map(|p| lines[p].trim())
            .and_then(|l| l.strip_prefix("#[cfg(feature = \""))
            .and_then(|l| l.strip_suffix("\")]"))
            .filter(|f| !f.is_empty() && !f.contains('"'));
        let Some(feature) = feature else {
            bad.push(format!(
                "{}: CFG-GATE: exempt row but `{decl}` is not directly preceded by an \
                 attribute-only #[cfg(feature = \"...\")] line",
                entry.name
            ));
            continue;
        };
        if !defined.iter().any(|d| d == feature) {
            bad.push(format!(
                "{}: CFG-GATE: feature {feature:?} is not defined in Cargo.toml [features]",
                entry.name
            ));
        } else if default_reach.iter().any(|d| d == feature) {
            bad.push(format!(
                "{}: CFG-GATE: feature {feature:?} is default-enabled in Cargo.toml [features].default",
                entry.name
            ));
        }
    }
    bad
}

#[test]
fn exempt_rows_are_cfg_feature_gated_in_lib_rs() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib = std::fs::read_to_string(src.join("lib.rs")).expect("read lib.rs");
    // Table-length consistency: REGISTERED is the 23-row table.
    assert_eq!(REGISTERED.len(), 23, "REGISTERED length drifted");
    let exempt_rows = REGISTERED.iter().filter(|r| !r.exempt.is_empty()).count();
    assert!(exempt_rows >= 1, "no exempt rows: court would be vacuous");
    let bad = cfg_gate_violations(&lib, &REGISTERED, &real_manifest());
    assert!(
        bad.is_empty(),
        "EXEMPT ROW NOT FEATURE-GATED:\n{}",
        bad.join("\n")
    );
}

/// The crate's own Cargo.toml, read at run time (never a baked copy).
fn real_manifest() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("read crates/cgap-aoq/Cargo.toml")
}

#[test]
fn cfg_gate_court_poison_must_flip() {
    // Red Witness: the same lib.rs with every cfg(feature) attribute removed
    // must be refused once per exempt row; removing only one module's
    // attribute must refuse exactly that module.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib = std::fs::read_to_string(src.join("lib.rs")).expect("read lib.rs");
    let exempt_rows = REGISTERED.iter().filter(|r| !r.exempt.is_empty()).count();

    let stripped: String = lib
        .lines()
        .filter(|l| !l.trim().starts_with("#[cfg(feature = \""))
        .collect::<Vec<_>>()
        .join("\n");
    let manifest = real_manifest();
    let bad = cfg_gate_violations(&stripped, &REGISTERED, &manifest);
    assert_eq!(
        bad.len(),
        exempt_rows,
        "VACUOUS GATE: cfg-stripped lib.rs not refused for every exempt row: {bad:?}"
    );

    // Single-module poison: drop the attribute line directly above pqc_seal.
    let lines: Vec<&str> = lib.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.trim() == "pub mod pqc_seal;")
        .expect("pqc_seal declared in lib.rs");
    assert!(lines[at - 1].trim().starts_with("#[cfg(feature = \""));
    let mut poisoned = lines.clone();
    poisoned.remove(at - 1);
    let bad = cfg_gate_violations(&poisoned.join("\n"), &REGISTERED, &manifest);
    assert_eq!(bad.len(), 1, "exactly pqc_seal must be refused: {bad:?}");
    assert!(bad[0].starts_with("pqc_seal.rs"), "wrong row named: {bad:?}");

    // A non-feature cfg is not a feature gate.
    let wrong = "#[cfg(test)]\npub mod pqc_seal;\n";
    let pqc_only = [Registered {
        name: "pqc_seal.rs",
        exempt: &[(
            "alloc::",
            "pqc feature is alloc-using by design; default build remains zero-alloc",
        )],
    }];
    assert_eq!(cfg_gate_violations(wrong, &pqc_only, &manifest).len(), 1);
    // And a missing declaration is refused, not skipped.
    assert_eq!(cfg_gate_violations("", &pqc_only, &manifest).len(), 1);

    // Red Witness (one-line different item): the cfg sits on the SAME line as
    // another item, so it does not own the next line's `pub mod`.
    let one_line = "#[cfg(feature = \"pqc\")] pub mod other;\npub mod pqc_seal;\n";
    let bad = cfg_gate_violations(one_line, &pqc_only, &manifest);
    assert_eq!(bad.len(), 1, "one-line cfg owner must be refused: {bad:?}");
    assert!(bad[0].contains("attribute-only"), "wrong reason: {bad:?}");
    // Red Witness (not directly above): a comment between attribute and mod.
    let gap = "#[cfg(feature = \"pqc\")]\n// note\npub mod pqc_seal;\n";
    let bad = cfg_gate_violations(gap, &pqc_only, &manifest);
    assert_eq!(bad.len(), 1, "non-adjacent cfg must be refused: {bad:?}");
    assert!(bad[0].contains("attribute-only"), "wrong reason: {bad:?}");
    // Control: the well-formed pair passes against the real manifest.
    let good = "#[cfg(feature = \"pqc\")]\npub mod pqc_seal;\n";
    assert!(cfg_gate_violations(good, &pqc_only, &manifest).is_empty());

    // Red Witness (default-enabled): the real manifest with pqc added to
    // [features].default must refuse the otherwise well-formed gate, for the
    // default reason (not the attribute reason).
    let planted_manifest = manifest.replacen("[features]\n", "[features]\ndefault = [\"pqc\"]\n", 1);
    assert_ne!(planted_manifest, manifest, "plant must change the manifest");
    let bad = cfg_gate_violations(good, &pqc_only, &planted_manifest);
    assert_eq!(bad.len(), 1, "default-enabled pqc must be refused: {bad:?}");
    assert!(bad[0].contains("default-enabled"), "wrong reason: {bad:?}");
    // Transitive + multi-line default: default -> a -> pqc.
    let transitive = "[features]\ndefault = [\n  \"a\", # c\n]\na = [\"pqc\"]\npqc = []\n";
    let bad = cfg_gate_violations(good, &pqc_only, transitive);
    assert_eq!(bad.len(), 1, "transitive default must be refused: {bad:?}");
    assert!(bad[0].contains("default-enabled"), "wrong reason: {bad:?}");
    // Control: same table without the default edge passes.
    let clean_manifest = "[features]\ndefault = []\na = [\"pqc\"]\npqc = []\n";
    assert!(cfg_gate_violations(good, &pqc_only, clean_manifest).is_empty());
    // Undefined feature is refused.
    let bad = cfg_gate_violations(good, &pqc_only, "[features]\ncert = []\n");
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert!(bad[0].contains("not defined"), "wrong reason: {bad:?}");

    // B109 Red Witnesses: each plant reaches `pqc` from default ONLY through
    // the form named, and must be refused for the default-enabled reason.
    // The same plants under the old bare-key / bare-item parser pass.
    let default_plants = [
        ("quoted default key", "[features]\n\"default\" = [\"pqc\"]\npqc = []\n"),
        ("literal-quoted key and item", "[features]\n'default' = ['pqc']\npqc = []\n"),
        ("dotted root key", "features.default = [\"pqc\"]\nfeatures.pqc = []\n"),
        ("quoted header", "[\"features\"]\ndefault = [\"pqc\"]\npqc = []\n"),
        ("quoted transitive row", "[features]\ndefault = [\"a\"]\n\"a\" = [\"pqc\"]\npqc = []\n"),
        ("dep: item", "[features]\ndefault = [\"dep:pqc\"]\npqc = []\n"),
        ("crate/feature item", "[features]\ndefault = [\"pqc/serde\"]\npqc = []\n"),
        ("weak crate?/feature item", "[features]\ndefault = [\"pqc?/serde\"]\npqc = []\n"),
        (
            "transitive dep: item",
            "[features]\ndefault = [\"a\"]\na = [\"dep:pqc\"]\npqc = []\n",
        ),
        (
            "transitive crate/feature item",
            "[features]\ndefault = [\"a\"]\na = [\"pqc/serde\"]\npqc = []\n",
        ),
    ];
    for (label, m) in default_plants {
        let bad = cfg_gate_violations(good, &pqc_only, m);
        assert_eq!(bad.len(), 1, "{label}: must be refused: {bad:?}");
        assert!(bad[0].contains("default-enabled"), "{label}: wrong reason: {bad:?}");
    }
    // Controls: unrelated targets, and a `default` key in a non-features
    // table, stay clean.
    let clean_controls = [
        "[features]\n\"default\" = [\"dep:other\"]\nother = []\npqc = []\n",
        "[features]\ndefault = [\"other/serde\", \"other?/std\"]\nother = []\npqc = []\n",
        "[package.metadata]\ndefault = [\"pqc\"]\n[features]\ndefault = []\npqc = []\n",
    ];
    for m in clean_controls {
        let bad = cfg_gate_violations(good, &pqc_only, m);
        assert!(bad.is_empty(), "control must pass: {m:?}: {bad:?}");
    }
}
