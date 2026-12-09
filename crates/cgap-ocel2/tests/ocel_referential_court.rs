//! OCEL REFERENTIAL COURT (lane L-CGAP-N15, draft S11): IEEE OCEL 2.0
//! multi-object causal integrity over the REAL cgap-ocel2 projection.
//!
//! Chicago law: real receipt chain, real sealed blocks, real license,
//! real Arrow batches; assert final projected state; no mocks; no
//! sleeps. `unwrap`/`expect` are lawful at the test tier only.
//!
//! HONEST SCOPING (disclosed, do not soften):
//! 1. THE CRATE HAS NO POST-PROJECTION REFERENTIAL VALIDATOR.
//!    `Ocel2Projector::project` runs the REAL chain verify (spoliation
//!    gate) but never checks that emitted e2o object ids resolve into
//!    the emitted objects table. The court therefore carries the
//!    fail-closed referential check itself (`validate`), per the lane
//!    contract. The `ocel_flat` SQL view would silently JOIN-away a
//!    dangling id (inner join), never refuse it.
//! 2. THE CRATE EMITS NO O2O TABLE AND NO LEASE OBJECTS (`Ocel2Tables`
//!    is events/objects/e2o only). The court derives the OCEL 2.0 o2o
//!    relation — a `derived_from` lineage chain over the four REAL
//!    file objects plus a `consumes_lease` qualifier edge — and the
//!    lease objects from REAL projected fields (the objects table's
//!    `object_id` rows and `lease_id` column), never from fixture
//!    inputs alone.
//! 3. "DEPTH 4" is pinned as: the lineage chain visits 4 DISTINCT
//!    object nodes over 3 `derived_from` edges (head -> tail walk).

use cgap_arrow::batch::{Batch, Column};
use cgap_ffi::receipt_chain::RingReceiptChain;
use cgap_ocel2::{FileIdentity, LeaseWitness, Ocel2Projector, Ocel2Tables};
use cgap_p28::attestation::{P28LicenseAttestation, ATTESTATION_VERSION, FLAG_ROOT, LICENSE_MAGIC};
use cgap_parquet::footer::SealedBlock;
use cgap_parquet::mmap_writer::{SlabView, StaticPageBuffer};
use std::collections::{BTreeMap, BTreeSet};

/// The REAL license record the chain is minted and verified under
/// (sibling-court fixture law; never a stub).
fn root_license() -> P28LicenseAttestation {
    P28LicenseAttestation {
        license_magic: LICENSE_MAGIC,
        version: ATTESTATION_VERSION,
        attestation_flags: FLAG_ROOT,
        safe_harbor_ceiling_cents: 1_000_000_000,
        origin_authority_digest: [7u8; 32],
        upstream_receipt: [0u8; 32],
    }
}

/// n REAL sealed blocks appended into a real `RingReceiptChain` (the
/// sibling-court fixture; blocks are `'static`-leaked per the bounded
/// court-fixture lifetime law, host/test tier).
fn fixture(
    n: usize,
) -> (
    RingReceiptChain,
    Vec<&'static SealedBlock<'static>>,
) {
    let mut chain = RingReceiptChain::new();
    let mut blocks: Vec<&'static SealedBlock<'static>> = Vec::new();
    for i in 0..n {
        let buf: &'static mut StaticPageBuffer<65_536> =
            Box::leak(Box::new(StaticPageBuffer::<65_536>::new()));
        let lane_data: [u32; 4] = [
            i as u32,
            ((i + 1) % 256) as u32,
            ((i + 2) % 256) as u32,
            ((i + 3) % 256) as u32,
        ];
        let mut writer = buf.writer();
        writer
            .write_slab(&SlabView {
                lanes: &[&lane_data[..]],
                rows: 4,
                bits: 8,
            })
            .expect("fixture slab writes");
        let sealed: &'static SealedBlock<'static> =
            Box::leak(Box::new(writer.seal(None).expect("fixture seal")));
        chain.append(sealed, &root_license()).expect("fixture append");
        blocks.push(sealed);
    }
    (chain, blocks)
}

/// Five witnesses: events 0..3 carry four DISTINCT real file
/// identities (the lineage nodes F1..F4); event 4 carries none.
fn witnesses() -> Vec<LeaseWitness> {
    vec![
        LeaseWitness {
            lease_id: 7000,
            file: Some(FileIdentity {
                dev: 0x1000_0001,
                ino: 0x101,
            }),
        },
        LeaseWitness {
            lease_id: 7001,
            file: Some(FileIdentity {
                dev: 0x1000_0002,
                ino: 0x102,
            }),
        },
        LeaseWitness {
            lease_id: 7002,
            file: Some(FileIdentity {
                dev: 0x1000_0003,
                ino: 0x103,
            }),
        },
        LeaseWitness {
            lease_id: 7003,
            file: Some(FileIdentity {
                dev: 0x1000_0004,
                ino: 0x104,
            }),
        },
        LeaseWitness {
            lease_id: 7099,
            file: None,
        },
    ]
}

/// Read a Utf8 column as owned strings (test-tier reader).
fn utf8_col(b: &Batch, col: &str) -> Vec<String> {
    match b.get(col) {
        Some(Column::Utf8(c)) => (0..b.row_count())
            .map(|i| String::from_utf8(c.row(i).to_vec()).expect("utf8 column"))
            .collect(),
        _ => panic!("column {col} missing or not Utf8"),
    }
}

/// Read a UInt64 column as owned values (test-tier reader).
fn u64_col(b: &Batch, col: &str) -> Vec<u64> {
    match b.get(col) {
        Some(Column::UInt64(c)) => c.values().to_vec(),
        _ => panic!("column {col} missing or not UInt64"),
    }
}

/// The assembled OCEL 2.0 document: REAL projected tables verbatim
/// plus court-derived o2o/lease relations grounded in projected state.
#[derive(Clone)]
struct OcelDoc {
    /// events.event_id column (chain ordinals, emission order — the
    /// logical sort key, NOT a wall clock).
    event_ids: Vec<u64>,
    /// The document's object universe: projected object ids PLUS the
    /// derived lease objects (`lease:<id>`).
    object_ids: BTreeSet<String>,
    /// (event_id, object_id, qualifier): projected rows verbatim plus
    /// the derived event-0 lease participation edge.
    e2o: Vec<(u64, String, String)>,
    /// (source, target, qualifier): court-derived over REAL object ids.
    o2o: Vec<(String, String, String)>,
}

/// Assemble the document over the REAL projection. Every derived
/// relation cites a REAL projected field: lease objects come from the
/// objects table's `lease_id` column; the lineage chain runs over the
/// emitted `file:<dev>:<ino>` object ids; the `consumes_lease` edge
/// names the lease id read from the event-0 witness object's row.
fn assemble(t: &Ocel2Tables) -> OcelDoc {
    let event_ids = u64_col(&t.events, "event_id");
    let obj_ids = utf8_col(&t.objects, "object_id");
    let lease_col = u64_col(&t.objects, "lease_id");

    let mut object_ids: BTreeSet<String> = obj_ids.iter().cloned().collect();

    // Derived lease objects: the DISTINCT real lease ids.
    let lease_universe: BTreeSet<u64> = lease_col.iter().copied().collect();
    for l in &lease_universe {
        object_ids.insert(format!("lease:{l}"));
    }

    // REAL file object ids in emission order (lineage nodes F1..F4).
    let file_ids: Vec<String> = obj_ids
        .iter()
        .filter(|o| o.starts_with("file:"))
        .cloned()
        .collect();
    assert_eq!(file_ids.len(), 4, "fixture must mint 4 distinct file objects");

    // The REAL lease id bound to the event-0 witness object, read from
    // its objects-table row (not from the witness fixture).
    let f0_row = obj_ids
        .iter()
        .position(|o| o == &file_ids[0])
        .expect("event-0 witness object row");
    let l0 = lease_col[f0_row];

    // E2O: projected rows verbatim + event 0's THIRD participation.
    let ev_col = u64_col(&t.e2o, "event_id");
    let eobj_col = utf8_col(&t.e2o, "object_id");
    let eq_col = utf8_col(&t.e2o, "qualifier");
    let mut e2o: Vec<(u64, String, String)> = (0..t.e2o.row_count())
        .map(|i| (ev_col[i], eobj_col[i].clone(), eq_col[i].clone()))
        .collect();
    e2o.push((event_ids[0], format!("lease:{l0}"), "consumes_lease".to_string()));

    // O2O: derived_from lineage chain over the real file objects, plus
    // the consumes_lease qualifier edge (source = the real F1 object,
    // target = the real lease id from F1's objects-table row).
    let mut o2o: Vec<(String, String, String)> = file_ids
        .windows(2)
        .map(|w| (w[0].clone(), w[1].clone(), "derived_from".to_string()))
        .collect();
    o2o.push((file_ids[0].clone(), format!("lease:{l0}"), "consumes_lease".to_string()));

    OcelDoc {
        event_ids,
        object_ids,
        e2o,
        o2o,
    }
}

/// The court's fail-closed referential refusal (typed per class; the
/// crate ships no such validator — disclosure 1 in the module docs).
#[derive(Clone, Debug, PartialEq, Eq)]
enum ReferentialRefusal {
    /// An E2O edge names an event absent from the events table.
    DanglingE2OEvent { event_id: u64 },
    /// An E2O edge names an object absent from the object universe.
    DanglingE2OObject { event_id: u64, object_id: String },
    /// An O2O edge endpoint is absent from the object universe.
    DanglingO2OEndpoint { index: usize, endpoint: String },
    /// The event sort key is not a strict total order (duplicate or
    /// non-increasing key).
    EventKeyNotTotal { key: u64 },
}

/// THE REFERENTIAL GATE (fail-closed): every e2o reference resolves on
/// BOTH sides, every o2o endpoint resolves, and the event sort key is
/// a strict total order. Any unresolved reference is a typed refusal,
/// never a silent skip.
fn validate(doc: &OcelDoc) -> Result<(), ReferentialRefusal> {
    // (1) E2O resolves on both sides.
    let events: BTreeSet<u64> = doc.event_ids.iter().copied().collect();
    for &(ev, ref obj, _) in &doc.e2o {
        if !events.contains(&ev) {
            return Err(ReferentialRefusal::DanglingE2OEvent { event_id: ev });
        }
        if !doc.object_ids.contains(obj) {
            return Err(ReferentialRefusal::DanglingE2OObject {
                event_id: ev,
                object_id: obj.clone(),
            });
        }
    }
    // (2) O2O endpoints resolve.
    for (i, (src, dst, _)) in doc.o2o.iter().enumerate() {
        for endpoint in [src, dst] {
            if !doc.object_ids.contains(endpoint) {
                return Err(ReferentialRefusal::DanglingO2OEndpoint {
                    index: i,
                    endpoint: endpoint.clone(),
                });
            }
        }
    }
    // (3) Sort-key totality: distinct keys, strictly increasing in
    // emission (chain-ordinal) order — emission order IS key order.
    let mut prev: Option<u64> = None;
    for &k in &doc.event_ids {
        if let Some(p) = prev {
            if k <= p {
                return Err(ReferentialRefusal::EventKeyNotTotal { key: k });
            }
        }
        prev = Some(k);
    }
    Ok(())
}

/// Walk the `derived_from` lineage from `head` through the o2o edges.
/// Bounded by the edge count (a cycle panics the court instead of
/// spinning — no sleep, no unbounded loop).
fn lineage_walk(doc: &OcelDoc, head: &str) -> Vec<String> {
    let succ: BTreeMap<&str, &str> = doc
        .o2o
        .iter()
        .filter(|(_, _, q)| q == "derived_from")
        .map(|(a, b, _)| (a.as_str(), b.as_str()))
        .collect();
    let mut cur = head;
    let mut walked = vec![head.to_string()];
    while let Some(&next) = succ.get(cur) {
        assert!(
            walked.len() <= doc.o2o.len(),
            "lineage walk unbounded (cycle in derived_from edges)"
        );
        walked.push(next.to_string());
        cur = next;
    }
    walked
}

/// LAW PINNED (IEEE OCEL 2.0 referential completeness + total order on
/// the logical sort key): over the REAL projection of a 5-link receipt
/// chain, (a) the crate's own three tables are ALREADY referentially
/// complete with no derived rows added; (b) every e2o reference
/// resolves on both sides and every o2o endpoint resolves in the
/// assembled document; (c) the four REAL file objects form a
/// `derived_from` lineage chain of depth 4 (4 distinct nodes, 3
/// edges, walk F1 -> F4); (d) the event-0 witness consumes its REAL
/// lease through a `consumes_lease` qualifier edge and event 0 carries
/// exactly 3 object participations over 3 distinct objects; (e) event
/// ordering is TOTAL on event_id (the chain ordinal — NOT a wall
/// clock, src/lib.rs:17-21): distinct keys, strictly increasing, and
/// sorted == emitted.
#[test]
fn multi_object_document_is_referentially_complete() {
    let (chain, blocks) = fixture(5);
    let ws = witnesses();
    let t = Ocel2Projector::project(&chain, &blocks, &root_license(), &ws)
        .expect("pristine chain must project");

    // (a) PROJECTED-ONLY completeness: the crate's own tables, before
    // any court-derived rows exist.
    let proj_objs: BTreeSet<String> = utf8_col(&t.objects, "object_id").into_iter().collect();
    let proj_ev: BTreeSet<u64> = u64_col(&t.events, "event_id").into_iter().collect();
    let pev = u64_col(&t.e2o, "event_id");
    let pobj = utf8_col(&t.e2o, "object_id");
    for i in 0..t.e2o.row_count() {
        assert!(
            proj_objs.contains(&pobj[i]),
            "projected e2o row {i} dangles in the objects table"
        );
        assert!(
            proj_ev.contains(&pev[i]),
            "projected e2o row {i} dangles on the event side"
        );
    }

    let doc = assemble(&t);

    // (b) The court's referential gate passes the REAL document.
    assert_eq!(
        validate(&doc),
        Ok(()),
        "the REAL assembled document must be referentially complete"
    );

    // (d) Event 0: exactly 3 object participations, 3 DISTINCT
    // objects, 3 distinct qualifiers, one of them the consumes_lease
    // edge naming the REAL witness lease 7000.
    let e0: Vec<&(u64, String, String)> = doc
        .e2o
        .iter()
        .filter(|(ev, _, _)| *ev == doc.event_ids[0])
        .collect();
    assert_eq!(e0.len(), 3, "event 0 must carry 3 object participations");
    assert_eq!(
        e0.iter().map(|(_, o, _)| o).collect::<BTreeSet<_>>().len(),
        3,
        "the 3 participations must name 3 distinct objects"
    );
    let quals: BTreeSet<&str> = e0.iter().map(|(_, _, q)| q.as_str()).collect();
    assert_eq!(
        quals,
        BTreeSet::from(["committed_block", "witness", "consumes_lease"]),
    );
    assert!(
        doc.e2o.contains(&(0u64, "lease:7000".to_string(), "consumes_lease".to_string())),
        "the consumes_lease e2o edge must carry the REAL witness lease id"
    );

    // (c) Lineage chain depth 4 over REAL file objects: walk F1 -> F4
    // visits exactly 4 distinct nodes over exactly 3 derived_from
    // edges.
    let f1 = format!("file:{}:{}", 0x1000_0001, 0x101);
    let f4 = format!("file:{}:{}", 0x1000_0004, 0x104);
    let walked = lineage_walk(&doc, &f1);
    assert_eq!(walked.len(), 4, "lineage chain depth is 4 distinct nodes");
    assert_eq!(walked.last().map(String::as_str), Some(f4.as_str()), "walk ends at F4");
    assert_eq!(
        walked.iter().collect::<BTreeSet<_>>().len(),
        4,
        "lineage nodes are distinct"
    );
    assert_eq!(
        doc.o2o.iter().filter(|(_, _, q)| q == "derived_from").count(),
        3,
        "exactly 3 derived_from edges (a chain, no extras)"
    );
    // The consumes_lease o2o edge exists and is grounded in the REAL
    // lease column: F1 -> lease:7000.
    assert!(
        doc.o2o.contains(&(
            f1.clone(),
            "lease:7000".to_string(),
            "consumes_lease".to_string()
        )),
        "the consumes_lease o2o edge must bind the REAL witness lease"
    );

    // (e) Total order on the sort key, asserted directly.
    let mut sorted = doc.event_ids.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, doc.event_ids, "emission order IS sort-key order");
    assert_eq!(
        doc.event_ids.iter().collect::<BTreeSet<_>>().len(),
        doc.event_ids.len(),
        "sort keys are distinct"
    );
}

/// LAW PINNED (IEEE OCEL 2.0 referential completeness is REFUSE-CLOSED,
/// never silently JOINed away): the pristine REAL document passes the
/// court gate (always-refusing would be a vacuous gate), then three
/// mutations each flip it to a TYPED refusal — a dangling e2o object
/// id, a dangling o2o endpoint, and a swapped event sort key (every
/// reference still resolves, but the order stops being a strict total
/// order). The refusals name the offending reference.
#[test]
fn mutated_dangling_reference_is_refused() {
    let (chain, blocks) = fixture(5);
    let ws = witnesses();
    let t = Ocel2Projector::project(&chain, &blocks, &root_license(), &ws)
        .expect("pristine chain must project");
    let doc = assemble(&t);

    // Negative control: the pristine document passes (a validator that
    // refuses everything is a vacuous gate, not a pass).
    assert_eq!(validate(&doc), Ok(()));

    // MUTATION A: an e2o object id -> dangling "file:999:999".
    let mut a = doc.clone();
    a.e2o[1].1 = "file:999:999".to_string();
    assert_eq!(
        validate(&a),
        Err(ReferentialRefusal::DanglingE2OObject {
            event_id: 0,
            object_id: "file:999:999".to_string(),
        }),
        "a dangling e2o object id must be a typed refusal"
    );

    // MUTATION B: an o2o endpoint -> dangling "lease:424242".
    let mut b = doc.clone();
    b.o2o[0].1 = "lease:424242".to_string();
    assert_eq!(
        validate(&b),
        Err(ReferentialRefusal::DanglingO2OEndpoint {
            index: 0,
            endpoint: "lease:424242".to_string(),
        }),
        "a dangling o2o endpoint must be a typed refusal"
    );

    // MUTATION C: swap the sort keys of events 2 and 3 — every
    // reference still resolves (no dangling row; the events set is
    // unchanged) but the order is no longer a strict total order, so
    // ONLY the ordering gate may refuse.
    let mut c = doc.clone();
    c.event_ids.swap(2, 3);
    assert_eq!(
        validate(&c),
        Err(ReferentialRefusal::EventKeyNotTotal { key: 2 }),
        "a non-monotonic sort key must be a typed refusal (order not total)"
    );
}
