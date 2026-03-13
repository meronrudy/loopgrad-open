use std::collections::BTreeMap;

use lg_core::Store;
use lg_demo::{load_fixture, to_event_input, DemoSummary, EventFixture};

pub fn run_demo() -> DemoSummary {
    let fixture: EventFixture = load_fixture("event_kernel_basic.json");
    let mut store = Store::new();
    store.register_demo_schemas();

    for event in &fixture.events {
        store
            .ingest(to_event_input(event))
            .expect("fixture event ingest should succeed");
    }

    let mut replay_at = store.replay_at(fixture.replay.at);
    let mut replay_at_ids = Vec::new();
    for _ in 0..fixture.replay.take {
        if let Some(event) = replay_at.next_event() {
            replay_at_ids.push(format!("e{}", event.event_id.0));
        }
    }

    let mut replay_from_start = store.replay_from_start();
    let mut replay_up_to_boundary_ids = Vec::new();
    let mut no_post_t_leakage = true;
    while let Some(event) = replay_from_start.next_event() {
        if event.input.ts_ns > fixture.replay.boundary {
            no_post_t_leakage = true;
            break;
        }
        replay_up_to_boundary_ids.push(format!("e{}", event.event_id.0));
    }

    let mut counts = BTreeMap::new();
    counts.insert("ingested_events".to_string(), fixture.events.len() as u64);
    counts.insert("replay_take_count".to_string(), replay_at_ids.len() as u64);
    counts.insert(
        "boundary_replay_count".to_string(),
        replay_up_to_boundary_ids.len() as u64,
    );

    let mut id_lists = BTreeMap::new();
    id_lists.insert("replay_at_ids".to_string(), replay_at_ids);
    id_lists.insert(
        "replay_up_to_boundary_ids".to_string(),
        replay_up_to_boundary_ids,
    );

    let mut flags = BTreeMap::new();
    flags.insert("no_post_t_leakage".to_string(), no_post_t_leakage);

    DemoSummary {
        demo_name: "replay_cursor_basic".to_string(),
        counts,
        id_lists,
        stats_by_type: BTreeMap::new(),
        flags,
        negative_path: None,
        canonical_digest: String::new(),
    }
    .with_digest()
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
        let expected = expected_summary(&fixture.expected_summaries, "replay_cursor_basic");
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
