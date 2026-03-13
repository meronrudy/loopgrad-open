#[cfg(feature = "callgrind")]
use iai_callgrind::{library_benchmark, library_benchmark_group, main};
#[cfg(feature = "callgrind")]
use lg_bench::fixtures::{build_event_store, event_scenario, ScenarioSize};
#[cfg(feature = "callgrind")]
use lg_core::{Query, Store};
#[cfg(feature = "callgrind")]
use lg_types::EventRecord;
#[cfg(feature = "callgrind")]
use once_cell::sync::Lazy;

#[cfg(feature = "callgrind")]
static CORE_STORE: Lazy<Store> = Lazy::new(|| build_event_store(ScenarioSize::Medium));
#[cfg(feature = "callgrind")]
static CORE_QUERY: Lazy<Query> =
    Lazy::new(|| event_scenario(ScenarioSize::Medium).query_type_contains);
#[cfg(feature = "callgrind")]
static REPLAY_TS: Lazy<u64> = Lazy::new(|| event_scenario(ScenarioSize::Medium).replay_at);
#[cfg(feature = "callgrind")]
static SAMPLE_RECORD: Lazy<EventRecord> = Lazy::new(|| CORE_STORE.record_at(CORE_STORE.len() / 2));

#[cfg(feature = "callgrind")]
#[library_benchmark]
fn canonical_hash_kernel() -> usize {
    SAMPLE_RECORD.compute_hash_hex().len()
}

#[cfg(feature = "callgrind")]
#[library_benchmark]
fn schema_validate_kernel() -> bool {
    CORE_STORE
        .schemas
        .validate(
            &SAMPLE_RECORD.input.event_type,
            SAMPLE_RECORD.input.vertices.len(),
            &SAMPLE_RECORD.input.attrs,
        )
        .is_ok()
}

#[cfg(feature = "callgrind")]
#[library_benchmark]
fn core_query_filter_kernel() -> usize {
    CORE_STORE.query(&CORE_QUERY).events.len()
}

#[cfg(feature = "callgrind")]
#[library_benchmark]
fn replay_step_kernel() -> u64 {
    let mut cursor = CORE_STORE.replay_at(*REPLAY_TS);
    let mut sum = 0_u64;
    for _ in 0..16 {
        if let Some(event) = cursor.next_event() {
            sum = sum.wrapping_add(event.event_id.0);
        }
    }
    sum
}

#[cfg(feature = "callgrind")]
#[library_benchmark]
fn wal_encode_decode_kernel() -> usize {
    let bytes = bincode::serialize(&*SAMPLE_RECORD).expect("serialize record");
    let decoded: EventRecord = bincode::deserialize(&bytes).expect("deserialize record");
    decoded.input.vertices.len()
}

#[cfg(feature = "callgrind")]
library_benchmark_group!(
    name = kernels;
    benchmarks =
        canonical_hash_kernel,
        schema_validate_kernel,
        core_query_filter_kernel,
        replay_step_kernel,
        wal_encode_decode_kernel
);

#[cfg(feature = "callgrind")]
main!(library_benchmark_groups = kernels);

#[cfg(not(feature = "callgrind"))]
fn main() {
    eprintln!("skipped: enable lg-bench/callgrind feature to run iai-callgrind benchmarks");
}
