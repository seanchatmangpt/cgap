//! W276 court (V2611-4165/4166): `cgap_digest_of` refuses instead of UB and
//! the bridge KDF refuses instead of panicking. Real exports, real reads.
//!
//! Anti-vacuity: removing the `slot_known`/`supplied_validity_len` gate in
//! `digest_of_raw` makes `foreign_array_with_validity_needs_length` return a
//! digest for the unproven-length array (assert_eq refusal fails); removing
//! the i32 alignment check makes `misaligned_value_lane_is_refused` read a
//! misaligned `&[i32]` (debug builds abort on the slice precondition).

use cgap_arrow::c_abi::{export, ArrowArray};
use cgap_arrow::primitive::PrimitiveBuilder;
use cgap_ffi::{cgap_digest_of, cgap_digest_of_len, DIGEST_REFUSED};

fn export_i32(rows: &[Option<i32>]) -> *mut ArrowArray {
    let mut b = PrimitiveBuilder::<i32>::new();
    for v in rows {
        b.push(*v);
    }
    let (array, _schema) = export(b.finish(), c"i".as_ptr());
    Box::into_raw(Box::new(array))
}

#[test]
fn foreign_array_with_validity_needs_length() {
    let rows: Vec<Option<i32>> = (0..70)
        .map(|i| if i % 5 == 0 { None } else { Some(i) })
        .collect();
    let a = export_i32(&rows) as usize;
    // SAFETY: live leaked export; refused or length-proven before deref.
    unsafe {
        assert_eq!(
            cgap_digest_of(a),
            DIGEST_REFUSED,
            "unproven validity length"
        );
        assert_eq!(cgap_digest_of_len(a, 1), DIGEST_REFUSED, "len < ceil(70/8)");
        let ok = cgap_digest_of_len(a, 70usize.div_ceil(8));
        assert_ne!(ok, DIGEST_REFUSED);
        assert_ne!(ok, 0);
    }
}

#[test]
fn misaligned_value_lane_is_refused() {
    let p = export_i32(&[Some(1), Some(2), Some(3)]);
    // SAFETY: we own the leaked export; offset 1 makes buffers[1]+1
    // misaligned for i32 while staying inside the allocation.
    let r = unsafe {
        (*p).offset = 1;
        cgap_digest_of_len(p as usize, 1)
    };
    assert_eq!(r, DIGEST_REFUSED);
}

#[test]
fn bridge_kdf_oversize_does_not_panic() {
    let big = [0u8; 4096];
    let r = cgap_ffi::aoq_bridge::bridge_kdf(&[1u8; 32], &[&big]);
    assert_eq!(r, Err(cgap_ffi::aoq_bridge::KdfFault::InputTooLarge));
}
