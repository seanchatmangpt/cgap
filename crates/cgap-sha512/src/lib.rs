//! `#![no_std]` FIPS 180-4 SHA-512, RFC 2104 HMAC-SHA-512, and RFC 5869 HKDF-SHA-512.
//! Extracted from `cgap-aoq::aoq4_kdf` as the single shared SHA-512 substrate across
//! the `cgap` workspace (zero new external dependencies).
#![no_std]
#![forbid(unsafe_code)]

use zeroize::{Zeroize, Zeroizing};

/// SHA-512 block size in bytes.
pub const BLOCK: usize = 128;
/// SHA-512 digest length in bytes.
pub const HASH_LEN: usize = 64;

const K: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

const H0: [u64; 8] = [
    0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
    0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
];

fn compress(h: &mut [u64; 8], blk: &[u8]) {
    let mut w = Zeroizing::new([0u64; 80]);
    for i in 0..16 {
        let mut a = [0u8; 8];
        a.copy_from_slice(&blk[i * 8..i * 8 + 8]);
        w[i] = u64::from_be_bytes(a);
    }
    for i in 16..80 {
        let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
        let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..80 {
        let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
        let ch = (e & f) ^ (!e & g);
        let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
        *x = x.wrapping_add(y);
    }
}

/// Incremental SHA-512 with volatile zeroization on drop.
#[derive(Clone)]
pub struct Sha512 {
    h: [u64; 8],
    buf: [u8; BLOCK],
    fill: usize,
    total: u128,
}

impl Drop for Sha512 {
    fn drop(&mut self) {
        self.h.zeroize();
        self.buf.zeroize();
        self.fill.zeroize();
        self.total.zeroize();
    }
}

impl Default for Sha512 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha512 {
    pub fn new() -> Self {
        Self { h: H0, buf: [0; BLOCK], fill: 0, total: 0 }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total += data.len() as u128;
        if self.fill > 0 {
            let n = core::cmp::min(BLOCK - self.fill, data.len());
            self.buf[self.fill..self.fill + n].copy_from_slice(&data[..n]);
            self.fill += n;
            data = &data[n..];
            if self.fill == BLOCK {
                let b = Zeroizing::new(self.buf);
                compress(&mut self.h, &b[..]);
                self.buf.zeroize();
                self.fill = 0;
            }
        }
        while data.len() >= BLOCK {
            compress(&mut self.h, &data[..BLOCK]);
            data = &data[BLOCK..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.fill = data.len();
        }
    }

    pub fn finalize(mut self) -> [u8; HASH_LEN] {
        let bits = self.total * 8;
        let mut pad = [0u8; 2 * BLOCK];
        pad[0] = 0x80;
        let padlen = if self.fill < 112 { 112 - self.fill } else { 240 - self.fill };
        pad[padlen..padlen + 16].copy_from_slice(&bits.to_be_bytes());
        let total = self.total;
        self.update(&pad[..padlen + 16]);
        self.total = total;
        let mut out = [0u8; HASH_LEN];
        for (i, v) in self.h.iter().enumerate() {
            out[i * 8..i * 8 + 8].copy_from_slice(&v.to_be_bytes());
        }
        out
    }
}

/// One-shot FIPS 180-4 SHA-512.
pub fn sha512(data: &[u8]) -> [u8; HASH_LEN] {
    let mut s = Sha512::new();
    s.update(data);
    s.finalize()
}

/// HMAC-SHA-512 (RFC 2104) over the concatenation of `parts`.
pub fn hmac_parts(key: &[u8], parts: &[&[u8]]) -> Zeroizing<[u8; HASH_LEN]> {
    let mut k = Zeroizing::new([0u8; BLOCK]);
    if key.len() > BLOCK {
        let kd = Zeroizing::new(sha512(key));
        k[..HASH_LEN].copy_from_slice(&kd[..]);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = Zeroizing::new([0x36u8; BLOCK]);
    let mut opad = Zeroizing::new([0x5cu8; BLOCK]);
    for i in 0..BLOCK {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Sha512::new();
    inner.update(&ipad[..]);
    for p in parts {
        inner.update(p);
    }
    let inner_d = Zeroizing::new(inner.finalize());
    let mut outer = Sha512::new();
    outer.update(&opad[..]);
    outer.update(&inner_d[..]);
    Zeroizing::new(outer.finalize())
}

/// HMAC-SHA-512 (RFC 2104). The returned array is the caller's to wipe.
pub fn hmac_sha512(key: &[u8], msg: &[u8]) -> [u8; HASH_LEN] {
    *hmac_parts(key, &[msg])
}

/// HKDF-Extract: PRK = HMAC(salt, IKM); empty salt means HashLen zero bytes.
pub fn hkdf_extract_sha512(salt: &[u8], ikm: &[u8]) -> [u8; HASH_LEN] {
    *hkdf_extract_sha512_z(salt, ikm)
}

/// HKDF-Extract returning the PRK wrapped so it is wiped on drop.
pub fn hkdf_extract_sha512_z(salt: &[u8], ikm: &[u8]) -> Zeroizing<[u8; HASH_LEN]> {
    if salt.is_empty() {
        hmac_parts(&[0u8; HASH_LEN], &[ikm])
    } else {
        hmac_parts(salt, &[ikm])
    }
}

/// HKDF-Expand (RFC 5869). Returns `Err(())` if `out.len() > 255 * 64`.
pub fn hkdf_expand_sha512(prk: &[u8; HASH_LEN], info: &[u8], out: &mut [u8]) -> Result<(), ()> {
    if out.len() > 255 * HASH_LEN {
        return Err(());
    }
    let mut t = Zeroizing::new([0u8; HASH_LEN]);
    let mut tlen = 0usize;
    let mut off = 0usize;
    let mut ctr: u8 = 1;
    while off < out.len() {
        let next = hmac_parts(prk, &[&t[..tlen], info, &[ctr]]);
        t.copy_from_slice(&next[..]);
        tlen = HASH_LEN;
        let n = core::cmp::min(HASH_LEN, out.len() - off);
        out[off..off + n].copy_from_slice(&t[..n]);
        off += n;
        ctr = ctr.wrapping_add(1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fips180_4_empty_and_abc() {
        let empty = sha512(b"");
        assert_eq!(
            empty,
            [
                0xcf, 0x83, 0xe1, 0x35, 0x7e, 0xef, 0xb8, 0xbd, 0xf1, 0x54, 0x28, 0x50, 0xd6,
                0x6d, 0x80, 0x07, 0xd6, 0x20, 0xe4, 0x05, 0x0b, 0x57, 0x15, 0xdc, 0x83, 0xf4,
                0xa9, 0x21, 0xd3, 0x6c, 0xe9, 0xce, 0x47, 0xd0, 0xd1, 0x3c, 0x5d, 0x85, 0xf2,
                0xb0, 0xff, 0x83, 0x18, 0xd2, 0x87, 0x7e, 0xec, 0x2f, 0x63, 0xb9, 0x31, 0xbd,
                0x47, 0x41, 0x7a, 0x81, 0xa5, 0x38, 0x32, 0x7a, 0xf9, 0x27, 0xda, 0x3e,
            ]
        );
        let abc = sha512(b"abc");
        assert_eq!(
            abc,
            [
                0xdd, 0xaf, 0x35, 0xa1, 0x93, 0x61, 0x7a, 0xba, 0xcc, 0x41, 0x73, 0x49, 0xae,
                0x20, 0x41, 0x31, 0x12, 0xe6, 0xfa, 0x4e, 0x89, 0xa9, 0x7e, 0xa2, 0x0a, 0x9e,
                0xee, 0xe6, 0x4b, 0x55, 0xd3, 0x9a, 0x21, 0x92, 0x99, 0x2a, 0x27, 0x4f, 0xc1,
                0xa8, 0x36, 0xba, 0x3c, 0x23, 0xa3, 0xfe, 0xeb, 0xbd, 0x45, 0x4d, 0x44, 0x23,
                0x64, 0x3c, 0xe8, 0x0e, 0x2a, 0x9a, 0xc9, 0x4f, 0xa5, 0x4c, 0xa4, 0x9f,
            ]
        );
    }

    #[test]
    fn tamper_and_hkdf_oversize_refuse() {
        assert_ne!(sha512(b"abc"), sha512(b"abd"));
        let prk = hkdf_extract_sha512(b"salt", b"ikm");
        let mut too_big = [0u8; 255 * HASH_LEN + 1];
        assert_eq!(hkdf_expand_sha512(&prk, b"info", &mut too_big), Err(()));
    }

    #[test]
    fn rfc4231_test_case_2_and_long_key() {
        // RFC 4231 Section 4.3 Test Case 2 (HMAC-SHA-512)
        let mac = hmac_sha512(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            mac,
            [
                0x16, 0x4b, 0x7a, 0x7b, 0xfc, 0xf8, 0x19, 0xe2, 0xe3, 0x95, 0xfb, 0xe7, 0x3b,
                0x56, 0xe0, 0xa3, 0x87, 0xbd, 0x64, 0x22, 0x2e, 0x83, 0x1f, 0xd6, 0x10, 0x27,
                0x0c, 0xd7, 0xea, 0x25, 0x05, 0x54, 0x97, 0x58, 0xbf, 0x75, 0xc0, 0x5a, 0x99,
                0x4a, 0x6d, 0x03, 0x4f, 0x65, 0xf8, 0xf0, 0xe6, 0xfd, 0xca, 0xea, 0xb1, 0xa3,
                0x4d, 0x4a, 0x6b, 0x4b, 0x63, 0x6e, 0x07, 0x0a, 0x38, 0xbc, 0xe7, 0x37,
            ]
        );
        let mac_parts = hmac_parts(b"Jefe", &[b"what do ya ", b"want for ", b"nothing?"]);
        assert_eq!(*mac_parts, mac);

        // RFC 4231 Section 4.7 Test Case 6 (key > 128-byte SHA-512 block)
        let long_key = [0xaa_u8; 131];
        let mac_long = hmac_sha512(
            &long_key,
            b"Test Using Larger Than Block-Size Key - Hash Key First",
        );
        assert_eq!(
            mac_long,
            [
                0x80, 0xb2, 0x42, 0x63, 0xc7, 0xc1, 0xa3, 0xeb, 0xb7, 0x14, 0x93, 0xc1, 0xdd,
                0x7b, 0xe8, 0xb4, 0x9b, 0x46, 0xd1, 0xf4, 0x1b, 0x4a, 0xee, 0xc1, 0x12, 0x1b,
                0x01, 0x37, 0x83, 0xf8, 0xf3, 0x52, 0x6b, 0x56, 0xd0, 0x37, 0xe0, 0x5f, 0x25,
                0x98, 0xbd, 0x0f, 0xd2, 0x21, 0x5d, 0x6a, 0x1e, 0x52, 0x95, 0xe6, 0x4f, 0x73,
                0xf6, 0x3f, 0x0a, 0xec, 0x8b, 0x91, 0x5a, 0x98, 0x5d, 0x78, 0x65, 0x98,
            ]
        );

        // Tamper sensitivity on key and message
        assert_ne!(hmac_sha512(b"Jefd", b"what do ya want for nothing?"), mac);
        assert_ne!(hmac_sha512(b"Jefe", b"what do ya want for nothing!"), mac);
    }

    #[test]
    fn hkdf_sha512_rfc5869_tc1_inputs_and_roundtrip() {
        // RFC 5869 Test Case 1 inputs instantiated with SHA-512 (verified via Python hmac+hashlib.sha512)
        let ikm = [0x0b_u8; 22];
        let salt = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c,
        ];
        let info = [0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9];

        let prk = hkdf_extract_sha512(&salt, &ikm);
        let prk_z = hkdf_extract_sha512_z(&salt, &ikm);
        let expected_prk = [
            0x66, 0x57, 0x99, 0x82, 0x37, 0x37, 0xde, 0xd0, 0x4a, 0x88, 0xe4, 0x7e, 0x54, 0xa5,
            0x89, 0x0b, 0xb2, 0xc3, 0xd2, 0x47, 0xc7, 0xa4, 0x25, 0x4a, 0x8e, 0x61, 0x35, 0x07,
            0x23, 0x59, 0x0a, 0x26, 0xc3, 0x62, 0x38, 0x12, 0x7d, 0x86, 0x61, 0xb8, 0x8c, 0xf8,
            0x0e, 0xf8, 0x02, 0xd5, 0x7e, 0x2f, 0x7c, 0xeb, 0xcf, 0x1e, 0x00, 0xe0, 0x83, 0x84,
            0x8b, 0xe1, 0x99, 0x29, 0xc6, 0x1b, 0x42, 0x37,
        ];
        assert_eq!(prk, expected_prk);
        assert_eq!(*prk_z, expected_prk);

        let mut okm42 = [0u8; 42];
        assert_eq!(hkdf_expand_sha512(&prk, &info, &mut okm42), Ok(()));
        assert_eq!(
            okm42,
            [
                0x83, 0x23, 0x90, 0x08, 0x6c, 0xda, 0x71, 0xfb, 0x47, 0x62, 0x5b, 0xb5, 0xce,
                0xb1, 0x68, 0xe4, 0xc8, 0xe2, 0x6a, 0x1a, 0x16, 0xed, 0x34, 0xd9, 0xfc, 0x7f,
                0xe9, 0x2c, 0x14, 0x81, 0x57, 0x93, 0x38, 0xda, 0x36, 0x2c, 0xb8, 0xd9, 0xf9,
                0x25, 0xd7, 0xcb,
            ]
        );

        // Multi-block expansion (> HASH_LEN) preserves prefix and matches 2-block KAT
        let mut okm80 = [0u8; 80];
        assert_eq!(hkdf_expand_sha512(&prk, &info, &mut okm80), Ok(()));
        assert_eq!(&okm80[..42], &okm42[..]);
        assert_eq!(
            okm80,
            [
                0x83, 0x23, 0x90, 0x08, 0x6c, 0xda, 0x71, 0xfb, 0x47, 0x62, 0x5b, 0xb5, 0xce,
                0xb1, 0x68, 0xe4, 0xc8, 0xe2, 0x6a, 0x1a, 0x16, 0xed, 0x34, 0xd9, 0xfc, 0x7f,
                0xe9, 0x2c, 0x14, 0x81, 0x57, 0x93, 0x38, 0xda, 0x36, 0x2c, 0xb8, 0xd9, 0xf9,
                0x25, 0xd7, 0xcb, 0xcc, 0xe0, 0xdf, 0xf7, 0x09, 0x87, 0x69, 0xcf, 0x15, 0x95,
                0x98, 0x67, 0xd5, 0x71, 0xc1, 0x71, 0x54, 0x50, 0xcb, 0x53, 0x01, 0x37, 0xbe,
                0x3f, 0xb6, 0x2f, 0x3c, 0xf3, 0x2b, 0x84, 0xfe, 0xba, 0x8f, 0x1e, 0xb1, 0xb5,
                0x63, 0xe2,
            ]
        );

        // Determinism, empty-salt equivalence, zero-len expand, and tamper sensitivity
        let mut okm42_repeat = [0u8; 42];
        assert_eq!(hkdf_expand_sha512(&prk, &info, &mut okm42_repeat), Ok(()));
        assert_eq!(okm42_repeat, okm42);

        assert_eq!(
            hkdf_extract_sha512(b"", &ikm),
            hkdf_extract_sha512(&[0u8; HASH_LEN], &ikm)
        );
        assert_eq!(hkdf_expand_sha512(&prk, &info, &mut []), Ok(()));

        let mut tampered_prk = prk;
        tampered_prk[0] ^= 0x01;
        let mut okm_tampered = [0u8; 42];
        assert_eq!(
            hkdf_expand_sha512(&tampered_prk, &info, &mut okm_tampered),
            Ok(())
        );
        assert_ne!(okm_tampered, okm42);

        let mut tampered_info = info;
        tampered_info[0] ^= 0x01;
        assert_eq!(
            hkdf_expand_sha512(&prk, &tampered_info, &mut okm_tampered),
            Ok(())
        );
        assert_ne!(okm_tampered, okm42);

        assert_ne!(hkdf_extract_sha512(b"salt-a", &ikm), hkdf_extract_sha512(b"salt-b", &ikm));
        assert_ne!(hkdf_extract_sha512(&salt, b"ikm-a"), hkdf_extract_sha512(&salt, b"ikm-b"));
    }

    #[test]
    fn sha512_incremental_and_drop_zeroization() {
        let msg = [0x42_u8; 200];
        let oneshot = sha512(&msg);

        // Crossing 128-byte block boundary wipes internal staging buffer immediately
        let mut inc = Sha512::new();
        inc.update(&msg[..64]);
        assert_eq!(inc.fill, 64);
        inc.update(&msg[64..128]);
        assert_eq!(inc.fill, 0);
        assert_eq!(inc.buf, [0u8; BLOCK]);
        inc.update(&msg[128..]);
        assert_eq!(inc.fill, 72);
        assert_eq!(inc.finalize(), oneshot);

        // Verify Drop zeroization contracts on Sha512 and Zeroizing wrappers (safe no_std)
        assert!(core::mem::needs_drop::<Sha512>());
        assert!(core::mem::needs_drop::<Zeroizing<[u8; HASH_LEN]>>());

        let mut pending = Sha512::new();
        pending.update(b"sensitive intermediate material");
        core::mem::drop(pending);

        let mac_z = hmac_parts(b"key", &[b"secret"]);
        let prk_z = hkdf_extract_sha512_z(b"salt", b"ikm");
        core::mem::drop(mac_z);
        core::mem::drop(prk_z);
    }
}
