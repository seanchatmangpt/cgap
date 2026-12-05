#!/usr/bin/env bash
# CC=1 branch audit: disassemble the compiled release kernels and count
# conditional branches. Charter CTQ-3: the scan kernels must contain zero
# conditional jumps (cyclomatic complexity 1 by machine-code proof).
#
# Note: Incomplete draft superseded by scripts/branch_audit.py and
# scripts/audit_branchless.sh.
#
# Usage: scripts/branch_audit.sh [kernel-fn...]
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release -p cgap-arrow -p cgap-parquet >/dev/null 2>&1

OBJ=target/release/libcgap_arrow.rlib
OBJP=target/release/libcgap_parquet.rlib
OBJD=target/release/libcgap_ffi.dylib
for f in "$OBJ" "$OBJP" "$OBJD"; do
    [ -f "$f" ] || { echo "missing $f (build first)"; exit 1; }
done

DIS=""
for cand in "xcrun llvm-objdump" "llvm-objdump" "objdump"; do
    bin="${cand%% *}"
    if command -v "$bin" >/dev/null 2>&1; then DIS="$cand"; break; fi
done
[ -n "$DIS" ] || { echo "no objdump found"; exit 1; }

# rlib members are archives; full member disassembly lives in scripts/branch_audit.py.
for fn in mask_words count_valid get_bit set_bit clear_bit word_valid word_at bitmap_bytes bitmap_words bcast8 \
          unpack_1bit_kernel unpack_1bit unpack_2bit unpack_4bit unpack_8bit is_inline; do
    echo "fn: $fn"
done
