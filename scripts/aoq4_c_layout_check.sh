#!/bin/sh
# AOQ4 v26.12.8 lane C19 c-layout-parity: C vs Rust golden vs python3 struct.pack.
# Exit 0 parity, 1 mismatch/compile-fail, 2 cc absent. --mutate: exit 0 when the mutated copy is refused and the positive control passes; 3 vacuous.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
CGAP=$(dirname "$HERE")
RUST_TEST=${AOQ4_RUST_HEADER_TEST:-/Users/sac/fmam/crates/fmam-aoq4/tests/header_layout.rs}

command -v cc >/dev/null 2>&1 || { echo "aoq4_c_layout_check: cc absent (refusing to fake-pass)" >&2; exit 2; }
command -v python3 >/dev/null 2>&1 || { echo "aoq4_c_layout_check: python3 absent" >&2; exit 2; }

TMP=$(mktemp -d "${TMPDIR:-/tmp}/aoq4c.XXXXXX") || exit 1
trap 'rm -rf "$TMP"' EXIT

run_check() { # $1 = C source path
    cc -Wall -Wextra -Werror -std=c11 -I"$CGAP/include" "$1" -o "$TMP/chk" 2>"$TMP/cc.err" || {
        echo "aoq4_c_layout_check: C compile failed" >&2; cat "$TMP/cc.err" >&2; return 1; }
    C_HEX=$("$TMP/chk") || { echo "aoq4_c_layout_check: C run failed" >&2; return 1; }
    RUST_HEX=$(sed -n 's/^const GOLDEN_HEX: &str = "\([0-9a-f]*\)";/\1/p' "$RUST_TEST")
    PY_HEX=$(python3 -c 'import struct;print((b"AOQ4"+struct.pack("<HHHHI",4,5,0xC2A0,1,0)+struct.pack("<QQQQ",0x0102030405060708,0x1112131415161718,128,0xA1A2A3A4A5A6A7A8)+bytes(range(0xF0,0x100))).hex())')
    echo "c    $C_HEX"; echo "rust $RUST_HEX"; echo "py   $PY_HEX"
    [ -n "$RUST_HEX" ] || { echo "aoq4_c_layout_check: no Rust golden parsed from $RUST_TEST" >&2; return 1; }
    [ "$C_HEX" = "$PY_HEX" ] && [ "$C_HEX" = "$RUST_HEX" ] || { echo "aoq4_c_layout_check: MISMATCH" >&2; return 1; }
    return 0
}

if [ "${1:-}" = "--mutate" ]; then
    sed 's/CGAP_AOQ4_SEQUENCE_NO_OFFSET/0x20/g' "$HERE/aoq4_c_layout_check.c" >"$TMP/mut.c"
    cmp -s "$HERE/aoq4_c_layout_check.c" "$TMP/mut.c" && { echo "mutation did not change source (vacuous)" >&2; exit 3; }
    if run_check "$TMP/mut.c"; then echo "VACUOUS: mutated source passed" >&2; exit 3; fi
    echo "mutation killed"
    # positive control on the unmutated source in the same run
    run_check "$HERE/aoq4_c_layout_check.c" || exit 1
    exit 0
fi

run_check "$HERE/aoq4_c_layout_check.c" || exit 1
echo "aoq4_c_layout_check: PARITY OK"
