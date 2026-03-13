use crate::{Query, Store};
use indexmap::IndexMap;
use lg_types::{AttrValue, EventInput, SourceId, VertexId};

#[test]
fn deterministic_hash_is_stable_for_same_input() {
    let mut store = Store::new();
    store.register_demo_schemas();

    let mk = || EventInput {
        ts_ns: 10,
        source_id: SourceId(1),
        source_seq_no: 1,
        event_type: "collision_warning".into(),
        vertices: vec![VertexId(7), VertexId(9)],
        attrs: IndexMap::from([("distance_m".into(), AttrValue::F64(0.42))]),
    };

    let a = store.ingest(mk()).unwrap();
    let b = store.ingest(mk()).unwrap();
    assert_ne!(a.event_id.0, b.event_id.0);
    assert_ne!(a.canonical_hash_hex, b.canonical_hash_hex);
    assert_eq!(a.compute_hash_hex(), a.canonical_hash_hex);
}

#[test]
fn query_by_vertex_and_type_works() {
    let mut store = Store::new();
    store.register_demo_schemas();

    store
        .ingest(EventInput {
            ts_ns: 100,
            source_id: SourceId(1),
            source_seq_no: 1,
            event_type: "swarm_contact".into(),
            vertices: vec![VertexId(1), VertexId(2), VertexId(3)],
            attrs: IndexMap::new(),
        })
        .unwrap();

    store
        .ingest(EventInput {
            ts_ns: 200,
            source_id: SourceId(1),
            source_seq_no: 2,
            event_type: "swarm_contact".into(),
            vertices: vec![VertexId(3), VertexId(4)],
            attrs: IndexMap::new(),
        })
        .unwrap();

    let q = Query {
        start_ns: Some(0),
        end_ns: Some(150),
        event_type: Some("swarm_contact".into()),
        contains: vec![VertexId(1)],
    };

    let res = store.query(&q);
    assert_eq!(res.events.len(), 1);
    assert_eq!(res.events[0].ts_ns, 100);
}

#[test]
fn replay_cursor_seeks_to_timestamp() {
    let mut store = Store::new();
    store.register_demo_schemas();

    for (ts, seq) in [(10, 1), (20, 2), (30, 3)] {
        store
            .ingest(EventInput {
                ts_ns: ts,
                source_id: SourceId(1),
                source_seq_no: seq,
                event_type: "swarm_contact".into(),
                vertices: vec![VertexId(1), VertexId(2)],
                attrs: IndexMap::new(),
            })
            .unwrap();
    }

    let mut cursor = store.replay_at(20);
    let ev = cursor.next_event().expect("event should exist");
    assert_eq!(ev.input.ts_ns, 20);
    assert_eq!(cursor.state_len(), 2);
}

#[test]
fn ordering_violation_is_rejected() {
    let mut store = Store::new();
    store.register_demo_schemas();

    store
        .ingest(EventInput {
            ts_ns: 20,
            source_id: SourceId(2),
            source_seq_no: 1,
            event_type: "swarm_contact".into(),
            vertices: vec![VertexId(1), VertexId(2)],
            attrs: IndexMap::new(),
        })
        .unwrap();

    let err = store
        .ingest(EventInput {
            ts_ns: 10,
            source_id: SourceId(1),
            source_seq_no: 1,
            event_type: "swarm_contact".into(),
            vertices: vec![VertexId(1), VertexId(2)],
            attrs: IndexMap::new(),
        })
        .unwrap_err();

    assert!(err.to_string().contains("ordering"));
}
