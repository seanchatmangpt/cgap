//! Court: `WireRing::open` refuses a forged capacity-0 segment (typed Err),
//! instead of accepting it and dividing by zero in `ordinal % capacity`.

use wire_shm::{WireError, WireRing, BOOK_LEN};

#[test]
fn open_refuses_capacity_zero_forged_file() {
    let path = std::env::temp_dir().join(format!("wire-shm-cap0-{}.seg", std::process::id()));
    // len == BOOK_LEN, capacity field (bytes 8..12) == 0: passes the old
    // size check (4096 + 0 * SLOT_LEN).
    std::fs::write(&path, vec![0u8; BOOK_LEN]).expect("write forged segment");
    let res = WireRing::open(&path);
    let _ = std::fs::remove_file(&path);
    match res {
        Err(WireError::Io(msg)) => assert!(msg.contains("capacity"), "msg: {msg}"),
        Err(other) => panic!("wrong error variant: {other}"),
        Ok(_) => panic!("capacity-0 segment was accepted"),
    }
}
