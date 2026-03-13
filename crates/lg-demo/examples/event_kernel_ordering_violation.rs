use std::collections::BTreeMap;

use lg_core::{CoreError, Store};
use lg_demo::{load_fixture, to_event_input, DemoSummary, EventOrderingFixture};

pub fn run_demo() -> DemoSummary {
    let fixture: EventOrderingFixture = load_fixture("event_kernel_invalid_order.json");
    let mut store = Store::new();
    store.register_demo_schemas();

    let mut accepted_event_ids = Vec::new();
    let mut negative_path = None;

    for event in &fixture.events {
        match store.ingest(to_event_input(event)) {
            Ok(record) => accepted_event_ids.push(format!("e{}", record.event_id.0)),
            Err(CoreError::OrderingViolation) => {
                negative_path = Some("ordering_violation".to_string());
                break;
            }
            Err(_) => {
                negative_path = Some("unexpected_core_error".to_string());
                break;
            }
        }
    }

    let mut counts = BTreeMap::new();
    counts.insert("attempted_events".to_string(), fixture.events.len() as u64);
    counts.insert(
        "accepted_events".to_string(),
        accepted_event_ids.len() as u64,
    );

    let mut id_lists = BTreeMap::new();
    id_lists.insert("accepted_event_ids".to_string(), accepted_event_ids);

    let stats_by_type = store
        .stats_by_type()
        .into_iter()
        .map(|(k, v)| (k, v as u64))
        .collect();

    let mut flags = BTreeMap::new();
    flags.insert(
        "violation_rejected".to_string(),
        negative_path.as_deref() == Some("ordering_violation"),
    );

    DemoSummary {
        demo_name: "event_kernel_ordering_violation".to_string(),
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
    use lg_demo::{assert_summary_matches, load_fixture, EventOrderingFixture};

    #[test]
    fn summary_matches_contract_fixture() {
        let fixture: EventOrderingFixture = load_fixture("event_kernel_invalid_order.json");
        let actual = run_demo();
        assert_summary_matches(&fixture.expected_summary, &actual);
    }

    #[test]
    fn summary_is_deterministic_across_runs() {
        let a = run_demo();
        let b = run_demo();
        assert_summary_matches(&a, &b);
    }
}
