//! Caller-side AoQ event tap (PL16 caller-side law, v26.11.3).
//!
//! PL16's law: the tap is CALLER-SIDE — never inside `session.rs`/`step`.
//! Purity law (session.rs law 4: no mutation on refusal) is preserved by
//! construction: refusals emit NOTHING. The caller only calls [`AoqEventTap::tap`]
//! after a `step(&frame)` returns `Ok(())`; on `Err` the caller simply does not
//! tap. This module never touches the session (read-only accessors only) and
//! never mutates it.
//!
//! [`fingerprint()`] is already the 32-byte event payload — the row carries it
//! verbatim (no re-hash), so the OCEL consumer re-derives the chain-ordinal law
//! downstream without a second digest.
//!
//! Wire/layout laws:
//! - Ring shape mirrors `cgap-beam/src/spsc_ring.rs`: power-of-two capacity,
//!   monotonic 64-bit head counter with `& (CAP - 1)` slot masking,
//!   64-byte-aligned rows (false-sharing fence).
//! - Overwrite-on-full with a loud dropped-count accessor: an honest ring
//!   never fakes capacity. `dropped() > 0` means the consumer is losing
//!   events; the conformance court asserts the counter is loud, not silent.
//! - Reserved-zero law: the 20 reserved bytes are always zero on write.
//!
//! Downstream consumer (F5's finding, NOT integrated this lane — task 4):
//! `ggen audit conformance` + `ggen-graph/src/ocel` lifecycle machinery is
//! the designated downstream consumer; [`AoqEventRow`] is its input contract.
//! The `to_ocel_rows()` projection onto cgap-ocel2's event shape is likewise
//! deferred downstream: cgap-ffi does not depend on cgap-ocel2 (keeping the
//! tap dep-free; the projection is a consumer-side adapter over the same
//! rows — ocel2's `event_id = chain-ordinal` law maps 1:1 onto
//! [`AoqEventRow::ordinal`]).
//!
//! [`fingerprint()`]: cgap_aoq::session::Session::fingerprint
//!
//! # A note on concurrency
//! The tap is single-producer by law (one caller loop per session). A reader
//! on another thread may observe a torn `head`-vs-slots window exactly like
//! an SPSC ring's consumer side; the conformance court drives the tap
//! single-threaded (the caller-side law makes this the only lawful shape).

use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicU64, Ordering};

use cgap_aoq::session::{FrameKind, KemSeam, Session};

/// Power-of-two capacity law (compile-time assert in [`AoqEventTap::new`]).
pub const DEFAULT_TAP_CAPACITY: usize = 1024;

/// Row byte width — the frozen wire layout (64 bytes, 64-byte aligned).
pub const AOQ_EVENT_ROW_BYTES: usize = 64;

/// One tapped AoQ session event: the caller-side observation of one accepted
/// `step`, projected onto the frozen 64-byte wire row.
#[repr(C, align(64))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AoqEventRow {
    /// Session frame ordinal after the accepted step (wrapping u32).
    pub ordinal: u32,
    /// `SessionState::id()` AFTER the accepted step (the to-state).
    pub state: u8,
    /// `FrameKind::id()` of the accepted frame.
    pub kind: u8,
    /// Active epoch (RETIRED can never appear: retired frames are refused
    /// by construction and refusals emit nothing).
    pub epoch: u16,
    /// Counted rekey budget used after the accepted step.
    pub budget: u32,
    /// `Session::fingerprint()` after the accepted step — verbatim payload,
    /// no re-hash (PL16: fingerprint IS the event payload).
    pub fingerprint: [u8; 32],
    /// Reserved-zero law: always zero on write; consumers must refuse
    /// nonzero reserved bytes (forward-compat fence).
    pub reserved: [u8; 20],
}

// Layout pin: 4 + 1 + 1 + 2 + 4 + 32 + 20 = 64.
const _: () = assert!(core::mem::size_of::<AoqEventRow>() == AOQ_EVENT_ROW_BYTES);
const _: () = assert!(core::mem::align_of::<AoqEventRow>() == 64);

/// Mint-time event (what `AoqEventTap::tap` consumes). The caller captures
/// it AFTER a successful `step` via [`AoqEvent::mint`]; the tap assigns
/// nothing — every field is observed, never derived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AoqEvent {
    /// See [`AoqEventRow::ordinal`].
    pub ordinal: u32,
    /// See [`AoqEventRow::state`].
    pub state: u8,
    /// See [`AoqEventRow::kind`].
    pub kind: u8,
    /// See [`AoqEventRow::epoch`].
    pub epoch: u16,
    /// See [`AoqEventRow::budget`].
    pub budget: u32,
    /// See [`AoqEventRow::fingerprint`].
    pub fingerprint: [u8; 32],
}

impl AoqEvent {
    /// Mint an event from the post-step session snapshot plus the frame kind
    /// the caller just stepped with.
    ///
    /// CALLER-SIDE LAW: call this ONLY on the `Ok(())` arm of `step`. On
    /// `Err` build nothing — refusals emit nothing (purity + no-mutation-
    /// on-refusal law; the conformance court asserts the count law).
    ///
    /// # Errors
    /// Propagates [`cgap_aoq::session::SessionError::KemRefused`] when the
    /// fingerprint kdf refuses; no zero-sentinel row is ever minted.
    pub fn mint<K: KemSeam>(
        session: &Session<'_, K>,
        kind: FrameKind,
    ) -> Result<Self, cgap_aoq::session::SessionError> {
        Ok(Self {
            ordinal: session.ordinal(),
            state: session.state().id(),
            kind: kind.id(),
            epoch: session.epoch(),
            budget: session.budget_used(),
            fingerprint: session.fingerprint_checked()?,
        })
    }
}

/// Fixed-capacity, overwrite-on-full, append-only event ring (SPSC-style).
///
/// Mirrors `cgap-beam/src/spsc_ring.rs`'s shape: power-of-two capacity
/// (compile-time assert), monotonic 64-bit head with bitwise slot masking,
/// 64-byte-aligned [`AoqEventRow`] slots. Unlike a bounded queue, `tap`
/// NEVER fails: on full it overwrites the oldest row and increments the
/// loud [`AoqEventTap::dropped`] counter.
pub struct AoqEventTap<const CAP: usize = DEFAULT_TAP_CAPACITY> {
    /// Monotonic total-tapped counter; `head & MASK` is the write slot.
    /// SPSC discipline: the producer is the SOLE writer of `head` and of the
    /// slots; no other index exists. The oldest retained sequence is derived
    /// (`head - min(head, CAP)`), so overwrite-on-full never writes a
    /// consumer-visible index.
    head: AtomicU64,
    slots: [UnsafeCell<MaybeUninit<AoqEventRow>>; CAP],
    /// Per-slot seqlock stamp: the sequence a slot currently holds, or `u64::MAX` while the
    /// producer is rewriting it. A reader accepts a row only when the stamp equals the wanted
    /// sequence before AND after the copy, so a full ring still retains CAP rows.
    stamps: [AtomicU64; CAP],
}

impl<const CAP: usize> Default for AoqEventTap<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> AoqEventTap<CAP> {
    /// Construct an empty tap. Compile-time power-of-two capacity law.
    #[must_use]
    pub const fn new() -> Self {
        const {
            assert!(
                CAP.is_power_of_two(),
                "AoqEventTap capacity must be power of two"
            );
        }
        Self {
            head: AtomicU64::new(0),
            slots: [const { UnsafeCell::new(MaybeUninit::uninit()) }; CAP],
            stamps: [const { AtomicU64::new(u64::MAX) }; CAP],
        }
    }

    /// Append one accepted-step event. Overwrite-on-full: never fails.
    ///
    /// CALLER-SIDE LAW (PL16): call only after `step` returned `Ok(())`.
    /// Refusals emit nothing — the caller simply does not call `tap` on the
    /// `Err` arm; nothing in this module compensates for a missed event
    /// because a refusal is not an event.
    pub fn tap(&self, record: &AoqEvent) {
        let row = AoqEventRow {
            ordinal: record.ordinal,
            state: record.state,
            kind: record.kind,
            epoch: record.epoch,
            budget: record.budget,
            fingerprint: record.fingerprint,
            reserved: [0u8; 20],
        };
        let head = self.head.load(Ordering::Relaxed);
        // Ring full: the write below overwrites the oldest row; `dropped()`
        // derives the loss from `head`, so nothing else is written.
        let slot = (head & (CAP as u64 - 1)) as usize;
        self.stamps[slot].store(u64::MAX, Ordering::Relaxed);
        core::sync::atomic::fence(Ordering::Release);
        unsafe {
            (*self.slots[slot].get()).write(row);
        }
        self.stamps[slot].store(head, Ordering::Release);
        self.head.store(head.wrapping_add(1), Ordering::Release);
    }

    /// Total events tapped (monotonic; wraps naturally at u64::MAX).
    #[must_use]
    pub fn total_tapped(&self) -> u64 {
        self.head.load(Ordering::Relaxed)
    }

    /// Events currently retained (<= CAP).
    #[must_use]
    pub fn len(&self) -> usize {
        let head = self.head.load(Ordering::Acquire);
        head.min(CAP as u64) as usize
    }

    /// True when no events are retained.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Events LOST to overwrite-on-full since construction. Loud by law:
    /// nonzero means the consumer is behind, never silently dropped.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        let head = self.head.load(Ordering::Relaxed);
        // total - retained = head - CAP (once the ring has ever been full).
        head.saturating_sub(CAP as u64)
    }

    /// Drain the retained rows in tap order into `out`; returns the copied
    /// count (<= `out.len()` and <= `len()`). Non-destructive: the ring is
    /// untouched (courts replay from a stable snapshot).
    ///
    /// Consumer-side validation (no consumer-writable index exists): after
    /// the copy `head` is re-read, and any row whose slot a concurrent `tap`
    /// may have begun overwriting (`seq + CAP <= head_after`) is discarded,
    /// so a returned row is never torn or from a newer sequence. Returned
    /// rows are a contiguous, in-order suffix of the snapshot.
    #[must_use]
    pub fn drain(&self, out: &mut [AoqEventRow]) -> usize {
        let head = self.head.load(Ordering::Acquire);
        let retained = head.min(CAP as u64);
        let first = head - retained;
        let n = (retained as usize).min(out.len());
        let mut skip = 0usize;
        for (i, dst) in out[..n].iter_mut().enumerate() {
            let seq = first + i as u64;
            let slot = (seq & (CAP as u64 - 1)) as usize;
            let before = self.stamps[slot].load(Ordering::Acquire);
            // SAFETY: the slot was fully written before its stamp was published with Release; a
            // concurrent overwrite by the single producer is detected by the stamp re-check.
            *dst = unsafe { core::ptr::read_volatile((*self.slots[slot].get()).as_ptr()) };
            core::sync::atomic::fence(Ordering::Acquire);
            let after = self.stamps[slot].load(Ordering::Relaxed);
            if before != seq || after != seq {
                // Torn or overwritten: rows up to and including this one are not a lawful
                // snapshot; the returned rows are the in-order suffix after it.
                skip = i + 1;
            }
        }
        if skip > 0 {
            out.copy_within(skip..n, 0);
        }
        n - skip
    }
}

// SAFETY: single-producer (caller-side law); rows are Copy; slot access is
// masked by the monotonic head counter (sole producer-written index).
unsafe impl<const CAP: usize> Sync for AoqEventTap<CAP> {}
