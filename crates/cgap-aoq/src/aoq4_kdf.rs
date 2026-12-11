// AOQ4 v26.12.8 lane C02 cgap-aoq-header-kdf: local SHA-512 (FIPS 180-4), HMAC, HKDF (RFC 5869).
// No sha2 in cgap Cargo.lock: implemented locally; differential vs fmam hkdf_sha512_cross.txt.
use crate::aoq4_header::{Aoq4Refusal, Aoq4Result};
// B55: every secret-bearing intermediate (HMAC key block, ipad/opad, inner digest,
// HKDF T blocks, SHA-512 state/buffer/schedule) is wiped by volatile writes.
use cgap_crypto::zeroize::{Zeroize, Zeroizing};

const BLOCK: usize = 128;
const HASH_LEN: usize = 64;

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

/// Incremental SHA-512.
#[derive(Clone)]
pub struct Sha512 {
    h: [u64; 8],
    buf: [u8; BLOCK],
    fill: usize,
    total: u128,
}

/// B55: the state, the buffered block (holds ipad/opad key material inside HMAC)
/// and the byte counters are volatile-wiped when the hasher is dropped.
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

    pub fn finalize(mut self) -> [u8; 64] {
        let bits = self.total * 8;
        let mut pad = [0u8; 2 * BLOCK];
        pad[0] = 0x80;
        let padlen = if self.fill < 112 { 112 - self.fill } else { 240 - self.fill };
        pad[padlen..padlen + 16].copy_from_slice(&bits.to_be_bytes());
        let total = self.total;
        self.update(&pad[..padlen + 16]);
        self.total = total;
        let mut out = [0u8; 64];
        for (i, v) in self.h.iter().enumerate() {
            out[i * 8..i * 8 + 8].copy_from_slice(&v.to_be_bytes());
        }
        out
    }
}

/// One-shot SHA-512.
pub fn sha512(data: &[u8]) -> [u8; 64] {
    let mut s = Sha512::new();
    s.update(data);
    s.finalize()
}

/// HMAC-SHA-512 (RFC 2104) over the concatenation of `parts`.
fn hmac_parts(key: &[u8], parts: &[&[u8]]) -> Zeroizing<[u8; 64]> {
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
pub fn hmac_sha512(key: &[u8], msg: &[u8]) -> [u8; 64] {
    *hmac_parts(key, &[msg])
}

/// HKDF-Extract: PRK = HMAC(salt, IKM); empty salt means HashLen zero bytes.
/// The returned array is the caller's to wipe; prefer `hkdf_extract_sha512_z`.
pub fn hkdf_extract_sha512(salt: &[u8], ikm: &[u8]) -> [u8; 64] {
    *hkdf_extract_sha512_z(salt, ikm)
}

/// HKDF-Extract returning the PRK wrapped so it is wiped on drop.
pub fn hkdf_extract_sha512_z(salt: &[u8], ikm: &[u8]) -> Zeroizing<[u8; 64]> {
    if salt.is_empty() {
        hmac_parts(&[0u8; HASH_LEN], &[ikm])
    } else {
        hmac_parts(salt, &[ikm])
    }
}

/// HKDF-Expand; out.len() > 255*64 refuses with E586.
pub fn hkdf_expand_sha512(prk: &[u8; 64], info: &[u8], out: &mut [u8]) -> Aoq4Result<()> {
    if out.len() > 255 * HASH_LEN {
        return Err(Aoq4Refusal::BudgetOrCapacityOverflow);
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
