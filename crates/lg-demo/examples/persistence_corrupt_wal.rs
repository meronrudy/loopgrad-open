use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use lg_core::Store;
use lg_demo::{load_fixture, to_event_input, DemoSummary, EventFixture};
use lg_io::{read_wal_records, WalWriter};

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

    let wal_path = temp_path("corrupt", "wal");
    {
        let mut wal = WalWriter::open(&wal_path).expect("wal should open");
        for event in &fixture.events {
            let record = store
                .ingest(to_event_input(event))
                .expect("fixture event ingest should succeed");
            wal.append(&record).expect("wal append should succeed");
        }
    }

    let metadata = fs::metadata(&wal_path).expect("wal metadata should be readable");
    let truncated_len = metadata.len().saturating_sub(7);
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&wal_path)
        .expect("wal open for truncate should succeed");
    file.set_len(truncated_len)
        .expect("wal truncation should succeed");

    let corruption_detected = read_wal_records(&wal_path).is_err();

    let mut counts = BTreeMap::new();
    counts.insert("written_records".to_string(), fixture.events.len() as u64);

    let mut flags = BTreeMap::new();
    flags.insert("corruption_detected".to_string(), corruption_detected);

    let summary = DemoSummary {
        demo_name: "persistence_corrupt_wal".to_string(),
        counts,
        id_lists: BTreeMap::new(),
        stats_by_type: BTreeMap::new(),
        flags,
        negative_path: Some(if corruption_detected {
            "wal_corruption_detected".to_string()
        } else {
            "wal_corruption_not_detected".to_string()
        }),
        canonical_digest: String::new(),
    }
    .with_digest();

    let _ = fs::remove_file(&wal_path);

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
        let expected = expected_summary(&fixture.expected_summaries, "persistence_corrupt_wal");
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
