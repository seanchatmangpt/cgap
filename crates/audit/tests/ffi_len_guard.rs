//! W209: FFI argument guards on the audit exports (null / oversize / overlap).

use cgap_audit::*;

const SENTINEL: u64 = 0xDEAD_BEEF_DEAD_BEEF;

#[test]
fn valid_control_masks_and_counts() {
    let valid = [0b1111u64, u64::MAX];
    let pred = [0b0101u64, 0xFF];
    let mut out = [SENTINEL; 2];
    unsafe { audit_mask_words(valid.as_ptr(), pred.as_ptr(), out.as_mut_ptr(), 2) };
    assert_eq!(out, [0b0101, 0xFF]);
    let c = unsafe { audit_count_valid(valid.as_ptr(), pred.as_ptr(), 2) };
    assert_eq!(c, 2 + 8);
}

#[test]
fn null_refused() {
    let a = [1u64; 2];
    let mut out = [SENTINEL; 2];
    unsafe {
        audit_mask_words(core::ptr::null(), a.as_ptr(), out.as_mut_ptr(), 2);
        audit_mask_words(a.as_ptr(), core::ptr::null(), out.as_mut_ptr(), 2);
        audit_mask_words(a.as_ptr(), a.as_ptr(), core::ptr::null_mut(), 2);
        audit_mask_words_neon(core::ptr::null(), a.as_ptr(), out.as_mut_ptr(), 2);
        audit_unpack_1bit(core::ptr::null(), out.as_mut_ptr(), 2);
        audit_unpack_8bit(a.as_ptr(), core::ptr::null_mut(), 2);
        assert_eq!(audit_count_valid(core::ptr::null(), a.as_ptr(), 2), 0);
        assert_eq!(audit_get_bit(core::ptr::null(), 3), 0);
        audit_set_bit(core::ptr::null_mut(), 3);
    }
    assert_eq!(out, [SENTINEL; 2]);
}

#[test]
fn oversize_refused() {
    let a = [u64::MAX; 2];
    let mut out = [SENTINEL; 2];
    let huge = usize::MAX / 4;
    unsafe {
        audit_mask_words(a.as_ptr(), a.as_ptr(), out.as_mut_ptr(), huge);
        audit_mask_words_neon(a.as_ptr(), a.as_ptr(), out.as_mut_ptr(), usize::MAX);
        audit_unpack_2bit(a.as_ptr(), out.as_mut_ptr(), usize::MAX);
        audit_unpack_4bit(a.as_ptr(), out.as_mut_ptr(), huge);
        assert_eq!(audit_count_valid(a.as_ptr(), a.as_ptr(), huge), 0);
        assert_eq!(audit_get_bit(a.as_ptr() as *const u8, usize::MAX), 0);
    }
    assert_eq!(out, [SENTINEL; 2]);
}

#[test]
fn overlap_refused() {
    let mut buf = [0xFFu64, 0xF0, 0x0F, 0xAA];
    let p = buf.as_mut_ptr();
    unsafe {
        // out == valid
        audit_mask_words(p, p.add(2), p, 2);
        // out partially overlaps pred
        audit_mask_words_neon(p, p.add(1), p.add(1), 2);
        // unpack with out aliasing src
        audit_unpack_1bit(p, p, 2);
    }
    assert_eq!(buf, [0xFF, 0xF0, 0x0F, 0xAA]);
}

#[test]
fn unpack_valid_control() {
    let src = [0b1011u64];
    let mut out = [SENTINEL; 4];
    unsafe { audit_unpack_1bit(src.as_ptr(), out.as_mut_ptr(), 4) };
    assert_eq!(out, [1, 1, 0, 1]);
}

#[test]
fn bit_valid_control() {
    let mut bits = [0u8; 2];
    unsafe {
        audit_set_bit(bits.as_mut_ptr(), 9);
        assert_eq!(audit_get_bit(bits.as_ptr(), 9), 1);
        assert_eq!(audit_get_bit(bits.as_ptr(), 8), 0);
    }
}
