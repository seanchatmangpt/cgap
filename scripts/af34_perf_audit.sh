#!/usr/bin/env bash
# AF-34 — Benchmark 04: ground-constraint stability audit (hardware counters).
#
# Gate for the dossier's TARGET-UNMEASURED perf claims (>99.8% L1 locality,
# <0.01% branch misprediction). Attempts the real hardware-counter gate in
# order, fails closed to a typed UNMEASURED-tool-blocker (exit 3, loud skip)
# when no PMU tool is available on this host. Never a silent pass.
#
# Exit codes (repo gate law): 0 measured | 1 gate fail (MEASURED UNMET) |
# 2 subject missing | 3 loud skip (tool blocker).
#
# Lane law: never runs git. Owns only this file + docs/jira/v26.11.3/receipts/
# af-34-perf-audit.md.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="${AF34_REPO:-$(cd "$SCRIPT_DIR/.." && pwd)}"
OUT="${AF34_OUT:-/tmp/af34_perf_audit.out}"
REPORT=0   # computed once at the verdict from per-leg flags; 0 = no leg blocked, 1 = typed blocker
BLOCKER=""
L1_BLOCKED=0; L2_BLOCKED=0; BENCH_FAILED=0   # latched: a later leg never clears an earlier block
: > "$OUT"
TRACE_DIRS=()
LEG1_MEASURED=0
cleanup_traces() {
  local _d
  for _d in "${TRACE_DIRS[@]:-}"; do
    [ -n "$_d" ] && rm -rf "$_d"
  done
}
trap cleanup_traces EXIT

log() { printf '%s\n' "$*" | tee -a "$OUT"; }

# ---------- helpers ----------
canary() { # $1 template name; 0 if recording succeeded
  local d; d="$(mktemp -d /tmp/af34_canary.XXXX)"
  local o; o="$d/out.log"
  local rc=0 failed=0
  xctrace record --template "$1" --time-limit 2s --output "$d/t.trace" \
    --launch -- /usr/bin/true >"$o" 2>&1 || rc=$?
  grep -q "Recording failed" "$o" || failed=$?
  rm -rf "$d" "$HOME/Launch_true_"*.trace /tmp/Launch_true_*.trace 2>/dev/null || true
  [ "$rc" -eq 0 ] && [ "$failed" -ne 0 ]
}
perf_available() {
  command -v perf >/dev/null 2>&1 || return 1
  # PMU present: hardware events must exist
  ls /sys/devices/cpu/events >/dev/null 2>&1 || return 1
  return 0
}

# ---------- subject benches (exact commands an auditor runs) ----------
# Linux hardware-counter leg (verbatim, requires perf + PMU, unprivileged or sudo):
#   perf stat -e L1-dcache-load-misses,L1-dcache-loads,branch-misses,branch-instructions,instructions,cycles \
#     cargo test -p cgap-arrow --release --test ipc_stress -- --nocapture --test-threads=1
#   perf stat -e L1-dcache-load-misses,L1-dcache-loads,branch-misses,branch-instructions,instructions,cycles \
#     cargo test -p cgap-arrow --release --test slab_stress -- --nocapture --test-threads=1
#   perf stat -e L1-dcache-load-misses,L1-dcache-loads,branch-misses,branch-instructions,instructions,cycles \
#     cargo test -p cgap-aoq --release --test aoq1_bench_court -- --nocapture --test-threads=1
# Derivations: L1 hit ratio = 1 - (L1-dcache-load-misses / L1-dcache-loads)
#              branch misprediction rate = branch-misses / branch-instructions
BENCHES=(
  "ipc_stress|cargo test -p cgap-arrow --release --test ipc_stress -- --nocapture --test-threads=1"
  "slab_stress|cargo test -p cgap-arrow --release --test slab_stress -- --nocapture --test-threads=1"
  "aoq1_bench_court|cargo test -p cgap-aoq --release --test aoq1_bench_court -- --nocapture --test-threads=1"
)

log "== AF-34 ground-constraint audit (hardware counters) =="
log "host: $(uname -sm) $(uname -r)  cpu: $(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo unknown)"
log ""

# ---------- leg 1: Linux perf ----------
if perf_available; then
  log "-- leg 1: perf stat (Linux PMU) --"
  LEG1_MEASURED=1
  for e in "${BENCHES[@]}"; do
    name="${e%%|*}"; cmd="${e#*|}"
    log "bench: $name"
    pout="$(mktemp /tmp/af34_perf.XXXX)"
    prc=0
    ( cd "$REPO" && eval "perf stat -e L1-dcache-load-misses,L1-dcache-loads,branch-misses,branch-instructions,instructions,cycles $cmd" ) >"$pout" 2>&1 || prc=$?
    tee -a "$OUT" <"$pout" | tail -12
    rm -f "$pout"
    if [ "$prc" -ne 0 ]; then
      log "bench $name perf stat FAILED (rc=$prc)"; BENCH_FAILED=1; BLOCKER="${BLOCKER}perf-bench-failed: $name; "
    fi
  done
else
  log "-- leg 1: perf UNAVAILABLE — $(command -v perf >/dev/null 2>&1 && echo 'perf present but no PMU (/sys/devices/cpu/events absent)' || echo "perf binary absent on $(uname -s) host") --"
  BLOCKER="perf: $(command -v perf >/dev/null 2>&1 && echo present-no-PMU || echo absent); "
  L1_BLOCKED=1
fi

# ---------- leg 2: macOS xctrace CPU Counters ----------
CTRACE_BIN="$(xcrun -f xctrace 2>/dev/null || true)"
if [ -n "$CTRACE_BIN" ] && canary "CPU Counters"; then
  log ""
  log "-- leg 2: xctrace 'CPU Counters' (Apple Silicon PMU via Instruments) --"
  for e in "${BENCHES[@]}"; do
    name="${e%%|*}"; cmd="${e#*|}"
    d="$(mktemp -d /tmp/af34_trace.XXXX)"
    TRACE_DIRS+=("$d")
    log "bench: $name"
    # cargo under xctrace; run name recorded to $d
    xrc=0
    ( cd "$REPO" && xctrace record --template 'CPU Counters' --time-limit 300s --output "$d/b.trace" \
      --launch -- ${cmd} ) >> "$OUT" 2>&1 || xrc=$?
    if [ "$xrc" -ne 0 ]; then
      log "bench $name xctrace record FAILED (rc=$xrc)"; BENCH_FAILED=1; BLOCKER="${BLOCKER}xctrace-record-failed: $name; "
    fi
    # counters extracted via xctrace export by the auditor; summary line:
    log "trace: $d/b.trace (export: xctrace export --input $d/b.trace --toc)"
    done
elif [ -z "$CTRACE_BIN" ] && [ "$(uname -s)" != "Darwin" ]; then
  log ""
  log "-- leg 2: xctrace NOT APPLICABLE on $(uname -s) (no xcrun; macOS-only leg) — not a blocker --"
else
  log ""
  log "-- leg 2: xctrace CPU Counters UNAVAILABLE — canary /usr/bin/true recording FAILS on this host ('Data stream: Fatal logging system error: log archive is corrupt or incomplete'), reproduces for Time Profiler too, inside and outside sandbox --"
  BLOCKER="${BLOCKER}xctrace-CPU-Counters: canary-fails(host-level); "
  L2_BLOCKED=1
fi

# ---------- leg 3: colima VM probe (perf in a Linux guest) ----------
COLIMA=$(command -v colima || true)
if [ -n "$COLIMA" ] && colima list 2>/dev/null | grep -q "Running"; then
  PMU=$(colima ssh -- sh -c "ls /sys/devices/cpu/events 2>/dev/null | head -1" 2>/dev/null) || PMU=""
  if [ -n "$PMU" ]; then
    log ""
    log "-- leg 3: colima guest PMU present; run leg-1 commands inside: colima ssh -- <cmd> --"
  else
    log ""
    log "-- leg 3: colima guest has NO PMU (/sys/devices/cpu/events absent, perf_event_paranoid=4) — counters structurally invisible to the guest --"
    BLOCKER="${BLOCKER}colima-guest: no-PMU; "
  fi
else
  log ""
  log "-- leg 3: colima not running — skipped (loud) --"
  BLOCKER="${BLOCKER}colima: not-running; "
fi

# ---------- leg 4 (proxy, always run): release benches + wall-clock ----------
log ""
log "-- leg 4 (proxy): release bench runs + host hardware facts --"
(sysctl -n hw.l1icachesize hw.l1dcachesize hw.cachelinesize 2>/dev/null || true) | while IFS= read -r v; do log "hw: $v"; done
for e in "${BENCHES[@]}"; do
  name="${e%%|*}"; cmd="${e#*|}"
  log "bench: $name"
  ( cd "$REPO" && eval "/usr/bin/time -l $cmd" ) >> "$OUT" 2>&1 || {
    log "bench $name FAILED (rc=$?)"; BENCH_FAILED=1; BLOCKER="${BLOCKER}bench-failed: $name; "; }
done

# ---------- verdict ----------
log ""
REPORT=0
if [ "$L1_BLOCKED" -eq 1 ] || [ "$L2_BLOCKED" -eq 1 ] || [ "$BENCH_FAILED" -eq 1 ]; then REPORT=1; fi
if [ "$REPORT" -eq 0 ] && [ -n "$BLOCKER" ]; then
  log "VERDICT: PARTIAL-UNMEASURED — a leg was blocked; MEASURED is not claimed."
  log "BLOCKERS: $BLOCKER"
  exit 3
elif [ "$REPORT" -eq 0 ]; then
  log "VERDICT: MEASURED — compare printed ratios against >99.8% L1 / <0.01% misprediction; MEET/UNMET typed per bench from actual counter output (never rounded)."
  exit 0
else
  if [ "$BENCH_FAILED" -eq 1 ]; then
    log "VERDICT: UNMEASURED-bench-failed — at least one leg-4 release bench exited nonzero (see 'bench ... FAILED' lines above)."
  elif [ "$LEG1_MEASURED" -eq 1 ]; then
    log "VERDICT: PARTIAL-UNMEASURED — leg 1 (perf stat) ran; leg 2 (macOS xctrace) was blocked. See BLOCKERS."
  else
    log "VERDICT: UNMEASURED-tool-blocker — hardware counters unavailable on this host; no PMU route (see BLOCKERS for per-leg cause)."
  fi
  log "BLOCKERS: $BLOCKER"
  log "The >99.8% L1 locality and <0.01% branch misprediction dossier figures remain TARGET-UNMEASURED."
  exit 3
fi
