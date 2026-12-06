//! AoS -> SoA transpose for the 64-byte quad record
//! (spec: docs/jira/v26.10.31/23-64b-quad-spec.md Sections 1-4).
//!
//! The interleaved record is the canonical [`crate::layout::Quad64`] (one
//! `#[repr(C, align(64))]` definition, layout.rs lane); this module re-exports
//! it for path compatibility with pre-layout-lane consumers.
//!
//! Branchless-kernel discipline (doc 27 Sections 2-4): the transpose body
//! allocates every output column at exact capacity up front and then writes
//! through raw pointers in a single fixed-trip loop — no `push`/`extend`
//! growth edges, no bounds-checked indexing, no early exits. The only
//! branches remaining in the audited `.text` are (a) loop-latch back-edges
//! for the runtime trip count `len` and (b) the allocator's null-return
//! check feeding `handle_alloc_error` — both non-data-dependent edges,
//! documented remainder (see the audit receipt in the lane report).

use alloc::vec::Vec;
use core::ptr;

/// Interleaved 64-byte quad record — canonical definition lives in
/// [`crate::layout`] (spec Section 1 field table, `#[repr(C, align(64))]`,
/// size/align conformance asserted there, spec Section 2 rule 1). Re-exported
/// here for pre-layout-lane path compatibility (`cgap_arrow::transpose::Quad64`).
pub use crate::layout::Quad64;

/// Columnar projection of a quad stream (spec Section 3), all non-nullable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuadColumns {
    pub s_id: Vec<u32>,
    pub p_id: Vec<u32>,
    pub o_id: Vec<u32>,
    pub g_id: Vec<u32>,
    /// Monotonic nanoseconds, u64 little-endian on the wire (spec Sec. 5).
    pub t_ns: Vec<u64>,
    pub vector_clock: Vec<u32>,
    pub policy_mask: Vec<u32>,
    /// Concatenated inline digests; length is exactly `len * 32` bytes.
    pub digest: Vec<u8>,
}

/// Allocate an EMPTY `Vec<T>` with capacity exactly `len`. Callers write the
/// spare capacity through raw pointers and call `set_len` only after every
/// slot is written; all element types here are plain old data (no drop
/// glue), so an unwound partial fill has no drop obligations. This removes the
/// per-element growth/capacity branch chain that `push`/`extend` inlines
/// into the kernel body (the dominant banned-opcode source in the prior
/// revision).
// B1: now returns an EMPTY Vec at capacity `len`; callers write spare
// capacity through raw pointers and `set_len` only after the full loop.
#[inline]
fn col<T: Copy>(len: usize) -> Vec<T> {
    Vec::with_capacity(len)
}

impl QuadColumns {
    /// SoA -> AoS (exact inverse of [`transpose`]) with release-mode
    /// column-length validation.
    pub fn try_untranspose(&self) -> Result<Vec<Quad64>, UntransposeError> {
        let len = self.s_id.len();
        let cols = [
            ("p_id", self.p_id.len()),
            ("o_id", self.o_id.len()),
            ("g_id", self.g_id.len()),
            ("t_ns", self.t_ns.len()),
            ("vector_clock", self.vector_clock.len()),
            ("policy_mask", self.policy_mask.len()),
        ];
        for (column, actual) in cols {
            if actual != len {
                return Err(UntransposeError::ColumnLenMismatch {
                    column,
                    expected: len,
                    actual,
                });
            }
        }
        let dlen = len.checked_mul(32).ok_or(UntransposeError::LenOverflow)?;
        if self.digest.len() != dlen {
            return Err(UntransposeError::ColumnLenMismatch {
                column: "digest",
                expected: dlen,
                actual: self.digest.len(),
            });
        }

        // Exact-capacity allocation + raw writes: no `vec![elem; len]`
        // (its monomorphized `extend_with` is an in-scope, branchy symbol).
        let mut out: Vec<Quad64> = col(len);
        let sp = self.s_id.as_ptr();
        let pp = self.p_id.as_ptr();
        let op = self.o_id.as_ptr();
        let gp = self.g_id.as_ptr();
        let tp = self.t_ns.as_ptr();
        let vp = self.vector_clock.as_ptr();
        let mp = self.policy_mask.as_ptr();
        let dp = self.digest.as_ptr();
        // Safety: every source pointer has exactly `len` live elements
        // (validated above); `out` has `len` writable slots.
        unsafe {
            let o = out.as_mut_ptr();
            for i in 0..len {
                let r = o.add(i);
                let d = dp.add(i * 32);
                let dst = ptr::addr_of_mut!((*r).inline_digest).cast::<u8>();
                ptr::copy_nonoverlapping(d, dst, 32);
                ptr::addr_of_mut!((*r).s_id).write(*sp.add(i));
                ptr::addr_of_mut!((*r).p_id).write(*pp.add(i));
                ptr::addr_of_mut!((*r).o_id).write(*op.add(i));
                ptr::addr_of_mut!((*r).g_id).write(*gp.add(i));
                ptr::addr_of_mut!((*r).t_ns).write(*tp.add(i));
                ptr::addr_of_mut!((*r).vector_clock).write(*vp.add(i));
                ptr::addr_of_mut!((*r).policy_mask).write(*mp.add(i));
            }
            // Safety (set_len):
            // 1. Capacity: `out` came from `col(len)` =
            //    `Vec::with_capacity(len)`, so len <= capacity.
            // 2. Init: the loop above runs i in 0..len and writes
            //    inline_digest (32 bytes), s_id, p_id, o_id, g_id, t_ns,
            //    vector_clock and policy_mask for every i, so all `len`
            //    records have every named field initialised.
            // 3. Padding: Quad64 is repr(C, align(64)) with fields at
            //    0x00..0x40 and a build-time size_of == 64 assert
            //    (layout.rs), so today it has no padding bytes. Were a
            //    field change to introduce padding, it has no validity
            //    invariant and Quad64 is Copy (no drop glue), so leaving
            //    it uninit is sound provided no reader views Quad64 as
            //    raw initialised bytes: seal/hash/IPC paths must read
            //    named fields (or a layout with zero padding), never
            //    padding.
            out.set_len(len);
        }
        Ok(out)
    }
}

/// Column-length inconsistency reported by [`QuadColumns::try_untranspose`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UntransposeError {
    ColumnLenMismatch {
        column: &'static str,
        expected: usize,
        actual: usize,
    },
    LenOverflow,
}

/// AoS -> SoA transpose. Exact-capacity output columns plus a single
/// fixed-trip write loop over `len`; the loop latch is the only
/// len-derived control edge in the kernel body.
pub fn transpose(aos: &[Quad64]) -> QuadColumns {
    let len = aos.len();
    let mut out = QuadColumns {
        s_id: col(len),
        p_id: col(len),
        o_id: col(len),
        g_id: col(len),
        t_ns: col(len),
        vector_clock: col(len),
        policy_mask: col(len),
        digest: col(len * 32),
    };

    // Safety: `aos` has `len` readable records; every output column has
    // exactly `len` (`len * 32` for digest) writable slots.
    unsafe {
        let src = aos.as_ptr();
        let s = out.s_id.as_mut_ptr();
        let p = out.p_id.as_mut_ptr();
        let o = out.o_id.as_mut_ptr();
        let g = out.g_id.as_mut_ptr();
        let t = out.t_ns.as_mut_ptr();
        let v = out.vector_clock.as_mut_ptr();
        let m = out.policy_mask.as_mut_ptr();
        let d = out.digest.as_mut_ptr();
        for i in 0..len {
            let r = &*src.add(i);
            s.add(i).write(r.s_id);
            p.add(i).write(r.p_id);
            o.add(i).write(r.o_id);
            g.add(i).write(r.g_id);
            t.add(i).write(r.t_ns);
            v.add(i).write(r.vector_clock);
            m.add(i).write(r.policy_mask);
            // Digest is 8-byte aligned (offset 32 in a 64-byte record), so a
            // fixed 4x u64 copy replaces ptr::copy_nonoverlapping — the call
            // form inlines to a memcpy expansion whose remainder check emits
            // a branch (cbz); the fixed copy is straight-line.
            let dw = d.cast::<u64>().add(i * 4);
            let rw = (r as *const Quad64).cast::<u64>().add(4);
            dw.write(*rw);
            dw.add(1).write(*rw.add(1));
            dw.add(2).write(*rw.add(2));
            dw.add(3).write(*rw.add(3));
        }
        out.s_id.set_len(len);
        out.p_id.set_len(len);
        out.o_id.set_len(len);
        out.g_id.set_len(len);
        out.t_ns.set_len(len);
        out.vector_clock.set_len(len);
        out.policy_mask.set_len(len);
        out.digest.set_len(len * 32);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic pseudo-random corpus; no external deps, fixed seed.
    fn corpus(len: usize) -> Vec<Quad64> {
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        (0..len)
            .map(|_| Quad64 {
                s_id: next() as u32,
                p_id: (next() >> 32) as u32,
                o_id: next() as u32,
                g_id: (next() >> 32) as u32,
                t_ns: next(),
                vector_clock: next() as u32,
                policy_mask: (next() >> 32) as u32 & 0x0FFF_FFFF,
                inline_digest: core::array::from_fn(|b| (next() >> (b % 8)) as u8),
            })
            .collect()
    }

    #[test]
    fn size_and_align_are_64() {
        assert_eq!(core::mem::size_of::<Quad64>(), 64);
        assert_eq!(core::mem::align_of::<Quad64>(), 64);
    }

    #[test]
    fn round_trip_random_corpora() {
        for len in [0usize, 1, 2, 3, 4, 5, 7, 8, 13, 31, 64, 257] {
            let aos = corpus(len);
            let cols = transpose(&aos);
            assert_eq!(cols.s_id.len(), len);
            assert_eq!(cols.digest.len(), len * 32);
            assert_eq!(cols.try_untranspose().expect("equal-length columns"), aos);
        }
    }

    #[test]
    fn digest_buffer_len_is_len_times_32() {
        let cols = transpose(&corpus(37));
        assert_eq!(cols.digest.len(), 37 * 32);
        assert_eq!(cols.t_ns.len(), 37);
    }

    #[test]
    fn zero_length_yields_empty_columns() {
        let cols = transpose(&[]);
        assert!(cols.s_id.is_empty());
        assert!(cols.digest.is_empty());
        assert!(cols
            .try_untranspose()
            .expect("equal-length columns")
            .is_empty());
    }

    #[test]
    fn odd_length_remainder_is_correct() {
        let aos = corpus(9);
        let cols = transpose(&aos);
        assert_eq!(cols.s_id[8], aos[8].s_id);
        assert_eq!(cols.t_ns[8], aos[8].t_ns);
        assert_eq!(cols.try_untranspose().expect("equal-length columns"), aos);
    }
}

#[cfg(test)]
mod untranspose_len_tests {
    use super::*;

    fn zero_quad() -> Quad64 {
        // Safety: Quad64 is plain-old-data; all-zero is a valid value.
        unsafe { core::mem::zeroed() }
    }

    #[test]
    fn untranspose_rejects_mismatched_column_lengths() {
        let mut c = transpose(&[zero_quad(); 5]);
        assert!(c.try_untranspose().is_ok());
        c.p_id.pop();
        assert!(matches!(
            c.try_untranspose(),
            Err(UntransposeError::ColumnLenMismatch {
                column: "p_id",
                expected: 5,
                actual: 4
            })
        ));
        let mut d = transpose(&[zero_quad(); 5]);
        d.digest.pop();
        assert!(matches!(
            d.try_untranspose(),
            Err(UntransposeError::ColumnLenMismatch {
                column: "digest",
                expected: 160,
                actual: 159
            })
        ));
    }

    fn mismatch(c: &QuadColumns, column: &'static str, expected: usize, actual: usize) {
        assert_eq!(
            c.try_untranspose(),
            Err(UntransposeError::ColumnLenMismatch {
                column,
                expected,
                actual
            }),
            "column {column}"
        );
    }

    #[test]
    fn each_non_sid_column_too_long_and_too_short() {
        type Grow = fn(&mut QuadColumns);
        type Shrink = fn(&mut QuadColumns);
        let cases: [(&'static str, Grow, Shrink); 6] = [
            (
                "p_id",
                |c| c.p_id.push(0),
                |c| {
                    c.p_id.pop();
                },
            ),
            (
                "o_id",
                |c| c.o_id.push(0),
                |c| {
                    c.o_id.pop();
                },
            ),
            (
                "g_id",
                |c| c.g_id.push(0),
                |c| {
                    c.g_id.pop();
                },
            ),
            (
                "t_ns",
                |c| c.t_ns.push(0),
                |c| {
                    c.t_ns.pop();
                },
            ),
            (
                "vector_clock",
                |c| c.vector_clock.push(0),
                |c| {
                    c.vector_clock.pop();
                },
            ),
            (
                "policy_mask",
                |c| c.policy_mask.push(0),
                |c| {
                    c.policy_mask.pop();
                },
            ),
        ];
        for (name, grow, shrink) in cases {
            let mut c = transpose(&[zero_quad(); 5]);
            grow(&mut c);
            mismatch(&c, name, 5, 6);
            let mut c = transpose(&[zero_quad(); 5]);
            shrink(&mut c);
            mismatch(&c, name, 5, 4);
        }
    }

    #[test]
    fn short_s_id_is_reported_against_the_new_expected_len() {
        // s_id defines `len`; shrinking it makes every other column "too long".
        let mut c = transpose(&[zero_quad(); 5]);
        c.s_id.pop();
        mismatch(&c, "p_id", 4, 5);
    }

    #[test]
    fn digest_too_long_and_too_short() {
        let mut c = transpose(&[zero_quad(); 5]);
        c.digest.push(0);
        mismatch(&c, "digest", 160, 161);
        let mut c = transpose(&[zero_quad(); 5]);
        c.digest.pop();
        mismatch(&c, "digest", 160, 159);
    }

    // LenOverflow is NOT constructible here: it needs s_id.len() > usize::MAX/32
    // while every other column matches that length. Vec<u32> of that length
    // cannot exist (allocation limit isize::MAX bytes), and the six equal-length
    // columns would be required to hold it too. Unreachable without UB, so no
    // court is written rather than a vacuous one.
}
