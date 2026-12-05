//! Indirect jump-table codec and framing dispatch.
//!
//! Replaces branch-predictor-stalling match/switch statements over variable-type
//! byte tokens with array-indexed function pointer tables compiling to single
//! indirect jumps (`br x8` on arm64 / `jmpq` on x86_64).

pub type KernelDecodeFn = unsafe fn(src: *const u64, src_len: usize, out: *mut u64, out_len: usize);

/// W209 gate (private copies of cgap-ffi `len_ok`/`aligned`; no dependency
/// edge): non-null, aligned, `len * 8 <= isize::MAX` for both extents, and the
/// `out` byte range disjoint from the `src` byte range.
#[inline]
fn args_ok(src: *const u64, src_len: usize, out: *mut u64, out_len: usize) -> bool {
    let max = (isize::MAX as usize) / core::mem::size_of::<u64>();
    let (s0, o0) = (src as usize, out as usize);
    let (s1, o1) = (
        s0.saturating_add(src_len.saturating_mul(8)),
        o0.saturating_add(out_len.saturating_mul(8)),
    );
    // An empty `src` is lawful (kernels zero-fill reads past src.len()); the
    // src pointer is then never dereferenced, so only `out` is validated and
    // overlap is vacuous. An empty `out` is a no-op.
    out_len > 0
        && !out.is_null()
        && src_len <= max
        && out_len <= max
        && o0 % core::mem::align_of::<u64>() == 0
        && (src_len == 0
            || (!src.is_null() && s0 % core::mem::align_of::<u64>() == 0 && !(o0 < s1 && s0 < o1)))
}

/// Shared body: validate, build slices (`&[]` for an empty src, never
/// `from_raw_parts(null)`), run `kernel`.
///
/// # Safety
/// Pointers must satisfy the `args_ok` contract when it returns true; the
/// function itself refuses everything else.
#[inline]
unsafe fn run_kernel(
    kernel: fn(&[u64], &mut [u64]),
    src: *const u64,
    src_len: usize,
    out: *mut u64,
    out_len: usize,
) {
    if args_ok(src, src_len, out, out_len) {
        // SAFETY: args_ok enforced non-null/aligned/bounded out, and for a
        // non-empty src: non-null, aligned, bounded, disjoint from out.
        let out_slice = unsafe { core::slice::from_raw_parts_mut(out, out_len) };
        if src_len == 0 {
            kernel(&[], out_slice);
        } else {
            let slice = unsafe { core::slice::from_raw_parts(src, src_len) };
            kernel(slice, out_slice);
        }
    }
}

unsafe fn decode_rle_width1(src: *const u64, src_len: usize, out: *mut u64, out_len: usize) {
    unsafe { run_kernel(crate::unpack::unpack_1bit, src, src_len, out, out_len) }
}

unsafe fn decode_rle_width2(src: *const u64, src_len: usize, out: *mut u64, out_len: usize) {
    unsafe { run_kernel(crate::unpack::unpack_2bit, src, src_len, out, out_len) }
}

unsafe fn decode_rle_width4(src: *const u64, src_len: usize, out: *mut u64, out_len: usize) {
    unsafe { run_kernel(crate::unpack::unpack_4bit, src, src_len, out, out_len) }
}

unsafe fn decode_rle_width8(src: *const u64, src_len: usize, out: *mut u64, out_len: usize) {
    unsafe { run_kernel(crate::unpack::unpack_8bit, src, src_len, out, out_len) }
}

unsafe fn decode_invalid(_src: *const u64, _src_len: usize, _out: *mut u64, _out_len: usize) {
    // Fail-closed no-op trap
}

/// Function jump-table aligned to hardware cache line
#[repr(C, align(64))]
pub struct DispatchTable {
    pub targets: [KernelDecodeFn; 16],
}

pub static KERNEL_DISPATCH: DispatchTable = DispatchTable {
    targets: [
        decode_invalid,    // 0x0
        decode_rle_width1, // 0x1: width 1 bit
        decode_rle_width2, // 0x2: width 2 bits
        decode_invalid,
        decode_rle_width4, // 0x4: width 4 bits
        decode_invalid,
        decode_invalid,
        decode_invalid,
        decode_rle_width8, // 0x8: width 8 bits
        decode_invalid,
        decode_invalid,
        decode_invalid,
        decode_invalid,
        decode_invalid,
        decode_invalid,
        decode_invalid,
    ],
};

/// Branchless dispatch: replaces match blocks with indirect indexed call
#[inline(always)]
pub fn dispatch_decode(type_token: u8, src: &[u64], out: &mut [u64]) {
    let index = (type_token & 0x0F) as usize;
    unsafe {
        let func = KERNEL_DISPATCH.targets[index];
        func(src.as_ptr(), src.len(), out.as_mut_ptr(), out.len());
    }
}
