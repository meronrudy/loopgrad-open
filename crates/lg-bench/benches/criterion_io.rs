use criterion::{black_box, criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion};
use lg_bench::fixtures::{
    build_event_store, collect_records, selected_scenarios_from_env, write_wal_for_records,
    ScenarioSize,
};
use lg_io::{read_wal_records, restore_store, write_store_snapshot, WalWriter};
use std::time::Duration;

fn bench_io(c: &mut Criterion) {
    let scenarios = selected_scenarios_from_env(&[ScenarioSize::Small, ScenarioSize::Medium]);
    let mut group = c.benchmark_group("criterion_io");
    group.sample_size(10);
    group.warm_up_time(Duration::from_millis(100));
    group.measurement_time(Duration::from_millis(250));

    for size in scenarios {
        let store = build_event_store(size);
        let records = collect_records(&store);

        group.bench_with_input(
            BenchmarkId::new("wal_append", size.as_str()),
            &size,
            |b, _| {
                b.iter_batched(
                    || tempfile::tempdir().expect("tempdir"),
                    |dir| {
                        let path = dir.path().join("events.wal");
                        let mut writer = WalWriter::open(&path).expect("open wal");
                        for record in &records {
                            writer.append(record).expect("append wal");
                        }
                        black_box(std::fs::metadata(path).expect("wal metadata").len())
                    },
                    BatchSize::SmallInput,
                )
            },
        );

        let wal_dir = tempfile::tempdir().expect("wal benchmark tempdir");
        let wal_path = wal_dir.path().join("read_events.wal");
        write_wal_for_records(&wal_path, &records);

        group.bench_with_input(
            BenchmarkId::new("wal_read", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| black_box(read_wal_records(&wal_path).expect("read wal records")));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("snapshot_write", size.as_str()),
            &size,
            |b, _| {
                b.iter_batched(
                    || tempfile::tempdir().expect("tempdir"),
                    |dir| {
                        let path = dir.path().join("store.snapshot.json");
                        write_store_snapshot(&path, &store).expect("write snapshot");
                        black_box(std::fs::metadata(path).expect("snapshot metadata").len())
                    },
                    BatchSize::SmallInput,
                )
            },
        );

        let snapshot_dir = tempfile::tempdir().expect("snapshot benchmark tempdir");
        let snapshot_path = snapshot_dir.path().join("restore.snapshot.json");
        write_store_snapshot(&snapshot_path, &store).expect("snapshot write should succeed");

        group.bench_with_input(
            BenchmarkId::new("snapshot_restore", size.as_str()),
            &size,
            |b, _| {
                b.iter(|| {
                    let restored =
                        restore_store(&snapshot_path).expect("restore snapshot should pass");
                    black_box(restored.len())
                })
            },
        );

        black_box(wal_dir);
        black_box(snapshot_dir);
    }

    group.finish();
}

criterion_group!(benches, bench_io);
criterion_main!(benches);
