use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use lg_bench::fixtures::{event_scenario, selected_scenarios_from_env, ScenarioSize};
use lg_core::Store;
use std::time::Duration;

fn bench_types(c: &mut Criterion) {
    let scenarios = selected_scenarios_from_env(&[ScenarioSize::Small, ScenarioSize::Medium]);
    let mut group = c.benchmark_group("criterion_types");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(100));
    group.measurement_time(Duration::from_millis(250));

    for size in scenarios {
        let scenario = event_scenario(size);
        let sample_event = scenario.events[scenario.events.len() / 2].clone();

        let mut hash_store = Store::new();
        hash_store.register_demo_schemas();
        let record = hash_store
            .ingest(sample_event.clone())
            .expect("sample event should ingest for hash benchmark");

        group.bench_with_input(
            BenchmarkId::new("canonical_hash", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| black_box(record.compute_hash_hex()));
            },
        );

        let mut schema_store = Store::new();
        schema_store.register_demo_schemas();
        let schema_name = sample_event.event_type.clone();
        let vertices_len = sample_event.vertices.len();
        let attrs = sample_event.attrs.clone();

        group.bench_with_input(
            BenchmarkId::new("schema_validate", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| {
                    schema_store
                        .schemas
                        .validate(&schema_name, vertices_len, &attrs)
                        .expect("fixture schema validation should pass")
                })
            },
        );
    }

    group.finish();
}

criterion_group!(benches, bench_types);
criterion_main!(benches);
