//! V2611-1058 length/alignment guard court. Real FFI exports, hostile
//! lengths (`usize::MAX`) and dangling / misaligned non-null pointers: each
//! guard must refuse with its exact typed code BEFORE any slice formation
//! (the crate is panic=abort, so a missing guard aborts the process rather
//! than failing an assert). Anti-vacuity: deleting a guard makes that test
//! abort in `slice::from_raw_parts` debug precondition checks.
//!
//! Not reachable on 64-bit: the `len_ok::<i32>(lane_count)` arm of
//! `cgap_commit_parquet` (the earlier `> u32::MAX` shape gate refuses first).

use cgap_ffi::aoq::status_maps::AOQ_STATUS_INCOMPLETE_FRAME;
use cgap_ffi::aoq_session::{
    cgap_aoq_last_error, cgap_aoq_session_emit_verified, cgap_aoq_session_new,
    cgap_aoq_session_step,
};
use cgap_ffi::import_arrow::{cgap_import_arrow, cgap_read_arrow_ipc, status};
use cgap_ffi::sovereign::{
    cgap_admit_frame, cgap_commit_parquet, cgap_eval_bn3, cgap_verify_p28, CgapFrameView,
    CGAP_ERR_INVALID_MAGIC, CGAP_ERR_OABI_MISMATCH, CGAP_ERR_P28_SPOLIATION,
    CGAP_ERR_SHACL_VIOLATION,
};
use cgap_ffi::stats::{cgap_stats_snapshot, CgasStatsBlock};
use core::ptr::NonNull;

fn dangling<T>() -> *mut T {
    NonNull::<T>::dangling().as_ptr()
}

/// Non-null, never 8-aligned address.
fn misaligned<T>() -> *mut T {
    1usize as *mut T
}

fn import(buffer_lens: *const u64, n_buffers: usize, out: *mut u8, out_cap: usize) -> i32 {
    let digest = [0u8; 32];
    let mut out_len = 0usize;
    // SAFETY: guards under test refuse before array/schema/lens are read.
    unsafe {
        cgap_import_arrow(
            dangling(),
            dangling(),
            digest.as_ptr(),
            buffer_lens,
            n_buffers,
            64,
            0,
            out,
            out_cap,
            &mut out_len,
        )
    }
}

#[test]
fn import_arrow_n_buffers_too_large_is_bad_buffer_count() {
    assert_eq!(
        import(dangling(), usize::MAX, core::ptr::null_mut(), 0),
        status::BAD_BUFFER_COUNT
    );
}

#[test]
fn import_arrow_misaligned_buffer_lens_is_bad_buffer_count() {
    assert_eq!(
        import(misaligned(), 0, core::ptr::null_mut(), 0),
        status::BAD_BUFFER_COUNT
    );
}

#[test]
fn import_arrow_out_cap_too_large_is_null_buffer() {
    assert_eq!(
        import(dangling(), 0, dangling(), usize::MAX),
        status::NULL_BUFFER
    );
}

#[test]
fn read_arrow_ipc_window_len_too_large_is_truncated() {
    let mut body_len = 0usize;
    // SAFETY: guard refuses before the window slice is formed.
    let rc = unsafe {
        cgap_read_arrow_ipc(
            dangling::<u8>(),
            usize::MAX,
            core::ptr::null(),
            core::ptr::null_mut(),
            0,
            &mut body_len,
        )
    };
    assert_eq!(rc, status::TRUNCATED);
}

#[test]
fn read_arrow_ipc_body_cap_too_large_is_null_buffer() {
    let window = [0u8; 1];
    let mut body_len = 0usize;
    // SAFETY: guard refuses before the sink slice is formed.
    let rc = unsafe {
        cgap_read_arrow_ipc(
            window.as_ptr(),
            window.len(),
            core::ptr::null(),
            dangling::<u8>(),
            usize::MAX,
            &mut body_len,
        )
    };
    assert_eq!(rc, status::NULL_BUFFER);
}

#[test]
fn verify_p28_wrong_length_is_spoliation() {
    // SAFETY: length gate refuses before slice formation.
    unsafe {
        assert_eq!(
            cgap_verify_p28(dangling::<u8>(), usize::MAX, core::ptr::null_mut()),
            CGAP_ERR_P28_SPOLIATION
        );
        assert_eq!(
            cgap_verify_p28(dangling::<u8>(), 79, core::ptr::null_mut()),
            CGAP_ERR_P28_SPOLIATION
        );
    }
}

#[test]
fn admit_frame_len_too_large_is_invalid_magic() {
    // SAFETY: guard refuses before slice formation.
    let rc = unsafe { cgap_admit_frame(dangling::<u8>(), usize::MAX, core::ptr::null_mut()) };
    assert_eq!(rc, CGAP_ERR_INVALID_MAGIC);
}

fn view(payload_len: usize) -> CgapFrameView {
    CgapFrameView {
        payload: dangling::<u8>(),
        payload_len,
        schema_id: 0,
        rule_count: 0,
    }
}

#[allow(clippy::too_many_arguments)]
fn eval(v: *const CgapFrameView, bn3_len: usize, out_lanes: *mut i32, lanes_cap: usize) -> u32 {
    let mut count = 0usize;
    // SAFETY: every case under test is refused by a guard before any
    // pointer other than a properly aligned view is dereferenced.
    unsafe {
        cgap_eval_bn3(
            v,
            dangling::<u8>(),
            bn3_len,
            out_lanes,
            lanes_cap,
            &mut count,
        )
    }
}

#[test]
fn eval_bn3_misaligned_view_is_shacl() {
    assert_eq!(
        eval(misaligned(), 0, dangling(), 0),
        CGAP_ERR_SHACL_VIOLATION
    );
}

#[test]
fn eval_bn3_payload_len_too_large_is_shacl() {
    let v = view(usize::MAX);
    assert_eq!(eval(&v, 0, dangling(), 0), CGAP_ERR_SHACL_VIOLATION);
}

#[test]
fn eval_bn3_bn3_len_too_large_is_oabi_mismatch() {
    let v = view(0);
    assert_eq!(eval(&v, usize::MAX, dangling(), 0), CGAP_ERR_OABI_MISMATCH);
}

#[test]
fn eval_bn3_null_out_lanes_with_cap_is_shacl() {
    let v = view(0);
    assert_eq!(
        eval(&v, 0, core::ptr::null_mut(), 4),
        CGAP_ERR_SHACL_VIOLATION
    );
}

#[test]
fn eval_bn3_misaligned_out_lanes_is_shacl() {
    let v = view(0);
    assert_eq!(eval(&v, 0, misaligned(), 4), CGAP_ERR_SHACL_VIOLATION);
}

#[test]
fn eval_bn3_lanes_cap_too_large_is_shacl() {
    let v = view(0);
    assert_eq!(
        eval(&v, 0, dangling(), usize::MAX),
        CGAP_ERR_SHACL_VIOLATION
    );
}

#[test]
fn commit_parquet_misaligned_lanes_is_shacl() {
    // SAFETY: guard refuses before lanes/path are dereferenced.
    let rc = unsafe { cgap_commit_parquet(misaligned::<i32>(), 4, dangling()) };
    assert_eq!(rc, CGAP_ERR_SHACL_VIOLATION);
}

#[test]
fn stats_snapshot_misaligned_out_is_shacl() {
    // SAFETY: guard refuses before the write.
    let rc = unsafe { cgap_stats_snapshot(misaligned::<CgasStatsBlock>()) };
    assert_eq!(rc, CGAP_ERR_SHACL_VIOLATION);
}

#[test]
fn aoq_step_frame_len_too_large_is_incomplete_frame() {
    let h = cgap_aoq_session_new(1, 1, 0);
    // SAFETY: guard refuses before slice formation.
    let w = unsafe { cgap_aoq_session_step(h, dangling::<u8>(), usize::MAX) };
    assert_eq!(w, AOQ_STATUS_INCOMPLETE_FRAME);
    assert_eq!(cgap_aoq_last_error(), AOQ_STATUS_INCOMPLETE_FRAME);
}

fn emit(body_len: usize, out_cap: usize, out_len: *mut usize) -> u32 {
    let h = cgap_aoq_session_new(1, 1, 0);
    // SAFETY: guards refuse before any slice is formed.
    unsafe {
        cgap_aoq_session_emit_verified(h, 0, dangling(), body_len, dangling(), out_cap, out_len)
    }
}

#[test]
fn aoq_emit_body_len_too_large_is_incomplete_frame() {
    let mut n = 0usize;
    assert_eq!(emit(usize::MAX, 0, &mut n), AOQ_STATUS_INCOMPLETE_FRAME);
    assert_eq!(cgap_aoq_last_error(), AOQ_STATUS_INCOMPLETE_FRAME);
}

#[test]
fn aoq_emit_out_cap_too_large_is_incomplete_frame() {
    let mut n = 0usize;
    assert_eq!(emit(0, usize::MAX, &mut n), AOQ_STATUS_INCOMPLETE_FRAME);
    assert_eq!(cgap_aoq_last_error(), AOQ_STATUS_INCOMPLETE_FRAME);
}

#[test]
fn aoq_emit_misaligned_out_len_is_incomplete_frame() {
    assert_eq!(emit(0, 0, misaligned()), AOQ_STATUS_INCOMPLETE_FRAME);
    assert_eq!(cgap_aoq_last_error(), AOQ_STATUS_INCOMPLETE_FRAME);
}
