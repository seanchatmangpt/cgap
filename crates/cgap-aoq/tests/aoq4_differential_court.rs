// AOQ4 v26.12.8 lane C02 cgap-aoq-header-kdf: differential court vs canonical fmam-aoq4 vectors.
// Fails closed if either shared golden file is absent. Header golden: python3 struct.pack.
use cgap_aoq::aoq4_header::*;
use cgap_aoq::aoq4_kdf::*;
use std::path::PathBuf;

fn read_closed(p: PathBuf) -> String {
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("FAIL-CLOSED: {}: {e}", p.display()))
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    assert!(s.len() % 2 == 0, "odd hex");
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn golden() -> std::collections::HashMap<String, Vec<u8>> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/aoq4_header_golden.hex");
    read_closed(p)
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (k, v) = l.split_once(' ').expect("golden line");
            (k.to_string(), unhex(v))
        })
        .collect()
}

#[test]
fn hkdf_hmac_agree_with_fmam_cross_vectors() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fmam/crates/fmam-aoq4/tests/vectors/hkdf_sha512_cross.txt");
    let txt = read_closed(p);
    let (mut hk, mut hm) = (0, 0);
    for l in txt.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let f: Vec<&str> = l.split_whitespace().collect();
        match f[0] {
            "HKDF" => {
                assert_eq!(f.len(), 7, "{l}");
                let (ikm, salt, info) = (unhex(f[1]), unhex(f[2]), unhex(f[3]));
                let len: usize = f[4].parse().unwrap();
                let prk = hkdf_extract_sha512(&salt, &ikm);
                assert_eq!(prk.to_vec(), unhex(f[5]), "PRK {l}");
                let mut okm = vec![0u8; len];
                hkdf_expand_sha512(&prk, &info, &mut okm).unwrap();
                assert_eq!(okm, unhex(f[6]), "OKM {l}");
                hk += 1;
            }
            "HMAC" => {
                assert_eq!(f.len(), 4, "{l}");
                assert_eq!(hmac_sha512(&unhex(f[1]), &unhex(f[2])).to_vec(), unhex(f[3]), "{l}");
                hm += 1;
            }
            other => panic!("unknown vector row {other}"),
        }
    }
    assert!(hk >= 20 && hm >= 5, "vacuous: {hk} HKDF {hm} HMAC rows");
}

#[test]
fn hkdf_expand_budget_refusal_e586() {
    let mut out = vec![0u8; 255 * 64 + 1];
    let r = hkdf_expand_sha512(&[0u8; 64], b"", &mut out);
    assert_eq!(r, Err(Aoq4Refusal::BudgetOrCapacityOverflow));
    assert_eq!(Aoq4Refusal::BudgetOrCapacityOverflow.code(), 0xE586);
}

#[test]
fn sha512_matches_python_hashlib_golden() {
    let g = golden();
    assert_eq!(sha512(b"abc").to_vec(), g["SHA512_ABC"]);
    // streaming across block boundaries equals one-shot
    let big = vec![b'a'; 1_000_000];
    assert_eq!(sha512(&big).to_vec(), g["SHA512_1M"]);
    let mut s = Sha512::new();
    for c in big.chunks(137) {
        s.update(c);
    }
    assert_eq!(s.finalize().to_vec(), g["SHA512_1M"]);
}

#[test]
fn header_encode_decode_triage_agree_with_golden() {
    let g = golden();
    let bytes = &g["HEADER"];
    assert_eq!(bytes.len(), 64);
    let h = Aoq4HotHeader::decode(bytes).expect("decode golden");
    assert_eq!(h.frame_flags, FLAG_SHA512_ANCHOR | FLAG_PCCF_V2_768);
    assert_eq!(h.profile_id, PROFILE_NATO_EU_HYBRID_L5);
    assert_eq!(h.epoch_id, 0x1122334455667788);
    assert_eq!(h.payload_byte_len, 256);
    assert_eq!(h.encode().to_vec(), *bytes, "encode(decode(golden)) != golden");
    let mut arr = [0u8; 64];
    arr.copy_from_slice(bytes);
    let want = u32::from_be_bytes(g["TRIAGE"][..4].try_into().unwrap());
    assert_eq!(h.triage_or_band, want);
    let mut zeroed = h;
    zeroed.triage_or_band = 0;
    zeroed.set_triage();
    assert_eq!(zeroed.triage_or_band, want, "triage drift vs python FNV-1a");
    assert_eq!(fnv_triage(&arr), want);
    assert_eq!(h.aad_hot().to_vec(), g["AAD"]);
}

#[test]
fn header_refusals_match_canonical_order() {
    let g = golden();
    let good = g["HEADER"].clone();
    let mut b = good.clone();
    b[0] = b'X';
    assert_eq!(Aoq4HotHeader::decode(&b), Err(Aoq4Refusal::HeaderOrOpcodeInvalid));
    assert_eq!(Aoq4HotHeader::decode(&good[..63]), Err(Aoq4Refusal::HeaderOrOpcodeInvalid));
    let mut b = good.clone();
    b[OFF_WIRE_VERSION] = 3;
    assert_eq!(Aoq4HotHeader::decode(&b), Err(Aoq4Refusal::HeaderOrOpcodeInvalid));
    let mut b = good.clone();
    b[OFF_FRAME_FLAGS] |= 0x40;
    assert_eq!(Aoq4HotHeader::decode(&b), Err(Aoq4Refusal::HeaderOrOpcodeInvalid));
    let mut b = good.clone();
    b[OFF_PROFILE_ID] = 0xFF;
    assert_eq!(Aoq4HotHeader::decode(&b), Err(Aoq4Refusal::ProfileDowngradeForbidden));
    let mut b = good;
    b[OFF_PAYLOAD_BYTE_LEN] = 1;
    assert_eq!(Aoq4HotHeader::decode(&b), Err(Aoq4Refusal::HeaderOrOpcodeInvalid));
}

#[test]
fn anchor_agrees_with_golden() {
    let g = golden();
    let a = Aoq4AnchorHeader::for_slab(b"slab", b"ttl", b"lease");
    assert_eq!(a.encode().to_vec(), g["ANCHOR"]);
    assert_eq!(Aoq4AnchorHeader::decode(&g["ANCHOR"]).unwrap(), a);
    assert_eq!(Aoq4AnchorHeader::decode(&g["ANCHOR"][..127]), Err(Aoq4Refusal::HeaderOrOpcodeInvalid));
}
