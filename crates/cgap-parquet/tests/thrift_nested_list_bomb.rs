//! Nested LIST/MAP depth-bomb courts for `thrift::skip_value`.
//!
//! Before the fix only `skip_struct` incremented depth, so a footer of
//! repeated `0x19` (list of list) bytes recursed until stack overflow.

use cgap_parquet::thrift::{ctype, skip_value, ThriftError};

/// `n` nested single-element lists, innermost list empty.
fn list_bomb(n: usize) -> Vec<u8> {
    let mut v = vec![0x19u8; n];
    v.push(0x09); // size 0, elem type LIST
    v
}

/// `n` nested single-entry maps (BYTE key -> MAP value), innermost empty.
fn map_bomb(n: usize) -> Vec<u8> {
    let mut v = Vec::new();
    for _ in 0..n {
        v.extend_from_slice(&[0x01, 0x3B, 0x00]); // count 1, (BYTE,MAP), key byte
    }
    v.push(0x00); // innermost map: count 0
    v
}

#[test]
fn list_nesting_10000_is_typed_depth_error() {
    let src = list_bomb(10_000);
    let mut pos = 0;
    let r = skip_value(&src, &mut pos, ctype::LIST, 0);
    assert_eq!(r, Err(ThriftError::DepthExceeded));
}

#[test]
fn map_nesting_10000_is_typed_depth_error() {
    let src = map_bomb(10_000);
    let mut pos = 0;
    let r = skip_value(&src, &mut pos, ctype::MAP, 0);
    assert_eq!(r, Err(ThriftError::DepthExceeded));
}

#[test]
fn shallow_list_nesting_still_parses() {
    let src = list_bomb(8);
    let mut pos = 0;
    assert_eq!(skip_value(&src, &mut pos, ctype::LIST, 0), Ok(()));
    assert_eq!(pos, src.len());
}

#[test]
fn shallow_map_nesting_still_parses() {
    let src = map_bomb(8);
    let mut pos = 0;
    assert_eq!(skip_value(&src, &mut pos, ctype::MAP, 0), Ok(()));
    assert_eq!(pos, src.len());
}
