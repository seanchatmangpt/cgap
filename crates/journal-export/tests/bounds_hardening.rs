//! W124 hardening courts: forged rows carrier, unbounded sizes, seq
//! overflow. Real temp files / forged bytes; each refusal has a control
//! that still succeeds.

use cgap_arrow::ipc::{self, MetaHeader};
use journal_export::segment_source::{self, crc32_ieee, sha256};
use journal_export::{ExportError, Window, ipc_walk, parquet_sink};
use std::path::PathBuf;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("je_bounds_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

fn window_bytes(body: &[u8], rows: u64) -> Vec<u8> {
    let meta = MetaHeader {
        magic: ipc::MAGIC,
        version: ipc::LAYOUT_VERSION,
        flags: 0,
        schema_digest: [1u8; 32],
        body_len: body.len() as u32,
        alignment: 64,
        seq: 1,
        reserved0: 0,
        header_digest: 0,
        pad_tail: [0; 4],
    };
    let sealed = ipc::seal_meta(meta);
    let mut out = vec![0u8; journal_export::window_len64(body.len())];
    ipc::emit_verified(&mut out, &sealed, body).expect("emit");
    out[104..112].copy_from_slice(&rows.to_le_bytes());
    out
}

fn body16() -> Vec<u8> {
    (0..16u32).flat_map(|v| v.to_le_bytes()).collect()
}

#[test]
fn forged_rows_2_62_plus_k_refused_control_passes() {
    let body = body16();
    let ok = window_bytes(&body, 16);
    assert_eq!(ipc_walk::walk_verified(&ok).expect("control").rows, 16);
    let forged = window_bytes(&body, (1u64 << 62) + 16);
    assert!(matches!(
        ipc_walk::walk_verified(&forged),
        Err(ExportError::BodyLayout { .. })
    ));
}

#[test]
fn expected_body_len_checked() {
    assert_eq!(ipc_walk::expected_body_len(16), Some(64));
    assert_eq!(ipc_walk::expected_body_len(u64::MAX), None);
    assert_eq!(ipc_walk::expected_body_len((1u64 << 62) + 16), None);
}

fn win(rows: u64, body: Vec<u8>) -> Window {
    Window { body, rows, seq: 0, schema_digest: [0; 32] }
}

#[test]
fn export_buffer_cap_refused_control_succeeds() {
    let d = tmp("cap");
    let out = d.join("o.parquet");
    let many: Vec<Window> = (0..16_385).map(|_| win(0, Vec::new())).collect();
    assert!(matches!(
        parquet_sink::export_windows(&many, &["v"], &out),
        Err(ExportError::Io)
    ));
    let one = [win(16, body16())];
    let e = parquet_sink::export_windows(&one, &["v"], &out).expect("control");
    assert_eq!(e.rows, 16);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn summed_rows_overflow_refused() {
    let d = tmp("sum");
    let ws = [win(u64::MAX, Vec::new()), win(1, Vec::new())];
    assert!(matches!(
        parquet_sink::export_windows(&ws, &["v"], &d.join("o.parquet")),
        Err(ExportError::BodyLayout { .. })
    ));
    let _ = std::fs::remove_dir_all(&d);
}

fn frame(seq: u64) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&seq.to_be_bytes());
    b.extend_from_slice(&0i64.to_be_bytes());
    b.extend_from_slice(&1u16.to_be_bytes());
    b.extend_from_slice(&1u16.to_be_bytes());
    b.extend_from_slice(&0u32.to_be_bytes());
    b.extend_from_slice(&0u32.to_be_bytes());
    let crc = crc32_ieee(&b);
    let mut f = Vec::new();
    f.extend_from_slice(b"SMAL");
    f.extend_from_slice(&((b.len() + 4) as u32).to_be_bytes());
    f.extend_from_slice(&b);
    f.extend_from_slice(&crc.to_be_bytes());
    f
}

fn seal_dir(d: &std::path::Path, bin: &[u8]) -> PathBuf {
    let s = d.join("sealed");
    std::fs::create_dir_all(&s).expect("mkdir");
    let p = s.join("a.journal");
    std::fs::write(&p, bin).expect("w");
    let hex: String = sha256(bin).iter().map(|x| format!("{x:02x}")).collect();
    std::fs::write(format!("{}.meta.json", p.display()), format!("{{\"sha256\": \"{hex}\"}}"))
        .expect("w");
    std::fs::write(format!("{}.seal", p.display()), b"s").expect("w");
    p
}

#[test]
fn seq_u64_max_successor_refused_control_passes() {
    let d = tmp("seq");
    let mut bin = frame(u64::MAX - 1);
    bin.extend(frame(u64::MAX));
    let p = seal_dir(&d, &bin);
    assert_eq!(segment_source::read_sealed_segment(&p).expect("control").frames.len(), 2);
    bin.extend(frame(0));
    let p = seal_dir(&d, &bin);
    assert!(matches!(
        segment_source::read_sealed_segment(&p),
        Err(ExportError::SeqRegression { expected: u64::MAX, got: 0 })
    ));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn oversized_journal_and_meta_refused_by_stat() {
    let d = tmp("big");
    let p = seal_dir(&d, &frame(1));
    segment_source::read_sealed_segment(&p).expect("control");
    // sparse files: stat length exceeds the cap, nothing is allocated
    let f = std::fs::OpenOptions::new().write(true).open(&p).expect("open");
    f.set_len(segment_source::MAX_JOURNAL_BYTES + 1).expect("len");
    assert!(matches!(segment_source::read_sealed_segment(&p), Err(ExportError::Io)));
    let p = seal_dir(&d, &frame(1));
    let meta = format!("{}.meta.json", p.display());
    let f = std::fs::OpenOptions::new().write(true).open(&meta).expect("open");
    f.set_len(segment_source::MAX_META_BYTES + 1).expect("len");
    assert!(matches!(segment_source::read_sealed_segment(&p), Err(ExportError::Io)));
    let _ = std::fs::remove_dir_all(&d);
}
