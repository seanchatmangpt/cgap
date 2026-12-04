//! cgap-ffi: C-ABI membrane (cdylib) for Gate 3 wire-parity.
//!
//! Exports a primitive i32 batch as raw ArrowArray/ArrowSchema pointers that
//! a foreign consumer (PyArrow, DuckDB, Polars) imports via the C Data
//! Interface. Wire parity is proven by `scripts/gate3_cdata.py` importing
//! through pyarrow's `_import_from_c`.
//!
//! no_std gate (lane doc §5 placement law, enacted): a `target_os = "none"`
//! build (the XIP rv32imc staticlib) has no `std`, so the crate root is
//! `no_std` EXACTLY there — host cdylib/test builds keep the implicit std
//! prelude (Box/Vec in the slot exports and courts compile unchanged). The
//! heap-dependent slot surface below is cfg'd out on none-targets, so the
//! staticlib needs no allocator at all. The digest path is host-surface too:
//! `cgap-arrow` gates its `c_abi` module (the `ArrowArray` type) out on
//! none-targets, so `cgap_digest_of` compiles out with it — the XIP surface
//! is the sovereign ABI freeze + panic handler (A19 finish lane, 2026-11-01).

#![cfg_attr(target_os = "none", no_std)]

#[cfg(not(target_os = "none"))]
use cgap_arrow::c_abi::{export, ArrowArray, ArrowSchema};
#[cfg(not(target_os = "none"))]
use cgap_arrow::primitive::PrimitiveBuilder;
use core::sync::atomic::{AtomicPtr, Ordering};

/// Live export slots read by the foreign importer.
///
/// XIP placement law (lane doc §5): the frozen slot exports are HOST-surface
/// only — an XIP (`target_os = "none"`) build must NOT require a heap, so the
/// heap slots and every symbol touching them are compiled out there
/// and the allocator drops out of the SRAM budget entirely. `cgap_digest_of`
/// / `fold_word` stay (the digest path is in the §5 flash budget).
#[cfg(not(target_os = "none"))]
static ARRAY_SLOT: AtomicPtr<ArrowArray> = AtomicPtr::new(core::ptr::null_mut());
#[cfg(not(target_os = "none"))]
static SCHEMA_SLOT: AtomicPtr<ArrowSchema> = AtomicPtr::new(core::ptr::null_mut());
#[cfg(not(target_os = "none"))]
static SLOT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[cfg(not(target_os = "none"))]
static ROWS: core::sync::atomic::AtomicI64 = core::sync::atomic::AtomicI64::new(0);

/// # Safety
/// Returns the live ArrowArray pointer; the CALLER (importer) takes release
/// ownership per the C Data Interface contract.
#[no_mangle]
#[cfg(not(target_os = "none"))]
pub unsafe extern "C" fn cgap_i32_batch(n: i64, null_every: i64) -> *mut ArrowArray {
    let mut b = PrimitiveBuilder::<i32>::new();
    let mut i = 0;
    while i < n {
        if null_every > 0 && i % null_every == null_every - 1 {
            b.push(None);
        } else {
            b.push(Some(i as i32));
        }
        i += 1;
    }
    let (array, schema) = export(b.finish(), c"i".as_ptr());
    // Serialize slot replacement: publish both slots and return OUR pointer
    // (never a reload another thread may have overwritten), then retire the
    // previous batch so each call no longer leaks one array + one schema.
    // A previous batch is INVALIDATED by the next call: its release callback
    // runs if still armed (an importer that moved it left it disarmed) and
    // the shells are freed.
    let _guard = SLOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let new_array = Box::into_raw(Box::new(array));
    let new_schema = Box::into_raw(Box::new(schema));
    ROWS.store(n, Ordering::Relaxed);
    let old_array = ARRAY_SLOT.swap(new_array, Ordering::AcqRel);
    let old_schema = SCHEMA_SLOT.swap(new_schema, Ordering::AcqRel);
    // SAFETY: old pointers came from Box::into_raw above (or are null) and
    // were swapped out under SLOT_LOCK, so no other call can free them.
    unsafe {
        if !old_array.is_null() {
            if let Some(release) = (*old_array).release {
                release(old_array);
            }
            drop(Box::from_raw(old_array));
        }
        if !old_schema.is_null() {
            if let Some(release) = (*old_schema).release {
                release(old_schema);
            }
            drop(Box::from_raw(old_schema));
        }
    }
    new_array
}

/// Address of the exported schema slot.
#[no_mangle]
#[cfg(not(target_os = "none"))]
pub extern "C" fn cgap_schema_addr() -> usize {
    SCHEMA_SLOT.load(Ordering::Relaxed) as usize
}

/// Address of the exported array slot.
#[no_mangle]
#[cfg(not(target_os = "none"))]
pub extern "C" fn cgap_array_addr() -> usize {
    ARRAY_SLOT.load(Ordering::Relaxed) as usize
}

/// Length of the last exported batch.
#[no_mangle]
#[cfg(not(target_os = "none"))]
pub extern "C" fn cgap_batch_rows() -> i64 {
    ROWS.load(Ordering::Relaxed)
}

/// cgap version string pointer (NUL-terminated).
#[no_mangle]
#[cfg(not(target_os = "none"))]
pub extern "C" fn cgap_version() -> *const core::ffi::c_char {
    // Rust &str is NOT NUL-terminated; serve the generated C form
    // (drift-guarded: version_cstr_parity asserts the prefix equals VERSION).
    cgap_arrow::VERSION_C.as_ptr() as *const core::ffi::c_char
}

/// V2611-1058 length guard: `len` elements of `T` fit in `isize::MAX` bytes
/// (the `slice::from_raw_parts` size precondition).
#[inline]
#[allow(dead_code)]
pub(crate) fn len_ok<T>(len: usize) -> bool {
    len <= (isize::MAX as usize) / core::mem::size_of::<T>().max(1)
}

/// V2611-1058 alignment guard: `p` satisfies `align_of::<T>()`.
#[inline]
#[allow(dead_code)]
pub(crate) fn aligned<T>(p: *const T) -> bool {
    (p as usize) % core::mem::align_of::<T>() == 0
}

/// Rotate-xor fold word step. MUST stay byte-for-byte identical to the
/// private `fold_word` in `cgap_arrow::digest` — drift is caught by the
/// `digest_ffi::ffi_fold_parity_matches_digest_of` test, not by review.
#[inline]
fn fold_word(acc: u64, w: u64) -> u64 {
    acc.rotate_left(1) ^ w
}

/// Mutation-detection digest of the live exported array at `array_addr`
/// (the address [`cgap_array_addr`] serves).
///
/// Reads the C Data Interface struct at that address (length, offset,
/// n_buffers, buffers) and folds the physical buffers exactly as
/// `cgap_arrow::digest::digest_of` folds a `Primitive<i32>`:
///
/// 1. value lanes — i32 lanes paired low-half/high-half into one u64 word
///    each, folded in order; an odd tail lane zero-extends into the low
///    half;
/// 2. validity words — when the validity buffer is present (not NULL),
///    each 8-byte word starting at buffer offset `w*8`, reading only the
///    `ceil(length/8)` bitmap bytes and zero-filling the tail word beyond
///    them (byte-for-byte `Bitmap::word`). An all-valid batch carries no
///    validity buffer (Arrow law) and folds no validity words.
///
/// Assumptions (loudly asserted, not silent): the array is an cgap-exported
/// primitive i32 batch (`n_buffers == 2`, value lanes at `buffers[1]`,
/// validity at `buffers[0]`). A null `array_addr` or a foreign layout
/// returns the refusal sentinel — the digest is only defined for the export this crate produces.
///
/// Digest law (pinned by tests on both sides of the membrane): empty array
/// folds to `0`; null slots are stored zero at build time, so the digest is
/// a deterministic function of the physical buffers.
///
/// THIS IS NOT A CRYPTOGRAPHIC HASH — rotate-xor, no avalanche, no keying,
/// no collision resistance. Its only claim is ACCIDENTAL-mutation detection;
/// see `docs/CONTENT_ADDRESSING.md` for the claim boundary and the
/// tree-hash upgrade path.
///
/// Refusal sentinel (V2611-555): a null/misaligned address or a malformed
/// header (negative length, `n_buffers != 2`, null values buffer) returns
/// [`DIGEST_REFUSED`] (`u64::MAX`) instead of panicking across the FFI
/// boundary (the release profile is `panic=abort`, so a panic would abort
/// the host process).
///
/// # Safety
/// `array_addr` must be 0 or the address of a live, cgap-exported
/// ArrowArray whose buffers stay valid for the duration of the call
/// (read-only). Arbitrary addresses are undefined behavior.
#[no_mangle]
#[cfg(not(target_os = "none"))]
pub unsafe extern "C" fn cgap_digest_of(array_addr: usize) -> u64 {
    if array_addr == 0 || !aligned(array_addr as *const ArrowArray) {
        return DIGEST_REFUSED;
    }
    // V2611-4165: the validity-buffer length is KNOWN only for the live
    // ARRAY_SLOT export (builder allocates ceil(length/8) bytes). Any other
    // address carrying a validity buffer must use `cgap_digest_of_len`.
    let known = ARRAY_SLOT.load(Ordering::Relaxed) as usize == array_addr;
    // SAFETY: caller contract above; we only READ through it here.
    unsafe { digest_of_raw(array_addr as *const ArrowArray, known, None) }
}

/// [`cgap_digest_of`] for an array outside the export slot: the caller
/// supplies the byte length of the validity buffer (ignored when the array
/// has no validity buffer). A length below `ceil(length/8)` is refused.
///
/// # Safety
/// As [`cgap_digest_of`]; additionally a non-null validity buffer must
/// hold at least `validity_len` readable bytes.
///
/// Rust-side surface only (no `#[no_mangle]`): the C symbol table is pinned
/// by `oabi_lookup`'s surface-freeze court, which this lane does not own.
#[cfg(not(target_os = "none"))]
pub unsafe fn cgap_digest_of_len(array_addr: usize, validity_len: usize) -> u64 {
    if array_addr == 0 || !aligned(array_addr as *const ArrowArray) {
        return DIGEST_REFUSED;
    }
    // SAFETY: caller contract above; READ only.
    unsafe { digest_of_raw(array_addr as *const ArrowArray, false, Some(validity_len)) }
}

/// Refusal sentinel returned by [`cgap_digest_of`] on a refused input.
pub const DIGEST_REFUSED: u64 = u64::MAX;

/// Raw-buffer fold over a live ArrowArray. Byte-for-byte the
/// `cgap_arrow::digest::digest_of` fold (canon: `crates/cgap-arrow/src/
/// digest.rs`); parity against the canon is test-pinned, since
/// `digest_of` takes a `&Primitive<i32>` and no public constructor exists
/// from raw C Data Interface parts.
///
/// # Safety
/// `array` must point at a live, cgap-exported ArrowArray for the duration
/// of the call (read-only). `slot_known` = the array is the ARRAY_SLOT
/// export (validity length is ceil(length/8) by construction); otherwise a
/// non-null validity buffer needs `supplied_validity_len >= ceil(length/8)`.
#[cfg(not(target_os = "none"))]
unsafe fn digest_of_raw(
    array: *const ArrowArray,
    slot_known: bool,
    supplied_validity_len: Option<usize>,
) -> u64 {
    let length = (*array).length;
    if length < 0 {
        return DIGEST_REFUSED;
    }
    let n_buffers = (*array).n_buffers;
    if n_buffers != 2 {
        return DIGEST_REFUSED;
    }
    let offset = (*array).offset;
    if offset < 0 {
        return DIGEST_REFUSED;
    }
    let n = length as usize;
    let offset = offset as usize;
    let buffers = (*array).buffers;
    if buffers.is_null() || !aligned(buffers) {
        return DIGEST_REFUSED;
    }
    // Lane arithmetic must not overflow the slice-size bound.
    match offset.checked_add(n) {
        Some(end) if len_ok::<i32>(end) => {}
        _ => return DIGEST_REFUSED,
    }

    let mut acc: u64 = 0;

    // 1. Value lanes: i32 lanes paired low/high into u64 words, in order;
    //    odd tail lane zero-extends into the low half. digest.rs indexes
    //    lanes (never re-slices bytes), so this is platform-independent.
    if n > 0 {
        let vals_ptr = *buffers.add(1);
        if vals_ptr.is_null() {
            return DIGEST_REFUSED;
        }
        // V2611-4165: i32 alignment of the lane base, typed refusal not UB.
        let lanes_ptr = vals_ptr.wrapping_add(offset);
        if !aligned(lanes_ptr as *const i32) {
            return DIGEST_REFUSED;
        }
        // SAFETY: live export with `n` i32 lanes at `buffers[1] + offset`
        // (the builder allocates exactly ceil-64-aligned length*T bytes).
        let vals = unsafe { core::slice::from_raw_parts(vals_ptr.add(offset) as *const i32, n) };
        let mut i = 0;
        while i + 1 < n {
            let w = (vals[i] as u32 as u64) | ((vals[i + 1] as u32 as u64) << 32);
            acc = fold_word(acc, w);
            i += 2;
        }
        if i < n {
            acc = fold_word(acc, vals[i] as u32 as u64);
        }
    }

    // 2. Validity words: present buffer only (all-valid folds nothing);
    //    tail word reads only available bytes, zero-fills the rest — the
    //    Bitmap::word law — so builder padding bits never reach the fold.
    let validity_ptr = *buffers.add(0);
    if !validity_ptr.is_null() {
        let bytes_len = n.div_ceil(8); // bitmap_bytes(n_bits), canon: bitmap.rs
        let known_len = if slot_known {
            Some(bytes_len)
        } else {
            supplied_validity_len
        };
        match known_len {
            Some(l) if l >= bytes_len && len_ok::<u8>(l) => {}
            _ => return DIGEST_REFUSED,
        }
        // SAFETY: validity length proven >= ceil(length/8) above (slot
        // export or caller-supplied); live export per the fn contract.
        let bytes = unsafe { core::slice::from_raw_parts(validity_ptr as *const u8, bytes_len) };
        let words = n.div_ceil(64); // bitmap_words(n_bits), canon: bitmap.rs
        let mut w = 0;
        while w < words {
            let off = w * 8;
            let take = bytes_len.saturating_sub(off).min(8);
            let mut buf = [0u8; 8];
            buf[..take].copy_from_slice(&bytes[off..off + take]);
            acc = fold_word(acc, u64::from_ne_bytes(buf));
            w += 1;
        }
    }

    acc
}

#[cfg(test)]
mod version_cstr_parity {
    /// Drift guard: the C-string form must equal VERSION + NUL.
    #[test]
    fn c_form_matches_version() {
        let v = cgap_arrow::VERSION.as_bytes();
        let c = cgap_arrow::VERSION_C;
        assert_eq!(c.len(), v.len() + 1);
        assert_eq!(&c[..v.len()], v);
        assert_eq!(c[v.len()], 0);
    }
}

/// FFI-side digest court (lane HWL6). Canon fold: `cgap_arrow::digest`.
/// Chicago discipline: the collaborators are real — the cdylib export path
/// (`cgap_i32_batch` -> static slots), the raw heap ArrowArray, and raw
/// pointer writes. No fakes.
#[cfg(test)]
mod digest_ffi {
    use cgap_arrow::c_abi::export;
    use cgap_arrow::digest::digest_of;
    use cgap_arrow::primitive::PrimitiveBuilder;

    const FMT_I: *const core::ffi::c_char = c"i".as_ptr();

    /// Heap-export `rows` like the static slots do (Box::leak) and return
    /// the ArrowArray address, mirroring foreign-consumer consumption.
    fn export_i32(rows: &[Option<i32>]) -> usize {
        let mut b = PrimitiveBuilder::<i32>::new();
        for v in rows {
            b.push(*v);
        }
        let (array, _schema) = export(b.finish(), FMT_I);
        Box::into_raw(Box::new(array)) as usize
    }

    /// FFI fold must agree with the canon `digest_of` on identically built
    /// batches — this is the drift guard that makes the raw-buffer fold in
    /// `cgap_digest_of` lawful. Covers: empty, odd tail lane, single
    /// validity word with nulls, multi-word validity, all-valid (no
    /// validity buffer), and 64-row word boundary.
    #[test]
    fn ffi_fold_parity_matches_digest_of() {
        let cases: &[&[Option<i32>]] = &[
            &[],
            &[Some(7)],
            &[Some(1), None, Some(3), Some(i32::MAX)],
            &[Some(-1); 65],
            &[None; 64],
            &[Some(0); 64],
            &(0..130)
                .map(|i| if i % 3 == 2 { None } else { Some(i) })
                .collect::<Vec<_>>(),
        ];
        for rows in cases {
            let canon = {
                let mut b = PrimitiveBuilder::<i32>::new();
                for v in rows.iter() {
                    b.push(*v);
                }
                digest_of(&b.finish())
            };
            let addr = export_i32(rows);
            // SAFETY: addr is a live leaked export built by export_i32.
            let ffi = unsafe { super::cgap_digest_of_len(addr, rows.len().div_ceil(8)) };
            assert_eq!(ffi, canon, "FFI fold diverged from digest_of");
        }
    }

    /// Corruption court over the real export path: digest -> flip ONE value
    /// byte through a raw pointer -> digest MUST differ -> restore the
    /// captured byte -> digest MUST match again.
    #[test]
    fn corruption_court_value_byte_flip_is_detected_and_restored() {
        // SAFETY: cgap_i32_batch is the crate's own export; slots are
        // process-lifetime leaked by design.
        let ptr = unsafe { super::cgap_i32_batch(7, 3) };
        assert!(!ptr.is_null());
        let addr = super::cgap_array_addr();

        // SAFETY: addr is the live export slot served by cgap_array_addr.
        let d1 = unsafe { super::cgap_digest_of(addr) };
        let d1_again = unsafe { super::cgap_digest_of(addr) };
        assert_eq!(d1, d1_again, "digest must be stable across calls");

        // Row 0 (valid, value 0): byte 0 of the values buffer. Capture,
        // flip, digest, restore.
        // SAFETY: buffers[1] is the live values buffer of our own export.
        let values_ptr = unsafe { *(*ptr).buffers.add(1) } as *mut u8;
        let original = unsafe { *values_ptr };
        unsafe { core::ptr::write_volatile(values_ptr, !original) };

        let d2 = unsafe { super::cgap_digest_of(addr) };
        assert_ne!(d2, d1, "single value-byte flip must change the digest");

        unsafe { core::ptr::write_volatile(values_ptr, original) };
        let d3 = unsafe { super::cgap_digest_of(addr) };
        assert_eq!(d3, d1, "restored buffer must fold to the original digest");
    }

    /// Digest law across the membrane: empty export folds to 0; a validity
    /// state change with identical value bytes changes the digest (validity
    /// words are load-bearing through the FFI fold too).
    #[test]
    fn empty_folds_to_zero_and_validity_is_load_bearing() {
        let empty = export_i32(&[]);
        // SAFETY: live leaked exports built by export_i32.
        assert_eq!(
            unsafe { super::cgap_digest_of_len(empty, 0) },
            0,
            "empty -> 0"
        );

        // Same value bytes (zeros), differing only in validity state:
        // 64 valid-zero rows vs 63 valid + 1 null-zero row. The null-bearing
        // batch folds one validity word; the all-valid batch folds none.
        let all_valid = export_i32(&[Some(0); 64]);
        let with_null = export_i32(
            &(0..64)
                .map(|i| if i == 63 { None } else { Some(0) })
                .collect::<Vec<_>>(),
        );
        let (dv, dn) = unsafe {
            (
                super::cgap_digest_of_len(all_valid, 8),
                super::cgap_digest_of_len(with_null, 8),
            )
        };
        assert_ne!(dv, dn, "validity state must be load-bearing in the digest");

        // V2611-555 refusals: null and misaligned addresses are typed, not UB/abort.
        // SAFETY: both addresses are refused before any dereference.
        unsafe {
            assert_eq!(super::cgap_digest_of(0), super::DIGEST_REFUSED);
            assert_eq!(super::cgap_digest_of(1), super::DIGEST_REFUSED);
        }
    }
}

// v26.11.1 moonshot lanes (coordinator-scaffolded, additive only):
pub mod sovereign;

/// Lane p2-receipts — ring-commit receipt chaining witness
/// (per-transition BLAKE3 Merkle receipts bound to the P28 license
/// verify; host surface only).
pub mod receipt_chain;

pub mod oabi_lookup; // F2-6 SEAM-OABI: typed UNSUPPORTED(scope) + surface-freeze court (A19 §2)

/// KD-1 strategy (b): the `cgap_import_arrow` C-ABI export — seal/publish
/// half (O-ABI "IPC1" window). Host-gated like the slot exports; the read
/// half is registered in `docs/jira/v26.11.6/kd1-surface-receipt.md`.
#[cfg(not(target_os = "none"))]
pub mod import_arrow;

/// W2-10 (Wave R2 item 10, OABI-PROD-BYTES): the production `.oabi`/`.bn3`
/// flash-rodata tables for the XIP link — real owner bytes as
/// `#[used] #[link_section]` statics, cfg-gated to the none-target
/// (`all(target_os = "none", target_arch = "riscv32")`); courts below in
/// the module (byte identity, production link, budget math).
pub mod xip_tables;

/// RC-05 (FIX-14 A1 / RED-16 A1): typed runtime stats block — the
/// runtime telemetry seam (pull-based C-ABI snapshot, six-row refusal
/// taxonomy counters, quota state, receipt digest).
pub mod stats;

/// PG-A6 step 6 (lane GA-5): generated Aligned Offset Queue (AOQ) FFI
/// surface — a `ggen sync run` projection of the aoq-pack graph
/// (the canonical marketplace aoq-pack, flipped from the GA-5 staged fallback
/// marketplace landing). Do not hand-edit; regenerate via the graph.
pub mod aoq;

/// W2-A (wave-2-membrane-plan §1): host-only C-ABI session surface over
/// `cgap_aoq::session` — handle table, closed-set status words, real
/// ML-KEM host seam. Compiled out on `target_os = "none"` (the XIP
/// staticlib stays allocator-free; the `cgap-aoq`/`cgap-crypto` deps are
/// host-gated in the manifest).
#[cfg(not(target_os = "none"))]
pub mod aoq_session;

/// aoq_bridge (AB-5 / P2-Q1 resolution lane): the host crypto bridge —
/// real ML-KEM-768 `KemSeam` (`BridgeKem`, OS entropy wired at this layer),
/// the AEAD seam surface over `cgap_crypto::aead`, and the OS randomness
/// seam (`OsEntropy`/`os_fill`, fail-closed /dev/urandom). Compiled out on
/// `target_os = "none"` like `aoq_session`; the dep edges
/// `cgap-ffi -> {cgap-aoq, cgap-crypto}` already exist in the manifest (no
/// manifest edit). DISCLOSED: KDF is plain `keyed_digest` over a
/// length-prefixed concat until CG8's `keyed_digest_parts` lands.
#[cfg(not(target_os = "none"))]
pub mod aoq_bridge;

/// PL16 caller-side AoQ event tap (v26.11.3 IMPLEMENTATION lane): an
/// append-only, overwrite-on-full 64-byte-row event ring over accepted
/// `Session::step` transitions. CALLER-SIDE LAW: never wired inside
/// `session.rs`/`step` — the machine stays pure (no mutation on refusal,
/// refusals emit nothing; the caller taps only the `Ok(())` arm). Host-gated
/// like `aoq_session` (depends on the host-gated `cgap-aoq` edge).
#[cfg(not(target_os = "none"))]
pub mod aoq_events;

/// XIP glue (lane doc §5): a `target_os = "none"` staticlib needs a panic
/// handler and no `std`. Host targets use std's handler — this item does not
/// exist there, so host builds are untouched (the slot-surface cfg gates
/// above are the mirror image of this law).
#[cfg(target_os = "none")]
#[panic_handler]
fn cgap_xip_panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
