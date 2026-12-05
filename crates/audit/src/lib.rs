//! cgap-audit: forces every audited kernel into a cdylib artifact.
//!
//! Each export wraps one kernel; the linker cannot elide what is exported,
//! so the branch audit inspects the REAL compiled kernel machine code.
//!
//! W209: every pointer-taking export refuses (neutral return: no write, `0`)
//! null, misaligned, over-`isize::MAX` extents, and `out` ranges overlapping
//! an input range. Helpers in `guard` are copies of cgap-ffi's `len_ok` /
//! `aligned` (no dependency edge onto cgap-ffi).

pub mod alloc_counter;

use cgap_arrow::bitmap;
use cgap_arrow::silicon;
use cgap_arrow::views::is_inline;
use cgap_parquet::unpack;

mod guard {
    /// Byte-extent bound: `len * size_of::<T>() <= isize::MAX`.
    #[inline]
    pub fn len_ok<T>(len: usize) -> bool {
        len <= (isize::MAX as usize) / core::mem::size_of::<T>().max(1)
    }

    #[inline]
    pub fn aligned<T>(p: *const T) -> bool {
        (p as usize) % core::mem::align_of::<T>() == 0
    }

    /// Non-null, aligned, bounded extent of `len` elements.
    #[inline]
    pub fn region_ok<T>(p: *const T, len: usize) -> bool {
        !p.is_null() && aligned(p) && len_ok::<T>(len)
    }

    /// Half-open byte ranges of `a_len`/`b_len` elements intersect.
    /// Callers have already passed `region_ok`, so the sums cannot wrap.
    #[inline]
    pub fn overlaps<T>(a: *const T, a_len: usize, b: *const T, b_len: usize) -> bool {
        let sz = core::mem::size_of::<T>();
        let (a0, b0) = (a as usize, b as usize);
        let (a1, b1) = (a0.saturating_add(a_len * sz), b0.saturating_add(b_len * sz));
        a0 < b1 && b0 < a1
    }
}

/// Shared gate for `(valid, pred, out, n)` exports.
fn mask_args_ok(valid: *const u64, pred: *const u64, out: *mut u64, n: usize) -> bool {
    guard::region_ok(valid, n)
        && guard::region_ok(pred, n)
        && guard::region_ok(out as *const u64, n)
        && !guard::overlaps(out as *const u64, n, valid, n)
        && !guard::overlaps(out as *const u64, n, pred, n)
}

/// Shared gate for `(src, out, n)` unpack exports reading `src_words` words.
fn unpack_args_ok(src: *const u64, src_words: usize, out: *mut u64, n: usize) -> bool {
    guard::region_ok(src, src_words)
        && guard::region_ok(out as *const u64, n)
        && !guard::overlaps(out as *const u64, n, src, src_words)
}

/// # Safety
/// n must bound the readable words at each pointer. Null, misaligned,
/// oversize, or `out`-aliasing arguments are refused as a no-op.
#[no_mangle]
pub unsafe extern "C" fn audit_mask_words(
    valid: *const u64,
    pred: *const u64,
    out: *mut u64,
    n: usize,
) {
    if !mask_args_ok(valid, pred, out, n) {
        return;
    }
    // SAFETY: mask_args_ok enforced non-null, aligned, n*8 <= isize::MAX, and
    // out disjoint from valid and pred; caller guarantees n readable words.
    let (v, p, o) = unsafe {
        (
            core::slice::from_raw_parts(valid, n),
            core::slice::from_raw_parts(pred, n),
            core::slice::from_raw_parts_mut(out, n),
        )
    };
    bitmap::mask_words(v, p, o);
}

/// NEON silicon kernel export: `out[i] = valid[i] & pred[i]` through
/// `cgap_arrow::silicon::mask_words_neon`. On aarch64 this dispatches to the
/// 4-word-stride NEON kernel (branch-free inner body; loop control and the
/// scalar tail carry the extent's conditionals — see the disclosure on
/// `mask_words_neon` in crates/cgap-arrow/src/silicon.rs, audited by the
/// extent-scoped rule in scripts/branch_audit.py). On other targets the same
/// export dispatches to the portable SWAR kernel with the identical output
/// contract, so the audit surface exists on every host.
///
/// # Safety
/// n must bound the readable words at each pointer. Null, misaligned,
/// oversize, or `out`-aliasing arguments are refused as a no-op.
#[no_mangle]
pub unsafe extern "C" fn audit_mask_words_neon(
    valid: *const u64,
    pred: *const u64,
    out: *mut u64,
    n: usize,
) {
    if !mask_args_ok(valid, pred, out, n) {
        return;
    }
    // SAFETY: mask_args_ok enforced non-null, aligned, n*8 <= isize::MAX, and
    // out disjoint from valid and pred; caller guarantees n readable words.
    let (v, p, o) = unsafe {
        (
            core::slice::from_raw_parts(valid, n),
            core::slice::from_raw_parts(pred, n),
            core::slice::from_raw_parts_mut(out, n),
        )
    };
    silicon::mask_words_neon(v, p, o);
}

/// # Safety
/// n must bound the readable words at each pointer. Refused arguments
/// (null, misaligned, oversize) return 0.
#[no_mangle]
pub unsafe extern "C" fn audit_count_valid(valid: *const u64, pred: *const u64, n: usize) -> u64 {
    if !(guard::region_ok(valid, n) && guard::region_ok(pred, n)) {
        return 0;
    }
    // SAFETY: both regions non-null, aligned, n*8 <= isize::MAX (read-only,
    // aliasing between inputs is permitted).
    unsafe {
        bitmap::count_valid(
            core::slice::from_raw_parts(valid, n),
            core::slice::from_raw_parts(pred, n),
        )
    }
}

/// # Safety
/// i/8+1 must bound the readable bytes. Null or oversize returns 0.
#[no_mangle]
pub unsafe extern "C" fn audit_get_bit(bits: *const u8, i: usize) -> u8 {
    let len = (i / 8).saturating_add(1);
    if !guard::region_ok(bits, len) {
        return 0;
    }
    // SAFETY: non-null, u8 alignment, len <= isize::MAX enforced above.
    unsafe { bitmap::get_bit(core::slice::from_raw_parts(bits, len), i) }
}

/// # Safety
/// i/8+1 must bound the writable bytes. Null or oversize is a no-op.
#[no_mangle]
pub unsafe extern "C" fn audit_set_bit(bits: *mut u8, i: usize) {
    let len = (i / 8).saturating_add(1);
    if !guard::region_ok(bits as *const u8, len) {
        return;
    }
    // SAFETY: non-null, u8 alignment, len <= isize::MAX enforced above.
    unsafe { bitmap::set_bit(core::slice::from_raw_parts_mut(bits, len), i) }
}

/// # Safety
/// `src` must be readable for `n.div_ceil(64)` u64 words (1 bit per value) and
/// `out` writable for `n` u64s. The kernel zero-fills reads past `src.len()`.
/// Null, misaligned, oversize, or overlapping arguments are a no-op.
#[no_mangle]
pub unsafe extern "C" fn audit_unpack_1bit(src: *const u64, out: *mut u64, n: usize) {
    let w = n.div_ceil(64);
    if !unpack_args_ok(src, w, out, n) {
        return;
    }
    // SAFETY: unpack_args_ok enforced non-null, aligned, bounded, disjoint.
    unsafe {
        unpack::unpack_1bit(
            core::slice::from_raw_parts(src, w),
            core::slice::from_raw_parts_mut(out, n),
        )
    }
}

/// # Safety
/// `src` must be readable for `n.div_ceil(32)` u64 words (2 bits per value) and
/// `out` writable for `n` u64s. The kernel zero-fills reads past `src.len()`.
/// Null, misaligned, oversize, or overlapping arguments are a no-op.
#[no_mangle]
pub unsafe extern "C" fn audit_unpack_2bit(src: *const u64, out: *mut u64, n: usize) {
    let w = n.div_ceil(32);
    if !unpack_args_ok(src, w, out, n) {
        return;
    }
    // SAFETY: unpack_args_ok enforced non-null, aligned, bounded, disjoint.
    unsafe {
        unpack::unpack_2bit(
            core::slice::from_raw_parts(src, w),
            core::slice::from_raw_parts_mut(out, n),
        )
    }
}

/// # Safety
/// `src` must be readable for `n.div_ceil(16)` u64 words (4 bits per value) and
/// `out` writable for `n` u64s. The kernel zero-fills reads past `src.len()`.
/// Null, misaligned, oversize, or overlapping arguments are a no-op.
#[no_mangle]
pub unsafe extern "C" fn audit_unpack_4bit(src: *const u64, out: *mut u64, n: usize) {
    let w = n.div_ceil(16);
    if !unpack_args_ok(src, w, out, n) {
        return;
    }
    // SAFETY: unpack_args_ok enforced non-null, aligned, bounded, disjoint.
    unsafe {
        unpack::unpack_4bit(
            core::slice::from_raw_parts(src, w),
            core::slice::from_raw_parts_mut(out, n),
        )
    }
}

/// # Safety
/// `src` must be readable for `n.div_ceil(8)` u64 words (8 bits per value) and
/// `out` writable for `n` u64s. The kernel zero-fills reads past `src.len()`.
/// Null, misaligned, oversize, or overlapping arguments are a no-op.
#[no_mangle]
pub unsafe extern "C" fn audit_unpack_8bit(src: *const u64, out: *mut u64, n: usize) {
    let w = n.div_ceil(8);
    if !unpack_args_ok(src, w, out, n) {
        return;
    }
    // SAFETY: unpack_args_ok enforced non-null, aligned, bounded, disjoint.
    unsafe {
        unpack::unpack_8bit(
            core::slice::from_raw_parts(src, w),
            core::slice::from_raw_parts_mut(out, n),
        )
    }
}

/// Pure by-value export of `is_inline`: returns 1 iff `len < 13`, else 0.
/// No pointers are dereferenced, so the function is safe.
#[no_mangle]
pub extern "C" fn audit_is_inline(len: u32) -> u64 {
    is_inline(len)
}

/// Whole-bitmap validity scan kernel export (`Bitmap::is_all_valid`).
///
/// The pointer is opaque: the audit cdylib never constructs a `Bitmap`, it
/// only forces the kernel into the artifact so scripts/branch_audit.py can
/// inspect the REAL compiled machine code. (Audit-vacuity receipt 2026-10-29:
/// this kernel previously had no audit-crate caller and was GC'd out of the
/// audit dylib entirely — unaudited and unnamed. The wrapper closes that.)
///
/// # Safety
/// bm must point to a valid Bitmap.
#[no_mangle]
pub unsafe extern "C" fn audit_is_all_valid(bm: *const bitmap::Bitmap) -> u64 {
    unsafe { u64::from((*bm).is_all_valid()) }
}

/// Popcount kernel export (`bitmap::count_one_bits`). Opaque-pointer export
/// for the same reason as `audit_is_all_valid` — see that receipt.
///
/// # Safety
/// bm must point to a valid Bitmap.
#[no_mangle]
pub unsafe extern "C" fn audit_count_one_bits(bm: *const bitmap::Bitmap) -> u64 {
    unsafe { bitmap::count_one_bits(&*bm) }
}

// v26.11.1 moonshot lanes (coordinator-scaffolded, additive only):
pub mod ocel2_slab;
pub mod powl;
