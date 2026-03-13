use std::collections::BTreeMap;

use lg_core::{CoreError, Store};
use lg_demo::{load_fixture, to_event_input, DemoSummary, EventFixture, EventFixtureEvent};
use serde_json::json;

fn invalid_attr_event(base: &EventFixtureEvent) -> EventFixtureEvent {
    let mut event = base.clone();
    event
        .attrs
        .insert("distance_m".to_string(), json!("invalid"));
    event
}

pub fn run_demo() -> DemoSummary {
    let fixture: EventFixture = load_fixture("event_kernel_basic.json");
    let mut store = Store::new();
    store.register_demo_schemas();

    for event in &fixture.events {
        store
            .ingest(to_event_input(event))
            .expect("fixture event ingest should succeed");
    }

    let mismatch_event = fixture
        .events
        .iter()
        .find(|event| event.event_type == "collision_warning")
        .expect("fixture must contain collision_warning event");

    let mismatch_result = store.ingest(to_event_input(&invalid_attr_event(mismatch_event)));
    let negative_path = match mismatch_result {
        Err(CoreError::Schema(_)) => Some("attr_type_mismatch".to_string()),
        Err(_) => Some("unexpected_core_error".to_string()),
        Ok(_) => Some("unexpected_success".to_string()),
    };

    let stats_by_type = store
        .stats_by_type()
        .into_iter()
        .map(|(k, v)| (k, v as u64))
        .collect::<BTreeMap<_, _>>();

    let mut counts = BTreeMap::new();
    counts.insert("schema_count".to_string(), fixture.schema_count);
    counts.insert("ingested_events".to_string(), fixture.events.len() as u64);
    counts.insert("event_type_count".to_string(), stats_by_type.len() as u64);

    let mut id_lists = BTreeMap::new();
    id_lists.insert(
        "event_types".to_string(),
        stats_by_type.keys().cloned().collect::<Vec<_>>(),
    );

    let mut flags = BTreeMap::new();
    flags.insert(
        "attr_type_mismatch_rejected".to_string(),
        negative_path.as_deref() == Some("attr_type_mismatch"),
    );

    DemoSummary {
        demo_name: "multi_schema_attrs".to_string(),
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
        let expected = expected_summary(&fixture.expected_summaries, "multi_schema_attrs");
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
