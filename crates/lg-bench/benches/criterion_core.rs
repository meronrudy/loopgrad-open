use criterion::{black_box, criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion};
use lg_bench::fixtures::{
    build_event_store, event_scenario, selected_scenarios_from_env, ScenarioSize,
};
use lg_core::Store;
use std::time::Duration;

fn bench_core(c: &mut Criterion) {
    let scenarios = selected_scenarios_from_env(&[ScenarioSize::Small, ScenarioSize::Medium]);
    let mut group = c.benchmark_group("criterion_core");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(100));
    group.measurement_time(Duration::from_millis(250));

    for size in scenarios {
        let scenario = event_scenario(size);
        let events = scenario.events.clone();

        group.bench_with_input(
            BenchmarkId::new("ingest_all_events", size.as_str()),
            &size,
            |b, _| {
                b.iter_batched(
                    || {
                        let mut store = Store::new();
                        store.register_demo_schemas();
                        store
                    },
                    |mut store| {
                        for event in &events {
                            store
                                .ingest(event.clone())
                                .expect("deterministic benchmark ingest should succeed");
                        }
                        black_box(store.len())
                    },
                    BatchSize::SmallInput,
                )
            },
        );

        let store = build_event_store(size);
        let query_time = scenario.query_time.clone();
        let query_type_contains = scenario.query_type_contains.clone();
        let replay_at = scenario.replay_at;

        group.bench_with_input(
            BenchmarkId::new("query_time_range", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| black_box(store.query(&query_time)));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("query_type_contains", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| black_box(store.query(&query_type_contains)));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("replay_seek_and_step", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| {
                    let mut cursor = store.replay_at(replay_at);
                    let mut seen = 0usize;
                    while seen < 8 && cursor.next_event().is_some() {
                        seen += 1;
                    }
                    black_box(seen)
                });
            },
        );
    }

    group.finish();
}

criterion_group!(benches, bench_core);
criterion_main!(benches);
