// W127 regression (v26.11.27): the body-pad zeroing in the fb emitters
// (`ipc.rs` `emit_fb_inner`, shared by `emit_fb`, `emit_verified_fb` and
// `emit_verified_fb_rows`) must bound at `body_at + pad_to(body.len(), al)`
// — the padded body end — never at `body_at + span + body.len()` (the
// METADATA span). Every real 0x0201 schema has metadata span > padded
// body length, so an exact-sized caller panicked (slice index out of
// range) while cgap's own tests masked the defect behind
// `window_len_fb(8192, ..)` oversized scratch.

use cgap_arrow::flatbuf::{Fe, Prec, SchemaEnc, Te};
use cgap_arrow::ipc::{emit_verified_fb_rows, pad_to, read_verified_fb, window_len_fb};

/// A realistic multi-column schema (four columns, like a real 0x0201
/// response): its flatbuffer metadata span far exceeds the padded body of
/// a one-row batch at alignment 64.
fn schema_four_columns() -> SchemaEnc<'static> {
    SchemaEnc {
        little_endian: true,
        fields: &[
            Fe {
                name: "id",
                nullable: false,
                ty: Te::Int {
                    bits: 64,
                    signed: true,
                },
                dict: None,
                meta: &[],
            },
            Fe {
                name: "amount",
                nullable: true,
                ty: Te::Float(Prec::Double),
                dict: None,
                meta: &[],
            },
            Fe {
                name: "flag",
                nullable: true,
                ty: Te::Bool,
                dict: None,
                meta: &[],
            },
            Fe {
                name: "label",
                nullable: true,
                ty: Te::Utf8,
                dict: None,
                meta: &[],
            },
        ],
        meta: &[],
    }
}

/// Exact-sized verified emit with a one-row body (32 bytes, well under
/// the metadata span): two-pass sizing with the public API — emit once
/// into oversized scratch to learn the exact window length, then re-emit
/// into a buffer of EXACTLY that length, the call shape every real
/// producer uses after sizing (and the one that panicked pre-fix).
/// Post-fix: the pad region between body end and EOS is zeroed and the
/// window round-trips through the verified reader.
#[test]
fn w127_exact_length_emit_one_row_pad_bound() {
    let s = schema_four_columns();
    let body = [0u8; 32];
    let mut scratch = vec![0u8; window_len_fb(8192, body.len(), 64)];
    let total = emit_verified_fb_rows(&mut scratch, &s, &body, 64, 1).unwrap();
    assert!(total < scratch.len());
    let mut w = vec![0u8; total];
    let n = emit_verified_fb_rows(&mut w, &s, &body, 64, 1).unwrap();
    assert_eq!(n, total);
    // The pad region between body end and EOS: exactly pad_to(body, 64)
    // bytes, all zero.
    let span = u32::from_le_bytes([w[4], w[5], w[6], w[7]]) as usize;
    let body_at = 8 + span;
    let body_pad = pad_to(body.len(), 64);
    assert_eq!(body_at + body.len() + body_pad + 8, total);
    for (i, b) in w[body_at + body.len()..body_at + body.len() + body_pad]
        .iter()
        .enumerate()
    {
        assert_eq!(*b, 0, "pad byte {i} nonzero");
    }
    // Verified round-trip on the exact-sized window.
    let mut out = [0u8; 4096];
    let r = read_verified_fb(&w, None, &mut out).unwrap();
    assert_eq!(r.body_len, body.len());
    assert_eq!(r.rows, Some(1));
}

/// Same law at the degenerate edge: ZERO rows (empty body). Pre-fix the
/// zeroing bound ran to `body_at + span + 0` — past the window end for
/// any span > 8 — and panicked; post-fix there are no pad bytes to zero
/// and the window round-trips with the `cgap:rows` "0" carrier.
#[test]
fn w127_exact_length_emit_zero_rows_pad_bound() {
    let s = schema_four_columns();
    let body: [u8; 0] = [];
    let mut scratch = vec![0u8; window_len_fb(8192, body.len(), 64)];
    let total = emit_verified_fb_rows(&mut scratch, &s, &body, 64, 0).unwrap();
    let mut w = vec![0u8; total];
    let n = emit_verified_fb_rows(&mut w, &s, &body, 64, 0).unwrap();
    assert_eq!(n, total);
    let mut out = [0u8; 4096];
    let r = read_verified_fb(&w, None, &mut out).unwrap();
    assert_eq!(r.body_len, 0);
    assert_eq!(r.rows, Some(0));
}
