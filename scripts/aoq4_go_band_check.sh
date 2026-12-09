#!/usr/bin/env bash
# AOQ4 lane C01 go-b-band: Go projection of the B-band parsed from include/cgap_aoq4.h,
# compared with the Rust table parsed from status_band_v4.rs.
# Exit 0 = match; 1 = mismatch/parse failure; 77 = BLOCKED(no go toolchain), loud, never a pass.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HDR="${AOQ4_HDR:-$ROOT/include/cgap_aoq4.h}"
RS="${AOQ4_RS:-$ROOT/crates/cgap-arrow/src/status_band_v4.rs}"
if ! command -v go >/dev/null 2>&1; then
  echo "BLOCKED(no go toolchain): aoq4_go_band_check not run" >&2
  exit 77
fi
echo "go version: $(go version)" >&2
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
# Header parse: "#define CGAP_AOQ4_STATUS_<NAME> 0x...u" -> "<word> <NAME>"
awk '$1=="#define" && index($2,"CGAP_AOQ4_STATUS_")==1 {
  n=substr($2,18); v=$3; sub(/[uU]$/,"",v); print v, n }' "$HDR" > "$TMP/hdr.txt"
if [ "$(wc -l < "$TMP/hdr.txt" | tr -d ' ')" != 8 ]; then
  echo "FAIL: header does not yield 8 band defines" >&2
  exit 1
fi
{
  echo 'package main'
  echo 'import "fmt"'
  echo 'const ('
  while read -r v n; do echo "	AoqStatusV4_$n uint32 = $v"; done < "$TMP/hdr.txt"
  echo ')'
  echo 'func main() {'
  while read -r v n; do
    echo "	fmt.Printf(\"0x%08X %s\\n\", uint32(AoqStatusV4_$n), \"$n\")"
  done < "$TMP/hdr.txt"
  echo '}'
} > "$TMP/main.go"
if ! (cd "$TMP" && go run main.go) > "$TMP/go.txt"; then
  echo "FAIL: go run failed" >&2
  exit 1
fi
# Rust parse: lines `(0x4347B001, "NAME"),`
sed -n 's/^[[:space:]]*(\(0x[0-9A-Fa-f]*\), "\([A-Z0-9_]*\)"),.*/\1 \2/p' "$RS" \
  | while read -r v n; do printf '0x%08X %s\n' "$((v))" "$n"; done > "$TMP/rs.txt"
if [ "$(wc -l < "$TMP/rs.txt" | tr -d ' ')" != 8 ]; then
  echo "FAIL: Rust table does not yield 8 rows" >&2
  exit 1
fi
if diff "$TMP/go.txt" "$TMP/rs.txt"; then
  echo "OK: Go B-band table == Rust table (8 rows)"
  cat "$TMP/go.txt"
else
  echo "FAIL: Go projection DRIFTED from Rust STATUS_BAND_V4" >&2
  exit 1
fi
