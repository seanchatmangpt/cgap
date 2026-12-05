//! V2611-3749: hostile TTL input is refused typed, never stack-overflows.

use cgap_bont::shacl_compiler::{
    compile_shapes, mask_plan_from_ttl, MAX_NESTING_DEPTH, MAX_TTL_BYTES,
};

fn nested(n: usize) -> String {
    let mut s = String::from("<urn:s> <urn:p> ");
    for _ in 0..n {
        s.push_str("[ <urn:p> ");
    }
    s.push_str("<urn:o>");
    for _ in 0..n {
        s.push_str(" ]");
    }
    s.push_str(" .\n");
    s
}

#[test]
fn deeply_nested_blank_nodes_refused_typed() {
    let ttl = nested(50_000);
    let err = compile_shapes(&ttl).expect_err("100k nesting must refuse");
    assert!(err.message.contains("MAX_NESTING_DEPTH"), "{}", err);
    let err = mask_plan_from_ttl(&ttl).expect_err("100k nesting must refuse");
    assert!(err.message.contains("MAX_NESTING_DEPTH"), "{}", err);
}

#[test]
fn nesting_at_limit_parses_and_one_over_refuses() {
    assert!(compile_shapes(&nested(MAX_NESTING_DEPTH)).is_ok());
    assert!(compile_shapes(&nested(MAX_NESTING_DEPTH + 1)).is_err());
}

#[test]
fn oversize_ttl_refused_typed() {
    let ttl = " ".repeat(MAX_TTL_BYTES + 1);
    let err = compile_shapes(&ttl).expect_err("oversize must refuse");
    assert!(err.message.contains("MAX_TTL_BYTES"), "{}", err);
    assert!(mask_plan_from_ttl(&ttl).is_err());
}
