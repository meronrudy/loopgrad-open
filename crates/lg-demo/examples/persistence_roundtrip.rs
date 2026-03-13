use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use lg_core::{Query, Store};
use lg_demo::{load_fixture, to_event_input, DemoSummary, EventFixture};
use lg_io::{read_wal_records, restore_store, write_store_snapshot, WalWriter};

fn temp_path(stem: &str, ext: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "loopgrad_demo_{}_{}_{}.{}",
        stem,
        std::process::id(),
        id,
        ext
    ));
    path
}

pub fn run_demo() -> DemoSummary {
    let fixture: EventFixture = load_fixture("event_kernel_basic.json");
    let mut store = Store::new();
    store.register_demo_schemas();

    let wal_path = temp_path("roundtrip", "wal");
    let snapshot_path = temp_path("roundtrip", "json");
    let mut wal = WalWriter::open(&wal_path).expect("wal should open");

    for event in &fixture.events {
        let record = store
            .ingest(to_event_input(event))
            .expect("fixture event ingest should succeed");
        wal.append(&record).expect("wal append should succeed");
    }

    write_store_snapshot(&snapshot_path, &store).expect("snapshot write should succeed");
    let restored = restore_store(&snapshot_path).expect("snapshot restore should succeed");

    let query = Query {
        start_ns: fixture.query.start_ns,
        end_ns: fixture.query.end_ns,
        event_type: fixture.query.event_type.clone(),
        contains: fixture
            .query
            .contains
            .iter()
            .copied()
            .map(lg_types::VertexId)
            .collect(),
    };

    let before = store.query(&query);
    let after = restored.query(&query);
    let before_ids: Vec<String> = before
        .events
        .iter()
        .map(|event| format!("e{}", event.event_id.0))
        .collect();
    let after_ids: Vec<String> = after
        .events
        .iter()
        .map(|event| format!("e{}", event.event_id.0))
        .collect();

    let wal_records = read_wal_records(&wal_path).expect("wal should read back");

    let mut counts = BTreeMap::new();
    counts.insert("original_event_count".to_string(), store.len() as u64);
    counts.insert("restored_event_count".to_string(), restored.len() as u64);
    counts.insert("wal_record_count".to_string(), wal_records.len() as u64);

    let mut id_lists = BTreeMap::new();
    id_lists.insert("query_before_ids".to_string(), before_ids.clone());
    id_lists.insert("query_after_ids".to_string(), after_ids.clone());

    let stats_by_type = store
        .stats_by_type()
        .into_iter()
        .map(|(k, v)| (k, v as u64))
        .collect();

    let mut flags = BTreeMap::new();
    flags.insert(
        "equivalent".to_string(),
        before_ids == after_ids && store.len() == restored.len(),
    );

    let summary = DemoSummary {
        demo_name: "persistence_roundtrip".to_string(),
        counts,
        id_lists,
        stats_by_type,
        flags,
        negative_path: None,
        canonical_digest: String::new(),
    }
    .with_digest();

    let _ = fs::remove_file(&wal_path);
    let _ = fs::remove_file(&snapshot_path);

    summary
}

fn main() {
    let summary = run_demo();
    println!(
        "{}",
        serde_json::to_string_pretty(&summary).expect("summary should serialize")
    );
}

#[cfg(test)]
mod tests {
    use super::run_demo;
    use lg_demo::{assert_summary_matches, expected_summary, load_fixture, EventFixture};

    #[test]
    fn summary_matches_contract_fixture() {
        let fixture: EventFixture = load_fixture("event_kernel_basic.json");
        let expected = expected_summary(&fixture.expected_summaries, "persistence_roundtrip");
        let actual = run_demo();
        assert_summary_matches(&expected, &actual);
    }

    #[test]
    fn summary_is_deterministic_across_runs() {
        let a = run_demo();
        let b = run_demo();
        assert_summary_matches(&a, &b);
    }
}
