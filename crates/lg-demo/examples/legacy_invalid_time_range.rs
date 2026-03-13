use std::collections::BTreeMap;

use lg_demo::{load_fixture, DemoSummary, LegacyFixture};
use loopgrad_core::{EdgeCommand, FoundationSdk};

pub fn run_demo() -> DemoSummary {
    let fixture: LegacyFixture = load_fixture("legacy_temporal_graph.json");
    let mut sdk = FoundationSdk::new();

    let edge = &fixture.invalid_edge;
    let command = EdgeCommand::new(
        edge.relation.clone(),
        edge.source_labels.clone(),
        edge.target_labels.clone(),
        edge.valid_from,
    )
    .with_valid_to(edge.valid_to)
    .with_attributes(edge.attributes.clone().into_iter().collect());

    let result = sdk.ingest(command);
    let invalid_range_rejected = result.is_err();

    let mut counts = BTreeMap::new();
    counts.insert(
        "accepted_edges".to_string(),
        sdk.store().edge_count() as u64,
    );

    let mut flags = BTreeMap::new();
    flags.insert("invalid_range_rejected".to_string(), invalid_range_rejected);

    DemoSummary {
        demo_name: "legacy_invalid_time_range".to_string(),
        counts,
        id_lists: BTreeMap::new(),
        stats_by_type: BTreeMap::new(),
        flags,
        negative_path: Some(if invalid_range_rejected {
            "invalid_temporal_range".to_string()
        } else {
            "unexpected_success".to_string()
        }),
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
    use lg_demo::{assert_summary_matches, expected_summary, load_fixture, LegacyFixture};

    #[test]
    fn summary_matches_contract_fixture() {
        let fixture: LegacyFixture = load_fixture("legacy_temporal_graph.json");
        let expected = expected_summary(&fixture.expected_summaries, "legacy_invalid_time_range");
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
