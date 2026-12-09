// AOQ4 v26.12.8 lane L18: B-band drift court (Rust table vs C header vs offsets doc).
//
//! AOQ4 B-band drift court: pins `cgap_arrow::status_band_v4::STATUS_BAND_V4`
//! against `include/cgap_aoq4.h` (`#define CGAP_AOQ4_STATUS_* 0x...u`, parsed
//! at test runtime) and `docs/aoq4-header-offsets.md`.
//!
//! GO LEG: the AOQ1 court's Go projection is arcus `aoq_ipc.go`, outside
//! this lane's ownership and carrying no B-band constants; the gap is
//! recorded here, not papered over: `go_b_band_projection_absent_is_disclosed`.
//!
//! ANTI-VACUITY: in-memory mutations of the header and doc text must change
//! the parsed tables.

#![cfg(test)]
use std::fs;
use std::path::PathBuf;

use cgap_arrow::status_band_v4::STATUS_BAND_V4;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate parent")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn parse_hex(tok: &str) -> u32 {
    u32::from_str_radix(tok.trim_end_matches('u').trim_start_matches("0x"), 16)
        .expect("hex literal parses")
}

/// (word, suffix) pairs for every `#define <prefix><SUFFIX> 0x...u` line.
fn parse_defines(src: &str, prefix: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for line in src.lines() {
        if let Some(rest) = line.trim().strip_prefix("#define ") {
            if let Some(rest) = rest.strip_prefix(prefix) {
                let mut parts = rest.split_whitespace();
                let suffix = parts.next().expect("define name").to_string();
                let val = parts.next().expect("define value");
                out.push((parse_hex(val), suffix));
            }
        }
    }
    out
}

fn producer() -> Vec<(u32, String)> {
    STATUS_BAND_V4
        .iter()
        .map(|(w, n)| (*w, n.to_string()))
        .collect()
}

/// Wire words listed in the doc's band table (`| 0x4347B00x | NAME | ...`).
fn parse_doc_band(src: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for line in src.lines() {
        let cells: Vec<&str> = line.split('|').map(|c| c.trim()).collect();
        if cells.len() > 3 && cells[1].starts_with("0x4347B0") {
            out.push((parse_hex(cells[1]), cells[2].trim_matches('`').to_string()));
        }
    }
    out
}

#[test]
fn rust_table_matches_c_header_band() {
    let src = fs::read_to_string(root().join("include/cgap_aoq4.h")).expect("header readable");
    let c = parse_defines(&src, "CGAP_AOQ4_STATUS_");
    assert_eq!(c.len(), 8, "eight CGAP_AOQ4_STATUS_* defines");
    assert_eq!(c, producer(), "include/cgap_aoq4.h DRIFTED from STATUS_BAND_V4");
}

#[test]
fn rust_table_matches_offsets_doc_band() {
    let src =
        fs::read_to_string(root().join("docs/aoq4-header-offsets.md")).expect("doc readable");
    let d = parse_doc_band(&src);
    assert_eq!(d.len(), 8, "eight band rows in the doc");
    assert_eq!(d, producer(), "docs/aoq4-header-offsets.md DRIFTED from STATUS_BAND_V4");
}

#[test]
fn header_refusals_flags_and_offsets_match_contract() {
    let src = fs::read_to_string(root().join("include/cgap_aoq4.h")).expect("header readable");

    let refusals = parse_defines(&src, "CGAP_AOQ4_REFUSAL_");
    assert_eq!(refusals.len(), 12);
    for (i, (w, _)) in refusals.iter().enumerate() {
        assert_eq!(*w, 0xE581 + i as u32, "refusal slot {i} must be 0xE580+n");
    }

    let flags = parse_defines(&src, "CGAP_AOQ4_FLAG_");
    let get = |n: &str| flags.iter().find(|(_, s)| s == n).map(|(w, _)| *w);
    assert_eq!(get("SHA512_ANCHOR"), Some(0x0001));
    assert_eq!(get("PCCF_V2_768"), Some(0x0002));
    assert_eq!(get("ARROW_SLAB"), Some(0x0004));
    assert_eq!(get("BLIND_ROUTE"), Some(0x0008));
    assert_eq!(get("REKEY_BOUNDARY"), Some(0x0010));
    assert_eq!(get("REFUSAL_FRAME"), Some(0x0020));
    assert_eq!(get("RESERVED_MASK"), Some(0xFFC0));

    // Offsets: each *_OFFSET + *_SIZE of the hot header chains to the next.
    let off = |n: &str| -> u32 {
        src.lines()
            .find_map(|l| {
                let mut p = l.trim().strip_prefix("#define ")?.split_whitespace();
                if p.next()? == n {
                    let v = p.next()?;
                    Some(if v.starts_with("0x") { parse_hex(v) } else { v.parse().ok()? })
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("define {n} missing"))
    };
    let chain = [
        "MAGIC",
        "WIRE_VERSION",
        "FRAME_FLAGS",
        "PROFILE_ID",
        "OPCODE_OR_REFUSAL",
        "TRIAGE_OR_BAND",
        "EPOCH_ID",
        "SEQUENCE_NO",
        "PAYLOAD_BYTE_LEN",
        "ROUTE_TAG",
        "HEADER_GMAC_TAG",
    ];
    let mut cursor = 0;
    for f in chain {
        let o = off(&format!("CGAP_AOQ4_{f}_OFFSET"));
        assert_eq!(o, cursor, "{f} offset must be contiguous");
        cursor = o + off(&format!("CGAP_AOQ4_{f}_SIZE"));
    }
    assert_eq!(cursor, 64, "hot header ends at byte 64");
    assert_eq!(off("CGAP_AOQ4_SLAB_SHA512_OFFSET"), 0x40);
    assert_eq!(off("CGAP_AOQ4_ONTOLOGY_ANCHOR_OFFSET"), 0x80);
    assert_eq!(off("CGAP_AOQ4_LEASE_NULLIFIER_OFFSET"), 0xA0);
}

#[test]
fn go_b_band_projection_absent_is_disclosed() {
    // The AOQ1 Go leg reads arcus aoq_ipc.go (A-band). No B-band Go
    // projection exists under cgap-owned files for this lane; disclosed gap.
    eprintln!("GAP-GO-B-BAND: no arcus B-band projection owned by lane L18; not observed");
}

#[test]
fn court_flips_on_mutated_header_and_doc() {
    let want = producer();
    let h = fs::read_to_string(root().join("include/cgap_aoq4.h")).expect("header readable");
    let mh = h.replace(
        "#define CGAP_AOQ4_STATUS_HEADER_GEOMETRY_VALID 0x4347B001u",
        "#define CGAP_AOQ4_STATUS_HEADER_GEOMETRY_VALID 0x4347B009u",
    );
    assert_ne!(mh, h, "mutation must apply");
    assert_ne!(
        parse_defines(&mh, "CGAP_AOQ4_STATUS_"),
        want,
        "VACUOUS COURT: mutated header still matched"
    );

    let d = fs::read_to_string(root().join("docs/aoq4-header-offsets.md")).expect("doc readable");
    let md = d.replace("| 0x4347B003 |", "| 0x4347A003 |");
    assert_ne!(md, d, "mutation must apply");
    assert_ne!(parse_doc_band(&md), want, "VACUOUS COURT: mutated doc still matched");
}
