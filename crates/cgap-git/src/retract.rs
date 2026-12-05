//! retract — lane GIT-11: revert(commit-delta) -> cascade delete + re-derive
//! over the coordinate frame (v26.11.2 starDF).
//!
//! REALITY FENCE (disclosed): the REAL DRed engine is
//! `crates/cgap-storage/src/dred.rs` (B05 receipt,
//! docs/jira/v26.11.2/lanes/lane-b05-cscb-c6.md: measured min 248M facts/s
//! full cascade vs the 800M aspiration; dred.rs:73-76 cites 839-944M
//! facts/s for the keep-mask path ALONE, different corpus/method — units
//! NOT conflated here). This module is a git-frame ADAPTER: it maps a
//! reverted commit delta onto the same least-fixpoint cascade law dred.rs
//! implements, and the court cross-checks against `dred::cascade_oracle`
//! via a `#[path]` include of the real source in the std test crate
//! (disclosed reuse; cgap-git Cargo.toml untouched).
//!
//! Why self-contained (dispatch disclosure): cgap-git is zero-dep; a path
//! dep on cgap-storage needs Cargo.toml (not this lane's file), so the
//! module is alloc-free (caller-leased buffers only) and the court file
//! does the include, leaving the shared `lib.rs` untouched.
//!
//! Law (identical to dred::cascade_retract): fact F is cascade-purged iff
//! F is a deleted root, OR F is reachable from a purged fact through the
//! lineage edge relation with alt_support\[F] == 0 (least fixpoint). A
//! dependent with an alive alternative derivation survives and does NOT
//! propagate the purge.
//!
//! Coordinate frame: facts are linearized chain coordinates (u32). A
//! reverted commit delta is the set of fact coordinates the commit
//! introduced (its delta roots). No wall-clock: corpora come from
//! canonical splitmix64 (multiplier 0xBF58_476D_1CE4_E5B9).

/// Bits per SWAR word / lanes per compaction word.
pub const WORD_BITS: u32 = 64;

/// Canonical corpus seed (corpus constant family 0xA20C_0FFE_E5A7_E000,
/// stepped by splitmix64).
pub const CORPUS_SEED: u64 = 0xA20C_0FFE_E5A7_E000;

/// splitmix64 — canonical deterministic generator. Returns (state, value).
#[inline]
pub fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Typed failure of the retraction driver (exit-1-class).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetractError {
    /// worklist lease smaller than the fact count.
    WorklistCapacity { capacity: usize, facts: usize },
    /// adjacency lease smaller than the edge count.
    AdjacencyLease { needed: usize, provided: usize },
    /// counts lease smaller than facts + 1.
    CountsLease { needed: usize, provided: usize },
    /// an edge endpoint is not a valid fact coordinate.
    EdgeOutOfRange {
        edge_index: usize,
        endpoint: u32,
        facts: usize,
    },
    /// ANTI-PHANTOM INTEGRITY FAILURE: post-retraction, at least one
    /// surviving derived fact has NO surviving derivation parent (an
    /// orphan derivation). Raised by the integrity driver when the
    /// cascade was suppressed or corrupted; never by the correct path.
    OrphanDerivation { orphans: u32, first: u32 },
    /// two caller-leased slices disagree in length (forged / mismatched).
    LengthMismatch {
        what: &'static str,
        expected: usize,
        got: usize,
    },
    /// the CSR (counts/adj) is not monotone, or its tail exceeds `adj`.
    CsrInvalid { at: usize },
    /// an index (fact coordinate, worklist entry, adj entry) is out of range.
    IndexOutOfRange { index: usize, bound: usize },
    /// the oracle's fixed word arena cannot hold the request.
    ArenaExceeded { words: usize, max: usize },
    /// a size/offset computation overflowed.
    Overflow,
}

/// Fixed oracle arena width in words (facts <= 262,144).
pub const ORACLE_ARENA_WORDS: usize = 4096;

fn mismatch(what: &'static str, expected: usize, got: usize) -> RetractError {
    RetractError::LengthMismatch {
        what,
        expected,
        got,
    }
}

/// Validate a CSR (monotone counts, tail within `adj`, every dependent
/// `< facts`). Release-mode checks; O(facts + edges).
pub fn validate_csr(counts: &[u32], adj: &[u32], facts: usize) -> Result<(), RetractError> {
    let need = facts.checked_add(1).ok_or(RetractError::Overflow)?;
    if counts.len() < need {
        return Err(RetractError::CountsLease {
            needed: need,
            provided: counts.len(),
        });
    }
    let mut prev = 0u32;
    for (i, &c) in counts[..need].iter().enumerate() {
        if c < prev {
            return Err(RetractError::CsrInvalid { at: i });
        }
        prev = c;
    }
    let tail = prev as usize;
    let used = adj
        .get(..tail)
        .ok_or(RetractError::CsrInvalid { at: facts })?;
    for &d in used {
        if d as usize >= facts {
            return Err(RetractError::IndexOutOfRange {
                index: d as usize,
                bound: facts,
            });
        }
    }
    Ok(())
}

/// Build the caller-leased CSR adjacency (dependents grouped by parent)
/// from `(parent, dependent)` lineage edges. `counts` (len facts+1)
/// receives exclusive-prefix-sum start offsets; `fill` (len facts) is
/// scratch; `adj` (len >= edges.len()) receives dependents. Zero
/// allocation; typed refusals on bad leases or bad edges.
pub fn build_csr(
    edges: &[(u32, u32)],
    facts: usize,
    counts: &mut [u32],
    fill: &mut [u32],
    adj: &mut [u32],
) -> Result<(), RetractError> {
    let need = facts.checked_add(1).ok_or(RetractError::Overflow)?;
    if counts.len() < need {
        return Err(RetractError::CountsLease {
            needed: need,
            provided: counts.len(),
        });
    }
    if fill.len() < facts {
        return Err(mismatch("fill", facts, fill.len()));
    }
    if adj.len() < edges.len() {
        return Err(RetractError::AdjacencyLease {
            needed: edges.len(),
            provided: adj.len(),
        });
    }
    if u32::try_from(edges.len()).is_err() {
        return Err(RetractError::Overflow);
    }
    for c in counts[..need].iter_mut() {
        *c = 0;
    }
    for (i, &(p, d)) in edges.iter().enumerate() {
        if p as usize >= facts || d as usize >= facts {
            return Err(RetractError::EdgeOutOfRange {
                edge_index: i,
                endpoint: u32::max(p, d),
                facts,
            });
        }
        // edges.len() <= u32::MAX, so a per-parent count cannot overflow.
        counts[p as usize] += 1;
    }
    let mut run = 0u32;
    for slot in counts[..facts].iter_mut() {
        let c = *slot;
        *slot = run;
        run = run.checked_add(c).ok_or(RetractError::Overflow)?;
    }
    counts[facts] = run;
    fill[..facts].copy_from_slice(&counts[..facts]);
    for &(p, d) in edges.iter() {
        let fp = fill[p as usize] as usize;
        adj[fp] = d;
        fill[p as usize] += 1;
    }
    Ok(())
}

/// Bit-parallel difference masking for the keep-set: SWAR over u64 lanes.
/// Real scalar-host math (64 logical bit-lanes per word, word-parallel
/// AND/AND-NOT/OR); this is NOT SIMD and no SIMD claim is made — the
/// host is scalar, the lanes are logical.
/// keep\[f] == 1 iff fact f SURVIVES the static pass:
/// keep = !(derived & del) | (alt_support != 0).
///
/// Fail-closed wrapper: on a length violation `keep` is zeroed (nothing
/// survives) and no panic occurs; use [`try_keep_mask_swar`] for the typed
/// error.
pub fn keep_mask_swar(
    derived_deps: &[u64],
    del_mask: &[u64],
    alt_support: &[u32],
    facts: usize,
    keep: &mut [u64],
) {
    if try_keep_mask_swar(derived_deps, del_mask, alt_support, facts, keep).is_err() {
        keep.fill(0);
    }
}

/// Typed, release-checked form of [`keep_mask_swar`]. Requires
/// `del_mask.len() == keep.len() == derived_deps.len()` and
/// `facts <= words * 64`.
pub fn try_keep_mask_swar(
    derived_deps: &[u64],
    del_mask: &[u64],
    alt_support: &[u32],
    facts: usize,
    keep: &mut [u64],
) -> Result<(), RetractError> {
    let words = derived_deps.len();
    if del_mask.len() != words {
        return Err(mismatch("del_mask", words, del_mask.len()));
    }
    if keep.len() != words {
        return Err(mismatch("keep", words, keep.len()));
    }
    let cap = words.checked_mul(64).ok_or(RetractError::Overflow)?;
    if facts > cap {
        return Err(RetractError::IndexOutOfRange {
            index: facts,
            bound: cap,
        });
    }
    for w in 0..words {
        let suspect = derived_deps[w] & del_mask[w];
        let mut k = !suspect;
        let lo = w * 64;
        let hi = core::cmp::max(lo, core::cmp::min(lo + 64, alt_support.len()));
        let lanes = alt_support.get(lo..hi).unwrap_or(&[]);
        for (bit, &support) in lanes.iter().enumerate() {
            if support != 0 {
                k |= 1u64 << bit;
            }
        }
        if lo + 64 > facts {
            let valid = if facts >= lo {
                (1u64 << (facts - lo)) - 1
            } else {
                0
            };
            k &= valid;
        }
        keep[w] = k;
    }
    Ok(())
}

/// Branchless lane compaction (per lane: out[base + run + set] = fact,
/// run += set). CONTRACT: `out` needs ONE slack slot past the worst case;
/// the returned count is the only authoritative length.
///
/// Wrapper: on a lease/overflow violation returns `base` (nothing appended)
/// without panicking; use [`try_compact_lanes`] for the typed error.
pub fn compact_lanes(keep: &[u64], base: u32, out: &mut [u32]) -> u32 {
    try_compact_lanes(keep, base, out).unwrap_or(base)
}

/// Typed, release-checked form of [`compact_lanes`].
pub fn try_compact_lanes(keep: &[u64], base: u32, out: &mut [u32]) -> Result<u32, RetractError> {
    let lanes = keep.len().checked_mul(64).ok_or(RetractError::Overflow)?;
    // Exact need: base + popcount(keep) + 1 slack slot (highest slot written
    // is base + popcount; out.len() must exceed it).
    let mut set_bits: usize = 0;
    for &k in keep {
        set_bits = set_bits
            .checked_add(k.count_ones() as usize)
            .ok_or(RetractError::Overflow)?;
    }
    let needed = (base as usize)
        .checked_add(set_bits)
        .and_then(|n| n.checked_add(1))
        .ok_or(RetractError::Overflow)?;
    if out.len() < needed {
        return Err(RetractError::AdjacencyLease {
            needed,
            provided: out.len(),
        });
    }
    // every coordinate (< lanes) must fit u32.
    if u32::try_from(lanes).is_err() {
        return Err(RetractError::Overflow);
    }
    let mut run = base;
    for (w, &k) in keep.iter().enumerate() {
        let wbase = w * 64;
        for lane in 0..64 {
            let set = ((k >> lane) & 1) as u32;
            let slot = out.get_mut(run as usize).ok_or(RetractError::Overflow)?;
            // wbase + lane < lanes <= u32::MAX (checked above).
            *slot = (wbase + lane) as u32;
            run = run.checked_add(set).ok_or(RetractError::Overflow)?;
        }
    }
    Ok(run)
}

/// ONE cascade step of the BFS fixpoint (factored so the court's mutation
/// twin can suppress exactly one step): every unpurged alt-less dependent
/// of every purged parent in worklist[head..tail] is marked + enqueued.
/// Fail-closed on worklist overflow (typed Err, never a silent drop).
pub fn cascade_step(
    alt_support: &[u32],
    counts: &[u32],
    adj: &[u32],
    purged: &mut [u64],
    worklist: &mut [u32],
    head: usize,
    tail: usize,
) -> Result<usize, RetractError> {
    if head > tail || tail > worklist.len() {
        return Err(RetractError::IndexOutOfRange {
            index: tail,
            bound: worklist.len(),
        });
    }
    let oob = |index: usize, bound: usize| RetractError::IndexOutOfRange { index, bound };
    let mut new_tail = tail;
    for i in head..tail {
        let f = worklist[i] as usize;
        let lo = *counts.get(f).ok_or(oob(f, counts.len()))? as usize;
        let hi = *counts.get(f + 1).ok_or(oob(f + 1, counts.len()))? as usize;
        if lo > hi {
            return Err(RetractError::CsrInvalid { at: f });
        }
        let deps = adj.get(lo..hi).ok_or(oob(hi, adj.len()))?;
        for &d32 in deps {
            let d = d32 as usize;
            let word = d / 64;
            let lane = d % 64;
            let pw = *purged.get(word).ok_or(oob(word, purged.len()))?;
            let alt = *alt_support.get(d).ok_or(oob(d, alt_support.len()))?;
            if pw & (1u64 << lane) == 0 && alt == 0 {
                purged[word] |= 1u64 << lane;
                if new_tail >= worklist.len() {
                    return Err(RetractError::WorklistCapacity {
                        capacity: worklist.len(),
                        facts: purged.len() * 64,
                    });
                }
                worklist[new_tail] = d as u32;
                new_tail += 1;
            }
        }
    }
    Ok(new_tail)
}

/// Drive cascade_step to the least fixpoint (bounded: each fact enqueues
/// at most once, so total enqueues <= facts).
fn cascade_steps(
    alt_support: &[u32],
    counts: &[u32],
    adj: &[u32],
    purged: &mut [u64],
    worklist: &mut [u32],
    head: &mut usize,
    tail: &mut usize,
) -> Result<(), RetractError> {
    while *head < *tail {
        let nt = cascade_step(alt_support, counts, adj, purged, worklist, *head, *tail)?;
        *head = *tail;
        *tail = nt;
    }
    Ok(())
}

/// Retraction hot path: cascade-purge the transitive closure of the
/// reverted commit delta's roots through the caller-leased CSR, rescue
/// every dependent with an alternative derivation, apply the SWAR static
/// keep pass to everything the cascade did not purge, and compact the
/// surviving fact coordinates. Appends to `out` after `base`; returns the
/// new total or a typed [`RetractError`] on an under-provisioned lease.
/// Zero heap allocation inside the hot path.
// CSR cascade lease takes 11 slice/scalar parameters by design; do not
// refactor the public hot-path signature.
#[allow(clippy::too_many_arguments)]
pub fn revert_cascade(
    derived_deps: &[u64],
    del_mask: &[u64],
    alt_support: &[u32],
    facts: usize,
    counts: &[u32],
    adj: &[u32],
    purged: &mut [u64],
    keep: &mut [u64],
    worklist: &mut [u32],
    base: u32,
    out: &mut [u32],
) -> Result<u32, RetractError> {
    let words = derived_deps.len();
    check_revert_inputs(RevertInputs {
        derived_deps,
        del_mask,
        alt_support,
        facts,
        counts,
        adj,
        purged,
        keep,
        worklist,
    })?;
    let tail = seed_roots(del_mask, facts, words, purged, worklist)?;
    let mut head = 0usize;
    let mut tail = tail;
    cascade_steps(
        alt_support,
        counts,
        adj,
        purged,
        worklist,
        &mut head,
        &mut tail,
    )?;
    finish_revert(FinishRevert {
        derived_deps,
        del_mask,
        alt_support,
        facts,
        purged,
        keep,
        base,
        out,
    })
}

struct RevertInputs<'a> {
    derived_deps: &'a [u64],
    del_mask: &'a [u64],
    alt_support: &'a [u32],
    facts: usize,
    counts: &'a [u32],
    adj: &'a [u32],
    purged: &'a [u64],
    keep: &'a [u64],
    worklist: &'a [u32],
}

/// Up-front release-mode validation shared by the hot path and its mutant.
fn check_revert_inputs(inputs: RevertInputs<'_>) -> Result<(), RetractError> {
    let RevertInputs {
        derived_deps,
        del_mask,
        alt_support,
        facts,
        counts,
        adj,
        purged,
        keep,
        worklist,
    } = inputs;
    let words = derived_deps.len();
    if worklist.len() < facts {
        return Err(RetractError::WorklistCapacity {
            capacity: worklist.len(),
            facts,
        });
    }
    if purged.len() < words || keep.len() < words {
        return Err(RetractError::CountsLease {
            needed: words,
            provided: purged.len().min(keep.len()),
        });
    }
    if del_mask.len() != words {
        return Err(mismatch("del_mask", words, del_mask.len()));
    }
    if alt_support.len() < facts {
        return Err(mismatch("alt_support", facts, alt_support.len()));
    }
    let cap = words.checked_mul(64).ok_or(RetractError::Overflow)?;
    if facts > cap {
        return Err(RetractError::IndexOutOfRange {
            index: facts,
            bound: cap,
        });
    }
    if u32::try_from(cap).is_err() {
        return Err(RetractError::Overflow);
    }
    validate_csr(counts, adj, facts)
}

/// Seed: every deleted fact is a cascade root, enqueued exactly once.
fn seed_roots(
    del_mask: &[u64],
    facts: usize,
    words: usize,
    purged: &mut [u64],
    worklist: &mut [u32],
) -> Result<usize, RetractError> {
    purged[..words].fill(0);
    let mut tail = 0usize;
    let wl_capacity = worklist.len();
    for w in 0..words {
        let mut bits = del_mask[w];
        while bits != 0 {
            let lane = bits.trailing_zeros() as usize;
            let f = w * 64 + lane;
            if f < facts {
                purged[w] |= 1u64 << lane;
                let slot = worklist
                    .get_mut(tail)
                    .ok_or(RetractError::WorklistCapacity {
                        capacity: wl_capacity,
                        facts,
                    })?;
                *slot = f as u32;
                tail += 1;
            }
            bits &= bits - 1;
        }
    }
    Ok(tail)
}

struct FinishRevert<'a> {
    derived_deps: &'a [u64],
    del_mask: &'a [u64],
    alt_support: &'a [u32],
    facts: usize,
    purged: &'a [u64],
    keep: &'a mut [u64],
    base: u32,
    out: &'a mut [u32],
}

/// keep = static SWAR keep pass AND-ed with !purged, then compaction.
fn finish_revert(args: FinishRevert<'_>) -> Result<u32, RetractError> {
    let FinishRevert {
        derived_deps,
        del_mask,
        alt_support,
        facts,
        purged,
        keep,
        base,
        out,
    } = args;
    let words = derived_deps.len();
    let keep = &mut keep[..words];
    try_keep_mask_swar(derived_deps, del_mask, alt_support, facts, keep)?;
    for w in 0..words {
        keep[w] &= !purged[w];
    }
    try_compact_lanes(keep, base, out)
}

/// Map a reverted commit delta onto the coordinate frame: `delta_facts`
/// (the fact coordinates the reverted commit introduced) set bits in
/// `del_mask`. Revert(commit-delta) -> delete-set projection; idempotent
/// bit-OR per coordinate.
///
/// Wrapper: coordinates outside `del_mask` are skipped (never a panic);
/// use [`try_project_delta_roots`] to refuse them with a typed error.
pub fn project_delta_roots(delta_facts: &[u32], del_mask: &mut [u64]) {
    for &f in delta_facts {
        if let Some(w) = del_mask.get_mut((f as usize) / 64) {
            *w |= 1u64 << (f as usize % 64);
        }
    }
}

/// Typed form: validates every coordinate BEFORE mutating `del_mask`
/// (all-or-nothing), refusing with [`RetractError::IndexOutOfRange`].
pub fn try_project_delta_roots(
    delta_facts: &[u32],
    del_mask: &mut [u64],
) -> Result<(), RetractError> {
    let bound = del_mask
        .len()
        .checked_mul(64)
        .ok_or(RetractError::Overflow)?;
    if let Some(&bad) = delta_facts.iter().find(|&&f| f as usize >= bound) {
        return Err(RetractError::IndexOutOfRange {
            index: bad as usize,
            bound,
        });
    }
    project_delta_roots(delta_facts, del_mask);
    Ok(())
}

/// Full-recompute scalar ORACLE (court referee): rounds-based mask
/// propagation to the least fixpoint; no CSR, no BFS, no shared state
/// with the fast path. Same least fixpoint as dred::cascade_oracle.
/// Fills `out` (capacity >= words*64+1) with surviving coordinates and
/// returns the count. Fixed 4096-word arena: facts <= 262,144.
///
/// Wrapper: any input violation yields 0 survivors (never a panic); use
/// [`try_cascade_oracle_rounds`] for the typed error.
pub fn cascade_oracle_rounds(
    derived_deps: &[u64],
    del_mask: &[u64],
    alt_support: &[u32],
    facts: usize,
    edges: &[(u32, u32)],
    out: &mut [u32],
) -> u32 {
    try_cascade_oracle_rounds(derived_deps, del_mask, alt_support, facts, edges, out).unwrap_or(0)
}

/// Typed oracle: validates lengths, arena width, and every edge endpoint
/// up front; refuses with [`RetractError`] instead of panicking.
pub fn try_cascade_oracle_rounds(
    derived_deps: &[u64],
    del_mask: &[u64],
    alt_support: &[u32],
    facts: usize,
    edges: &[(u32, u32)],
    out: &mut [u32],
) -> Result<u32, RetractError> {
    let words = derived_deps.len();
    if words > ORACLE_ARENA_WORDS {
        return Err(RetractError::ArenaExceeded {
            words,
            max: ORACLE_ARENA_WORDS,
        });
    }
    if del_mask.len() != words {
        return Err(mismatch("del_mask", words, del_mask.len()));
    }
    if alt_support.len() < facts {
        return Err(mismatch("alt_support", facts, alt_support.len()));
    }
    if facts > words * 64 {
        return Err(RetractError::IndexOutOfRange {
            index: facts,
            bound: words * 64,
        });
    }
    for (i, &(p, d)) in edges.iter().enumerate() {
        if p as usize >= facts || d as usize >= facts {
            return Err(RetractError::EdgeOutOfRange {
                edge_index: i,
                endpoint: u32::max(p, d),
                facts,
            });
        }
    }
    let mut arena = [0u64; ORACLE_ARENA_WORDS];
    let purged = &mut arena[..words];
    for f in 0..facts {
        if del_mask[f / 64] & (1u64 << (f % 64)) != 0 {
            purged[f / 64] |= 1u64 << (f % 64);
        }
    }
    loop {
        let mut changed = false;
        for &(p, d) in edges {
            if purged[p as usize / 64] & (1u64 << (p % 64)) != 0
                && purged[d as usize / 64] & (1u64 << (d % 64)) == 0
                && alt_support[d as usize] == 0
            {
                purged[d as usize / 64] |= 1u64 << (d % 64);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut karena = [0u64; ORACLE_ARENA_WORDS];
    let keep = &mut karena[..words];
    try_keep_mask_swar(derived_deps, del_mask, alt_support, facts, keep)?;
    for w in 0..words {
        keep[w] &= !purged[w];
    }
    try_compact_lanes(keep, 0, out)
}

/// ANTI-PHANTOM INTEGRITY (post-retraction): an orphan derivation is a
/// SURVIVING derived fact whose EVERY derivation parent was purged (it
/// survives on nothing). Returns (orphan_count, first_orphan_coord);
/// (0, u32::MAX) is the law. Takes the raw edge list (court corpus sizes;
/// production callers would lease a reverse CSR).
///
/// Fail-closed legacy form of [`try_count_orphans`]: on any validation
/// error it returns `(u32::MAX, 0)` (a loud, nonzero orphan count) so a
/// forged input can never read as the clean `(0, u32::MAX)` law.
pub fn count_orphans(
    keep: &[u64],
    derived_deps: &[u64],
    alt_support: &[u32],
    edges: &[(u32, u32)],
    facts: usize,
) -> (u32, u32) {
    try_count_orphans(keep, derived_deps, alt_support, edges, facts).unwrap_or((u32::MAX, 0))
}

/// Typed form of [`count_orphans`]: validates every external length and
/// every edge endpoint before indexing (no panic on hostile input).
pub fn try_count_orphans(
    keep: &[u64],
    derived_deps: &[u64],
    alt_support: &[u32],
    edges: &[(u32, u32)],
    facts: usize,
) -> Result<(u32, u32), RetractError> {
    let words = facts.checked_add(63).ok_or(RetractError::Overflow)? / 64;
    if keep.len() < words {
        return Err(mismatch("keep", words, keep.len()));
    }
    if derived_deps.len() < words {
        return Err(mismatch("derived_deps", words, derived_deps.len()));
    }
    if alt_support.len() < facts {
        return Err(mismatch("alt_support", facts, alt_support.len()));
    }
    for &(p, d) in edges {
        for ep in [p, d] {
            if ep as usize >= facts {
                return Err(RetractError::IndexOutOfRange {
                    index: ep as usize,
                    bound: facts,
                });
            }
        }
    }
    let bit = |m: &[u64], f: usize| -> bool {
        m.get(f / 64).is_some_and(|w| w & (1u64 << (f % 64)) != 0)
    };
    let mut orphans = 0u32;
    let mut first = u32::MAX;
    for f in 0..facts {
        // An alt-supported survivor is LEGAL (rescued by its alternative
        // derivation), never an orphan; only an alt-less survivor with no
        // alive parent survives on nothing.
        let alt = alt_support.get(f).copied().unwrap_or(0);
        if !bit(keep, f) || !bit(derived_deps, f) || alt != 0 {
            continue;
        }
        let any_parent_alive = edges
            .iter()
            .any(|&(p, d)| d as usize == f && bit(keep, p as usize));
        if !any_parent_alive {
            orphans = orphans.checked_add(1).ok_or(RetractError::Overflow)?;
            if first == u32::MAX {
                first = u32::try_from(f).map_err(|_| RetractError::Overflow)?;
            }
        }
    }
    Ok((orphans, first))
}

/// MUTANT (court-only, doc-hidden): anti-vacuity witness for GIT-11.
/// Identical to [`revert_cascade`] except ONE cascade step is SUPPRESSED:
/// the fixpoint loop runs only its FIRST round. On a chain corpus this
/// leaves transitive dependents unpurged — injected orphan derivations
/// the integrity driver must report as typed
/// [`RetractError::OrphanDerivation`].
// CSR cascade lease takes 11 slice/scalar parameters by design; do not
// refactor the public hot-path signature.
#[allow(clippy::too_many_arguments)]
pub fn revert_cascade_mutant_one_step(
    derived_deps: &[u64],
    del_mask: &[u64],
    alt_support: &[u32],
    facts: usize,
    counts: &[u32],
    adj: &[u32],
    purged: &mut [u64],
    keep: &mut [u64],
    worklist: &mut [u32],
    base: u32,
    out: &mut [u32],
) -> Result<u32, RetractError> {
    let words = derived_deps.len();
    check_revert_inputs(RevertInputs {
        derived_deps,
        del_mask,
        alt_support,
        facts,
        counts,
        adj,
        purged,
        keep,
        worklist,
    })?;
    let tail = seed_roots(del_mask, facts, words, purged, worklist)?;
    // THE SUPPRESSED STEP: exactly one cascade round, no fixpoint loop.
    let _ = cascade_step(alt_support, counts, adj, purged, worklist, 0, tail)?;
    finish_revert(FinishRevert {
        derived_deps,
        del_mask,
        alt_support,
        facts,
        purged,
        keep,
        base,
        out,
    })
}
