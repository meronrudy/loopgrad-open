pub mod fixtures;
pub mod summary;

#[cfg(test)]
mod tests {
    use crate::fixtures::{event_fixture_digest, legacy_fixture_digest, ScenarioSize};
    use crate::summary::{BenchmarkMetric, BenchmarkSummary, RunMetadata};

    #[test]
    fn event_fixtures_are_deterministic_for_same_seed() {
        for size in ScenarioSize::all() {
            let left = event_fixture_digest(size);
            let right = event_fixture_digest(size);
            assert_eq!(left, right, "event fixture drift for {}", size.as_str());
        }
    }

    #[test]
    fn legacy_fixtures_are_deterministic_for_same_seed() {
        for size in ScenarioSize::all() {
            let left = legacy_fixture_digest(size);
            let right = legacy_fixture_digest(size);
            assert_eq!(left, right, "legacy fixture drift for {}", size.as_str());
        }
    }

    #[test]
    fn summary_normalization_and_digest_are_stable() {
        let mut summary = BenchmarkSummary {
            run: RunMetadata {
                generated_at_utc: "2026-03-08T00:00:00Z".to_string(),
                rustc: "rustc 1.0.0".to_string(),
                profile: "bench".to_string(),
                mode: "quick".to_string(),
            },
            scenario_ids: vec![
                "medium".to_string(),
                "small".to_string(),
                "small".to_string(),
            ],
            metrics: vec![
                BenchmarkMetric {
                    tool: "criterion".to_string(),
                    benchmark: "core_query".to_string(),
                    scenario: "small".to_string(),
                    metric: "ns_per_iter".to_string(),
                    unit: "ns/op".to_string(),
                    value: 20.0,
                },
                BenchmarkMetric {
                    tool: "criterion".to_string(),
                    benchmark: "core_query".to_string(),
                    scenario: "small".to_string(),
                    metric: "ops_per_sec".to_string(),
                    unit: "ops/s".to_string(),
                    value: 50_000_000.0,
                },
            ],
            notes: vec!["z-note".to_string(), "a-note".to_string()],
        };

        summary.normalize();
        let digest_a = summary.digest();

        let mut reordered = BenchmarkSummary {
            run: summary.run.clone(),
            scenario_ids: vec!["small".to_string(), "medium".to_string()],
            metrics: vec![summary.metrics[1].clone(), summary.metrics[0].clone()],
            notes: vec!["a-note".to_string(), "z-note".to_string()],
        };
        reordered.normalize();
        let digest_b = reordered.digest();

        assert_eq!(summary, reordered);
        assert_eq!(digest_a, digest_b);
    }
}
