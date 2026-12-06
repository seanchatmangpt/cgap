#!/usr/bin/env bash
# verify_v26.12.5.sh — v26.12.5 release verifier (lane R5). Fails closed.
# Gates: R1 receipt header, R2 receipt_lint --strict, R3 version assertion,
# then cargo gates. Exit 0 only if every gate passes.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT" || exit 2
EXPECT_VERSION="${EXPECT_VERSION:-26.12.5}"
FAIL=0
gate() {
  local name="$1"; shift
  local rc=0
  echo "=== GATE $name: $*" >&2
  "$@" >&2 || rc=$?
  printf 'GATE %-18s exit=%s %s\n' "$name" "$rc" "$([ $rc -eq 0 ] && echo PASS || echo FAIL)"
  [ $rc -eq 0 ] || FAIL=1
}
r3_version() {
  local got
  got="$(awk '/^\[workspace.package\]/{f=1;next} f&&/^version *=/{gsub(/[" ]/,"",$0);sub(/version=/,"");print;exit}' Cargo.toml)"
  [ -n "$got" ] || { echo "R3: workspace version not found" >&2; return 2; }
  [ "$got" = "$EXPECT_VERSION" ] || { echo "R3: workspace version $got != expected $EXPECT_VERSION" >&2; return 1; }
}
gate R1-receipt-header python3 scripts/receipt_header.py --plane verify-v26.12.5 --target verify_v26.12.5.sh
gate R2-receipt-lint python3 scripts/receipt_lint.py --strict --dir docs/jira/v26.12.5
gate R3-version r3_version
gate cargo-check cargo check --workspace
gate cargo-test-court cargo test -p cgap-court
gate cargo-test-arrow cargo test -p cgap-arrow
gate cargo-test-git cargo test -p cgap-git
gate cargo-test-blake3 cargo test -p cgap-blake3
if [ $FAIL -ne 0 ]; then echo "VERIFY v$EXPECT_VERSION: FAIL"; exit 1; fi
echo "VERIFY v$EXPECT_VERSION: PASS"
