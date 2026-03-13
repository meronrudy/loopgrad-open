use criterion::{black_box, criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion};
use lg_bench::fixtures::{
    build_legacy_sdk, legacy_scenario, selected_scenarios_from_env, ScenarioSize,
};
use loopgrad_core::{EdgeQuery, FoundationSdk};
use std::time::Duration;

fn bench_legacy(c: &mut Criterion) {
    let scenarios = selected_scenarios_from_env(&[ScenarioSize::Small, ScenarioSize::Medium]);
    let mut group = c.benchmark_group("criterion_legacy");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(100));
    group.measurement_time(Duration::from_millis(250));

    for size in scenarios {
        let scenario = legacy_scenario(size);
        let commands = scenario.commands.clone();

        group.bench_with_input(
            BenchmarkId::new("legacy_ingest", size.as_str()),
            &size,
            |b, _| {
                b.iter_batched(
                    FoundationSdk::new,
                    |mut sdk| {
                        for command in &commands {
                            sdk.ingest(command.clone())
                                .expect("legacy command should ingest");
                        }
                        black_box(sdk.store().edge_count())
                    },
                    BatchSize::SmallInput,
                )
            },
        );

        let sdk = build_legacy_sdk(size);
        let query = EdgeQuery {
            relation: scenario.query.relation.clone(),
            node_id: scenario.query.node_id,
            at: scenario.query.at,
            limit: scenario.query.limit,
        };
        let neighbors_label = scenario.neighbors_label.clone();
        let neighbors_at = scenario.neighbors_at;

        group.bench_with_input(
            BenchmarkId::new("legacy_query", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| black_box(sdk.query(&query)));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("legacy_neighbors", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| {
                    black_box(
                        sdk.neighbors_by_label(&neighbors_label, neighbors_at)
                            .expect("neighbors query should succeed"),
                    )
                });
            },
        );
    }

    group.finish();
}

criterion_group!(benches, bench_legacy);
criterion_main!(benches);
