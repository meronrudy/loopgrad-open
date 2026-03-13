use std::collections::BTreeMap;

use lg_core::{CoreError, Query, Store};
use lg_demo::{load_fixture, to_event_input, DemoSummary, EventFixture};

pub fn run_demo() -> DemoSummary {
    let fixture: EventFixture = load_fixture("event_kernel_basic.json");
    let mut store = Store::new();
    store.register_demo_schemas();

    let mut ingested_event_ids = Vec::new();
    for event in &fixture.events {
        let record = store
            .ingest(to_event_input(event))
            .expect("fixture event ingest should succeed");
        ingested_event_ids.push(format!("e{}", record.event_id.0));
    }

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
    let query_result = store.query(&query);
    let query_result_ids: Vec<String> = query_result
        .events
        .iter()
        .map(|event| format!("e{}", event.event_id.0))
        .collect();

    let mut replay_at = store.replay_at(fixture.replay.at);
    let mut replay_at_ids = Vec::new();
    for _ in 0..fixture.replay.take {
        if let Some(event) = replay_at.next_event() {
            replay_at_ids.push(format!("e{}", event.event_id.0));
        }
    }

    let mut replay_from_start = store.replay_from_start();
    let mut replay_up_to_boundary_ids = Vec::new();
    while let Some(event) = replay_from_start.next_event() {
        if event.input.ts_ns > fixture.replay.boundary {
            break;
        }
        replay_up_to_boundary_ids.push(format!("e{}", event.event_id.0));
    }

    let negative_path = match store.ingest(to_event_input(&fixture.invalid_event)) {
        Err(CoreError::Schema(_)) => Some("schema_error".to_string()),
        Err(_) => Some("unexpected_core_error".to_string()),
        Ok(_) => Some("unexpected_success".to_string()),
    };

    let mut counts = BTreeMap::new();
    counts.insert("schema_count".to_string(), fixture.schema_count);
    counts.insert("ingested_events".to_string(), fixture.events.len() as u64);
    counts.insert(
        "query_result_count".to_string(),
        query_result_ids.len() as u64,
    );
    counts.insert("replay_take_count".to_string(), replay_at_ids.len() as u64);
    counts.insert(
        "boundary_replay_count".to_string(),
        replay_up_to_boundary_ids.len() as u64,
    );

    let mut id_lists = BTreeMap::new();
    id_lists.insert("ingested_event_ids".to_string(), ingested_event_ids);
    id_lists.insert("query_result_ids".to_string(), query_result_ids);
    id_lists.insert("replay_at_ids".to_string(), replay_at_ids);
    id_lists.insert(
        "replay_up_to_boundary_ids".to_string(),
        replay_up_to_boundary_ids,
    );

    let stats_by_type = store
        .stats_by_type()
        .into_iter()
        .map(|(k, v)| (k, v as u64))
        .collect();

    let mut flags = BTreeMap::new();
    flags.insert(
        "invalid_event_rejected".to_string(),
        negative_path.as_deref() == Some("schema_error"),
    );

    DemoSummary {
        demo_name: "event_kernel_basic".to_string(),
        counts,
        id_lists,
        stats_by_type,
        flags,
        negative_path,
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
        let expected = expected_summary(&fixture.expected_summaries, "event_kernel_basic");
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
