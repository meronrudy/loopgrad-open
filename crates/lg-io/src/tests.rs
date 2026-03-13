use crate::{read_wal_records, restore_store, write_store_snapshot, WalWriter};
use indexmap::IndexMap;
use lg_core::Store;
use lg_types::{AttrValue, EventInput, SourceId, VertexId};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

fn temp_path(stem: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "loopgrad_{}_{}_{}.tmp",
        stem,
        std::process::id(),
        id
    ));
    path
}

fn sample_event(ts: u64, seq: u64) -> EventInput {
    EventInput {
        ts_ns: ts,
        source_id: SourceId(1),
        source_seq_no: seq,
        event_type: "collision_warning".into(),
        vertices: vec![VertexId(10), VertexId(20)],
        attrs: IndexMap::from([("distance_m".into(), AttrValue::F64(0.5))]),
    }
}

#[test]
fn wal_round_trip_reads_records() {
    let wal_path = temp_path("wal");
    let mut store = Store::new();
    store.register_demo_schemas();

    let rec = store.ingest(sample_event(10, 1)).unwrap();
    let mut wal = WalWriter::open(&wal_path).unwrap();
    wal.append(&rec).unwrap();

    let records = read_wal_records(&wal_path).unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].input.ts_ns, 10);

    let _ = fs::remove_file(&wal_path);
}

#[test]
fn snapshot_restore_replays_store() {
    let snap_path = temp_path("snapshot");
    let mut store = Store::new();
    store.register_demo_schemas();

    store.ingest(sample_event(10, 1)).unwrap();
    store.ingest(sample_event(20, 2)).unwrap();

    write_store_snapshot(&snap_path, &store).unwrap();
    let restored = restore_store(&snap_path).unwrap();

    assert_eq!(restored.len(), store.len());
    let _ = fs::remove_file(&snap_path);
}

#[test]
fn wal_truncated_header_is_error() {
    let wal_path = temp_path("wal_truncated_header");
    let mut file = std::fs::File::create(&wal_path).unwrap();
    file.write_all(&[0xAA]).unwrap();
    drop(file);

    let err = read_wal_records(&wal_path).unwrap_err();
    let text = err.to_string().to_lowercase();
    assert!(text.contains("unexpected end") || text.contains("failed to fill whole buffer"));

    let _ = fs::remove_file(&wal_path);
}

#[test]
fn wal_truncated_body_is_error() {
    let wal_path = temp_path("wal_truncated_body");
    let mut file = std::fs::File::create(&wal_path).unwrap();
    file.write_all(&u32::to_le_bytes(8)).unwrap();
    file.write_all(&[1, 2, 3]).unwrap();
    drop(file);

    let err = read_wal_records(&wal_path).unwrap_err();
    let text = err.to_string().to_lowercase();
    assert!(text.contains("unexpected end") || text.contains("failed to fill whole buffer"));

    let _ = fs::remove_file(&wal_path);
}
