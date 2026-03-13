use std::collections::BTreeMap;

use lg_demo::{load_fixture, DemoSummary, LegacyFixture};
use loopgrad_core::{EdgeCommand, EdgeQuery, FoundationSdk};

pub fn run_demo() -> DemoSummary {
    let fixture: LegacyFixture = load_fixture("legacy_temporal_graph.json");
    let mut sdk = FoundationSdk::new();

    for edge in &fixture.edges {
        let command = EdgeCommand::new(
            edge.relation.clone(),
            edge.source_labels.clone(),
            edge.target_labels.clone(),
            edge.valid_from,
        )
        .with_valid_to(edge.valid_to)
        .with_attributes(edge.attributes.clone().into_iter().collect());

        sdk.ingest(command)
            .expect("legacy fixture edge ingest should succeed");
    }

    let mut query = EdgeQuery::new();
    if let Some(relation) = &fixture.query.relation {
        query = query.relation(relation.clone());
    }
    if let Some(at) = fixture.query.at {
        query = query.at(at);
    }
    let records = sdk.query(&query);

    let query_edge_ids = records
        .iter()
        .map(|record| format!("h{}", record.id))
        .collect::<Vec<_>>();

    let neighbors = sdk
        .neighbors_by_label(&fixture.neighbors.node_label, fixture.neighbors.at)
        .expect("neighbor query should succeed");

    let mut counts = BTreeMap::new();
    counts.insert("node_count".to_string(), sdk.store().node_count() as u64);
    counts.insert("edge_count".to_string(), sdk.store().edge_count() as u64);
    counts.insert("query_result_count".to_string(), records.len() as u64);
    counts.insert("neighbor_count".to_string(), neighbors.len() as u64);

    let mut id_lists = BTreeMap::new();
    id_lists.insert("query_edge_ids".to_string(), query_edge_ids);
    id_lists.insert("neighbor_labels".to_string(), neighbors.clone());

    let mut flags = BTreeMap::new();
    flags.insert(
        "neighbors_deduplicated".to_string(),
        neighbors.len()
            == neighbors
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
    );

    DemoSummary {
        demo_name: "legacy_temporal_graph_basic".to_string(),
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
    use lg_demo::{assert_summary_matches, expected_summary, load_fixture, LegacyFixture};

    #[test]
    fn summary_matches_contract_fixture() {
        let fixture: LegacyFixture = load_fixture("legacy_temporal_graph.json");
        let expected = expected_summary(&fixture.expected_summaries, "legacy_temporal_graph_basic");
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
