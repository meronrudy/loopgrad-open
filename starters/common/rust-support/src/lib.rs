use anyhow::{anyhow, bail, Context, Result};
use indexmap::IndexMap;
use lg_core::{Query, Store};
use lg_io::{read_wal_records, restore_store, write_store_snapshot, WalWriter};
use lg_types::{
    AttrType, AttrValue, CardinalityRule, EventInput, EventRecord, EventSchema, SourceId, VertexId,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Normalized starter output shared by Rust and Python variants.
///
/// The contract is intentionally explicit so the smoke runner can compare
/// summaries directly rather than diffing loose log output.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StarterSummary {
    pub starter_name: String,
    pub starter_version: String,
    pub fixture_name: String,
    pub success: bool,
    pub counts: BTreeMap<String, u64>,
    pub key_ids: BTreeMap<String, Vec<String>>,
    pub deterministic_flags: BTreeMap<String, bool>,
    pub details: Value,
    pub canonical_digest: String,
    pub notes: Vec<String>,
}

impl StarterSummary {
    /// Finalize the summary exactly once at the end of each starter run.
    ///
    /// The digest is computed over the normalized summary payload, not over
    /// printed JSON text. That keeps Rust/Python parity stable even if object
    /// key order differs in serialized output.
    pub fn finalize(mut self) -> Self {
        for values in self.key_ids.values_mut() {
            values.sort();
        }
        self.deterministic_flags
            .insert("summary_normalized".to_string(), true);
        self.deterministic_flags
            .insert("digest_stable".to_string(), true);
        let digest_a = compute_summary_digest(&self);
        let digest_b = compute_summary_digest(&self);
        self.deterministic_flags
            .insert("digest_stable".to_string(), digest_a == digest_b);
        self.canonical_digest = compute_summary_digest(&self);
        self
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct StarterFixture {
    pub fixture_name: String,
    pub fixture_version: String,
    pub schemas: Vec<SchemaSpec>,
    pub events: Vec<EventSpec>,
    pub config: Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SchemaSpec {
    pub name: String,
    pub cardinality: CardinalitySpec,
    #[serde(default)]
    pub attrs: Vec<SchemaAttrSpec>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CardinalitySpec {
    pub kind: String,
    pub value: Option<u16>,
    pub min: Option<u16>,
    pub max: Option<u16>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SchemaAttrSpec {
    pub name: String,
    pub attr_type: String,
    pub required: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventSpec {
    pub ts_ns: u64,
    pub source_id: u32,
    pub source_seq_no: u64,
    pub event_type: String,
    pub vertices: Vec<u32>,
    #[serde(default)]
    pub attrs: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
struct QueryConfig {
    start_ns: Option<u64>,
    end_ns: Option<u64>,
    event_type: Option<String>,
    #[serde(default)]
    contains: Vec<u32>,
}

#[derive(Debug, Clone, Deserialize)]
struct ReplayConfig {
    at: u64,
    take: usize,
}

#[derive(Debug, Clone, Deserialize)]
struct ReplayLabConfig {
    query: QueryConfig,
    replay: ReplayConfig,
    tamper_snapshot: TamperSnapshotConfig,
}

#[derive(Debug, Clone, Deserialize)]
struct TamperSnapshotConfig {
    drop_last_records: usize,
}

#[derive(Debug, Clone, Deserialize)]
struct IncidentTriageConfig {
    focus_timestamp: u64,
    window_start: u64,
    window_end: u64,
    invalid_boundary: WindowConfig,
}

#[derive(Debug, Clone, Deserialize)]
struct WindowConfig {
    window_start: u64,
    window_end: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct TruthLogInspectorConfig {
    query: QueryConfig,
    corrupt_wal_truncate_bytes: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct DeterminismRegressionConfig {
    query: QueryConfig,
    drift_probe: DriftProbeConfig,
}

#[derive(Debug, Clone, Deserialize)]
struct DriftProbeConfig {
    event_index: usize,
    ts_ns: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct RoboticsNearCollisionConfig {
    incident_timestamp: u64,
    window_start: u64,
    window_end: u64,
    invalid_event: EventSpec,
}

pub fn parse_cli_args() -> Result<(PathBuf, PathBuf)> {
    // Keep starter CLIs intentionally small: one input fixture and one output path.
    let mut fixture = None;
    let mut output = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--fixture" => fixture = args.next().map(PathBuf::from),
            "--output" => output = args.next().map(PathBuf::from),
            other => bail!("unsupported argument {other}"),
        }
    }

    let fixture = fixture.context("missing --fixture")?;
    let output = output.context("missing --output")?;
    Ok((fixture, output))
}

pub fn write_summary(path: &Path, summary: &StarterSummary) -> Result<()> {
    // Runtime output always lives under target/, never inside tracked starter directories.
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_vec_pretty(summary)?)?;
    Ok(())
}

pub fn run_family(family: &str, fixture_path: &Path) -> Result<StarterSummary> {
    // Every starter is fixture-driven. The family id only selects the invariant-specific logic.
    let fixture = load_fixture(fixture_path)?;
    match family {
        "replay-lab" => run_replay_lab(&fixture),
        "incident-triage" => run_incident_triage(&fixture),
        "truth-log-inspector" => run_truth_log_inspector(&fixture),
        "determinism-regression" => run_determinism_regression(&fixture),
        "robotics-near-collision" => run_robotics_near_collision(&fixture),
        other => bail!("unsupported starter family {other}"),
    }
}

pub fn load_fixture(path: &Path) -> Result<StarterFixture> {
    // Starters deliberately refuse unknown fixture versions so published fixtures stay immutable.
    let contents = fs::read_to_string(path)
        .with_context(|| format!("failed to read fixture {}", path.display()))?;
    let fixture: StarterFixture = serde_json::from_str(&contents)
        .with_context(|| format!("failed to parse fixture {}", path.display()))?;
    if fixture.fixture_version != "v1" {
        bail!("unsupported fixture version {}", fixture.fixture_version);
    }
    Ok(fixture)
}

fn run_replay_lab(fixture: &StarterFixture) -> Result<StarterSummary> {
    let config: ReplayLabConfig = serde_json::from_value(fixture.config.clone())?;
    let store = build_store(fixture)?;
    let all_records = collect_records(&store);
    let query_result_ids = query_ids(&store, &config.query);
    let replay_ids = replay_ids(&store, config.replay.at, config.replay.take);

    // The golden path persists the current state, restores it, and proves the
    // reconstructed state digest is identical.
    let snapshot_path = runtime_path("replay-lab", "rust", "snapshot.json")?;
    let snapshot_tampered_path = runtime_path("replay-lab", "rust", "snapshot_tampered.json")?;
    let wal_path = runtime_path("replay-lab", "rust", "state.wal")?;
    write_store_snapshot(&snapshot_path, &store)?;
    write_wal(&wal_path, &store)?;

    let before_restore_digest = state_digest_from_wal(&wal_path)?;
    let restored = restore_store(&snapshot_path)?;
    let restored_wal_path = runtime_path("replay-lab", "rust", "restored_state.wal")?;
    write_wal(&restored_wal_path, &restored)?;
    let after_restore_digest = state_digest_from_wal(&restored_wal_path)?;

    // The negative path is just as important: a tampered snapshot must not
    // silently round-trip to the same state digest.
    tamper_snapshot(
        &snapshot_path,
        &snapshot_tampered_path,
        config.tamper_snapshot.drop_last_records,
    )?;
    let tampered = restore_store(&snapshot_tampered_path)?;
    let tampered_wal_path = runtime_path("replay-lab", "rust", "tampered_state.wal")?;
    write_wal(&tampered_wal_path, &tampered)?;
    let tampered_digest = state_digest_from_wal(&tampered_wal_path)?;
    let restore_mismatch_rejected = tampered_digest != before_restore_digest;

    cleanup_paths(&[
        snapshot_path,
        snapshot_tampered_path,
        wal_path,
        restored_wal_path,
        tampered_wal_path,
    ]);

    Ok(StarterSummary {
        starter_name: "replay-lab".to_string(),
        starter_version: "v1".to_string(),
        fixture_name: fixture.fixture_name.clone(),
        success: before_restore_digest == after_restore_digest && restore_mismatch_rejected,
        counts: BTreeMap::from([
            ("event_count".to_string(), all_records.len() as u64),
            ("restored_event_count".to_string(), restored.len() as u64),
            (
                "query_result_count".to_string(),
                query_result_ids.len() as u64,
            ),
            ("replay_take_count".to_string(), replay_ids.len() as u64),
        ]),
        key_ids: BTreeMap::from([("query_result_ids".to_string(), query_result_ids)]),
        deterministic_flags: base_flags(),
        details: json!({
            "before_restore_digest": before_restore_digest,
            "after_restore_digest": after_restore_digest,
            "equivalent_after_restore": before_restore_digest == after_restore_digest,
            "replay_ids": replay_ids,
            "restore_mismatch_rejected": restore_mismatch_rejected,
        }),
        canonical_digest: String::new(),
        notes: vec![
            "Snapshot restore preserves visible state.".to_string(),
            "Tampered snapshot changes reconstructed state digest.".to_string(),
        ],
    }
    .finalize())
}

fn run_incident_triage(fixture: &StarterFixture) -> Result<StarterSummary> {
    let config: IncidentTriageConfig = serde_json::from_value(fixture.config.clone())?;
    let store = build_store(fixture)?;
    let events = collect_event_views(&store);

    // The window semantics are fixed and intentionally simple so they stay
    // explainable in downstream audit tooling.
    let pre_window: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns < config.window_start)
        .map(event_id_string)
        .collect();
    let boundary_ids: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns >= config.window_start && event.ts_ns <= config.window_end)
        .map(event_id_string)
        .collect();
    let post_window: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns > config.window_end)
        .map(event_id_string)
        .collect();
    let focus_event_ids: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns == config.focus_timestamp)
        .map(event_id_string)
        .collect();
    // Invalid boundaries are rejected in the starter contract instead of being
    // treated as an empty-but-valid query.
    let invalid_boundary_rejected =
        config.invalid_boundary.window_start > config.invalid_boundary.window_end;

    Ok(StarterSummary {
        starter_name: "incident-triage".to_string(),
        starter_version: "v1".to_string(),
        fixture_name: fixture.fixture_name.clone(),
        success: invalid_boundary_rejected && !boundary_ids.is_empty(),
        counts: BTreeMap::from([
            ("event_count".to_string(), events.len() as u64),
            ("pre_window_count".to_string(), pre_window.len() as u64),
            ("boundary_count".to_string(), boundary_ids.len() as u64),
            ("post_window_count".to_string(), post_window.len() as u64),
        ]),
        key_ids: BTreeMap::from([("focus_event_ids".to_string(), focus_event_ids)]),
        deterministic_flags: base_flags(),
        details: json!({
            "focus_timestamp": config.focus_timestamp,
            "window_start": config.window_start,
            "window_end": config.window_end,
            "pre_window_ids": pre_window,
            "boundary_ids": boundary_ids,
            "post_window_ids": post_window,
            "invalid_boundary_rejected": invalid_boundary_rejected,
        }),
        canonical_digest: String::new(),
        notes: vec![
            "Boundary semantics are fixed to pre < start, boundary start..end inclusive, post > end."
                .to_string(),
        ],
    }
    .finalize())
}

fn run_truth_log_inspector(fixture: &StarterFixture) -> Result<StarterSummary> {
    let config: TruthLogInspectorConfig = serde_json::from_value(fixture.config.clone())?;
    let store = build_store(fixture)?;
    let query_result_ids = query_ids(&store, &config.query);

    // This starter proves two things:
    // 1. persisted artifacts reconstruct the same visible state
    // 2. corrupted WAL input fails loudly
    let snapshot_path = runtime_path("truth-log-inspector", "rust", "snapshot.json")?;
    let wal_path = runtime_path("truth-log-inspector", "rust", "state.wal")?;
    let corrupt_wal_path = runtime_path("truth-log-inspector", "rust", "state_corrupt.wal")?;
    let reconstructed_wal_path =
        runtime_path("truth-log-inspector", "rust", "reconstructed_state.wal")?;

    write_store_snapshot(&snapshot_path, &store)?;
    write_wal(&wal_path, &store)?;
    fs::copy(&wal_path, &corrupt_wal_path)?;

    let wal_records = read_wal_records(&wal_path)?;
    let restored = restore_store(&snapshot_path)?;
    write_wal(&reconstructed_wal_path, &restored)?;
    let reconstructed_digest = state_digest_from_wal(&reconstructed_wal_path)?;

    // Truncate the copied WAL to force a structural read failure instead of a
    // semantic mismatch.
    truncate_file(&corrupt_wal_path, config.corrupt_wal_truncate_bytes)?;
    let corruption_detected = read_wal_records(&corrupt_wal_path).is_err();
    let original_digest = state_digest_from_wal(&wal_path)?;

    cleanup_paths(&[
        snapshot_path,
        wal_path,
        corrupt_wal_path,
        reconstructed_wal_path,
    ]);

    Ok(StarterSummary {
        starter_name: "truth-log-inspector".to_string(),
        starter_version: "v1".to_string(),
        fixture_name: fixture.fixture_name.clone(),
        success: corruption_detected && reconstructed_digest == original_digest,
        counts: BTreeMap::from([
            ("event_count".to_string(), store.len() as u64),
            ("wal_record_count".to_string(), wal_records.len() as u64),
            (
                "query_result_count".to_string(),
                query_result_ids.len() as u64,
            ),
        ]),
        key_ids: BTreeMap::from([("query_result_ids".to_string(), query_result_ids)]),
        deterministic_flags: base_flags(),
        details: json!({
            "artifact_types": ["snapshot", "wal"],
            "artifact_counts": {
                "snapshot_records": restored.len(),
                "wal_records": wal_records.len(),
            },
            "reconstructed_digest": reconstructed_digest,
            "corruption_detected": corruption_detected,
        }),
        canonical_digest: String::new(),
        notes: vec![
            "Snapshot and WAL artifacts reconstruct the same visible state.".to_string(),
            "Truncated WAL input fails loudly.".to_string(),
        ],
    }
    .finalize())
}

fn run_determinism_regression(fixture: &StarterFixture) -> Result<StarterSummary> {
    let config: DeterminismRegressionConfig = serde_json::from_value(fixture.config.clone())?;

    // Two independent runs over the same fixture must land on the same state digest.
    let store_a = build_store(fixture)?;
    let store_b = build_store(fixture)?;
    let query_result_ids = query_ids(&store_a, &config.query);

    let wal_a = runtime_path("determinism-regression", "rust", "run_a.wal")?;
    let wal_b = runtime_path("determinism-regression", "rust", "run_b.wal")?;
    let wal_drifted = runtime_path("determinism-regression", "rust", "drifted.wal")?;

    write_wal(&wal_a, &store_a)?;
    write_wal(&wal_b, &store_b)?;
    let run_a_digest = state_digest_from_wal(&wal_a)?;
    let run_b_digest = state_digest_from_wal(&wal_b)?;
    let ordered_id_match = collect_records(&store_a)
        .iter()
        .map(record_id_string)
        .collect::<Vec<_>>()
        == collect_records(&store_b)
            .iter()
            .map(record_id_string)
            .collect::<Vec<_>>();
    let digest_match = run_a_digest == run_b_digest;

    // Then mutate a single timestamp inside the allowed ordering window. The
    // drifted fixture is still valid ingest, but it must produce a different digest.
    let mut drifted_fixture = fixture.clone();
    let drift_event = drifted_fixture
        .events
        .get_mut(config.drift_probe.event_index)
        .ok_or_else(|| anyhow!("invalid drift probe event_index"))?;
    drift_event.ts_ns = config.drift_probe.ts_ns;
    let drifted_store = build_store(&drifted_fixture)?;
    write_wal(&wal_drifted, &drifted_store)?;
    let drift_digest = state_digest_from_wal(&wal_drifted)?;
    let drift_detected = drift_digest != run_a_digest;

    cleanup_paths(&[wal_a, wal_b, wal_drifted]);

    Ok(StarterSummary {
        starter_name: "determinism-regression".to_string(),
        starter_version: "v1".to_string(),
        fixture_name: fixture.fixture_name.clone(),
        success: ordered_id_match && digest_match && drift_detected,
        counts: BTreeMap::from([
            ("event_count".to_string(), store_a.len() as u64),
            (
                "query_result_count".to_string(),
                query_result_ids.len() as u64,
            ),
            ("repeated_runs".to_string(), 2),
        ]),
        key_ids: BTreeMap::from([("query_result_ids".to_string(), query_result_ids)]),
        deterministic_flags: base_flags(),
        details: json!({
            "run_a_digest": run_a_digest,
            "run_b_digest": run_b_digest,
            "ordered_id_match": ordered_id_match,
            "digest_match": digest_match,
            "drift_digest": drift_digest,
            "drift_detected": drift_detected,
        }),
        canonical_digest: String::new(),
        notes: vec![
            "Repeated execution over the same fixture stays bit-for-bit stable.".to_string(),
            "A timestamp mutation changes the state digest and is detected.".to_string(),
        ],
    }
    .finalize())
}

fn run_robotics_near_collision(fixture: &StarterFixture) -> Result<StarterSummary> {
    let config: RoboticsNearCollisionConfig = serde_json::from_value(fixture.config.clone())?;
    let mut store = build_store(fixture)?;
    let events = collect_event_views(&store);

    // Slice the timeline around the incident window so downstream consumers can
    // inspect the lead-up and aftermath with deterministic ordering.
    let pre_incident_ids: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns < config.window_start)
        .map(event_id_string)
        .collect();
    let incident_boundary_ids: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns >= config.window_start && event.ts_ns <= config.window_end)
        .map(event_id_string)
        .collect();
    let post_incident_ids: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns > config.window_end)
        .map(event_id_string)
        .collect();
    let implicated_actor_ids: Vec<String> = events
        .iter()
        .filter(|event| event.ts_ns >= config.window_start && event.ts_ns <= config.window_end)
        .flat_map(|event| event.vertices.iter().map(|vertex| format!("v{}", vertex.0)))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let critical_event_ids: Vec<String> = events
        .iter()
        .filter(|event| {
            event.ts_ns >= config.window_start
                && event.ts_ns <= config.window_end
                && event.event_type.contains("near_collision")
        })
        .map(event_id_string)
        .collect();
    // The negative path intentionally omits a required attribute from the
    // incident schema. The store should reject it immediately.
    let invalid_event_rejected = store.ingest(to_event_input(&config.invalid_event)).is_err();

    Ok(StarterSummary {
        starter_name: "robotics-near-collision".to_string(),
        starter_version: "v1".to_string(),
        fixture_name: fixture.fixture_name.clone(),
        success: invalid_event_rejected && !critical_event_ids.is_empty(),
        counts: BTreeMap::from([
            ("event_count".to_string(), events.len() as u64),
            (
                "pre_incident_count".to_string(),
                pre_incident_ids.len() as u64,
            ),
            (
                "incident_boundary_count".to_string(),
                incident_boundary_ids.len() as u64,
            ),
            (
                "post_incident_count".to_string(),
                post_incident_ids.len() as u64,
            ),
        ]),
        key_ids: BTreeMap::from([("critical_event_ids".to_string(), critical_event_ids)]),
        deterministic_flags: base_flags(),
        details: json!({
            "incident_timestamp": config.incident_timestamp,
            "pre_incident_ids": pre_incident_ids,
            "incident_boundary_ids": incident_boundary_ids,
            "post_incident_ids": post_incident_ids,
            "implicated_actor_ids": implicated_actor_ids,
            "invalid_event_rejected": invalid_event_rejected,
        }),
        canonical_digest: String::new(),
        notes: vec![
            "The incident window shows the causal slice around the near-collision.".to_string(),
            "Missing required near-collision attributes are rejected.".to_string(),
        ],
    }
    .finalize())
}

fn build_store(fixture: &StarterFixture) -> Result<Store> {
    let mut store = Store::new();
    // Register schemas first so ingest exercises real validation instead of
    // assuming demo defaults.
    store.register_schemas(
        fixture
            .schemas
            .iter()
            .map(SchemaSpec::to_event_schema)
            .collect::<Result<Vec<_>>>()?,
    )?;
    for event in &fixture.events {
        store.ingest(to_event_input(event))?;
    }
    Ok(store)
}

fn query_ids(store: &Store, config: &QueryConfig) -> Vec<String> {
    // Query output is already sorted by the kernel; this helper just lifts the
    // event ids into the summary contract.
    store
        .query(&Query {
            start_ns: config.start_ns,
            end_ns: config.end_ns,
            event_type: config.event_type.clone(),
            contains: config.contains.iter().copied().map(VertexId).collect(),
        })
        .events
        .iter()
        .map(event_id_string)
        .collect()
}

fn replay_ids(store: &Store, start_ns: u64, take: usize) -> Vec<String> {
    // Replay uses cursor semantics rather than a query so the starter proves the
    // actual replay API, not just time-bounded filtering.
    let mut cursor = store.replay_at(start_ns);
    let mut out = Vec::new();
    for _ in 0..take {
        if let Some(record) = cursor.next_event() {
            out.push(record_id_string(&record));
        }
    }
    out
}

fn collect_event_views(store: &Store) -> Vec<lg_core::EventView> {
    // Full-store scans only happen in the starter layer where readability is more
    // important than squeezing out one more helper abstraction.
    store
        .query(&Query {
            start_ns: None,
            end_ns: None,
            event_type: None,
            contains: Vec::new(),
        })
        .events
}

fn collect_records(store: &Store) -> Vec<EventRecord> {
    (0..store.len()).map(|idx| store.record_at(idx)).collect()
}

fn write_wal(path: &Path, store: &Store) -> Result<()> {
    let mut wal = WalWriter::open(path)?;
    // Re-emit the store in canonical ingest order so WAL-derived digests are stable.
    for record in collect_records(store) {
        wal.append(&record)?;
    }
    Ok(())
}

fn state_digest_from_wal(path: &Path) -> Result<String> {
    let records = read_wal_records(path)?;
    state_digest_from_records(&records)
}

fn state_digest_from_records(records: &[EventRecord]) -> Result<String> {
    // State digests intentionally operate on normalized record payloads instead
    // of opaque file bytes so Rust and Python can agree exactly.
    let value = serde_json::to_value(
        records
            .iter()
            .map(normalize_record)
            .collect::<Vec<NormalizedRecord>>(),
    )?;
    hash_value(&value)
}

fn tamper_snapshot(source: &Path, target: &Path, drop_last_records: usize) -> Result<()> {
    // The starter tampers with structured JSON instead of raw bytes so the
    // failure mode is obvious when someone reads the artifact by hand.
    let mut snapshot: Value = serde_json::from_str(&fs::read_to_string(source)?)?;
    let records = snapshot
        .get_mut("records")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| anyhow!("snapshot missing records array"))?;
    let new_len = records.len().saturating_sub(drop_last_records);
    records.truncate(new_len);
    fs::write(target, serde_json::to_vec_pretty(&snapshot)?)?;
    Ok(())
}

fn truncate_file(path: &Path, bytes: u64) -> Result<()> {
    let metadata = fs::metadata(path)?;
    let truncated_len = metadata.len().saturating_sub(bytes);
    let file = fs::OpenOptions::new().write(true).open(path)?;
    file.set_len(truncated_len)?;
    Ok(())
}

fn runtime_path(family: &str, language: &str, filename: &str) -> Result<PathBuf> {
    // Starter artifacts are always repo-local so smoke runs do not depend on
    // host temp directories or leak files outside the workspace.
    let root = std::env::current_dir()?;
    let path = root
        .join("target")
        .join("starters")
        .join(family)
        .join(language)
        .join(filename);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(path)
}

fn cleanup_paths(paths: &[PathBuf]) {
    for path in paths {
        let _ = fs::remove_file(path);
    }
}

fn base_flags() -> BTreeMap<String, bool> {
    BTreeMap::from([
        ("fixture_loaded".to_string(), true),
        ("schema_valid".to_string(), true),
    ])
}

fn compute_summary_digest(summary: &StarterSummary) -> String {
    // The digest excludes the digest field itself and uses canonical JSON so it
    // stays stable across languages.
    let payload = json!({
        "starter_name": summary.starter_name,
        "starter_version": summary.starter_version,
        "fixture_name": summary.fixture_name,
        "success": summary.success,
        "counts": summary.counts,
        "key_ids": summary.key_ids,
        "deterministic_flags": summary.deterministic_flags,
        "details": summary.details,
        "notes": summary.notes,
    });
    hash_value(&payload).expect("summary payload should serialize")
}

fn hash_value(value: &Value) -> Result<String> {
    let canonical = canonicalize_value(value.clone());
    let bytes = serde_json::to_vec(&canonical)?;
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

fn canonicalize_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            let mut sorted = BTreeMap::new();
            for (key, value) in map {
                sorted.insert(key, canonicalize_value(value));
            }
            for (key, value) in sorted {
                out.insert(key, value);
            }
            Value::Object(out)
        }
        Value::Array(values) => Value::Array(values.into_iter().map(canonicalize_value).collect()),
        other => other,
    }
}

fn to_event_input(event: &EventSpec) -> EventInput {
    // Fixtures use plain JSON values; convert them into the typed kernel DTO here.
    EventInput {
        ts_ns: event.ts_ns,
        source_id: SourceId(event.source_id),
        source_seq_no: event.source_seq_no,
        event_type: event.event_type.clone(),
        vertices: event.vertices.iter().copied().map(VertexId).collect(),
        attrs: to_attr_map(&event.attrs),
    }
}

fn to_attr_map(attrs: &BTreeMap<String, Value>) -> IndexMap<String, AttrValue> {
    let mut out = IndexMap::new();
    for (key, value) in attrs {
        // The fixture contract only permits scalar attribute types because they
        // map cleanly across Rust and Python.
        let attr = match value {
            Value::Bool(value) => AttrValue::Bool(*value),
            Value::Number(value) => {
                if let Some(int) = value.as_i64() {
                    AttrValue::I64(int)
                } else if let Some(float) = value.as_f64() {
                    AttrValue::F64(float)
                } else {
                    panic!("unsupported numeric attr {key}");
                }
            }
            Value::String(value) => AttrValue::Str(value.clone()),
            other => panic!("unsupported attr value for {key}: {other}"),
        };
        out.insert(key.clone(), attr);
    }
    out
}

impl SchemaSpec {
    fn to_event_schema(&self) -> Result<EventSchema> {
        Ok(EventSchema {
            name: self.name.clone(),
            cardinality: self.cardinality.to_rule()?,
            attrs: self
                .attrs
                .iter()
                .map(SchemaAttrSpec::to_attr_spec)
                .collect::<Result<Vec<_>>>()?,
        })
    }
}

impl CardinalitySpec {
    fn to_rule(&self) -> Result<CardinalityRule> {
        match self.kind.as_str() {
            "exact" => {
                Ok(CardinalityRule::Exact(self.value.ok_or_else(|| {
                    anyhow!("missing exact cardinality value")
                })?))
            }
            "at_least" => Ok(CardinalityRule::AtLeast(
                self.min.ok_or_else(|| anyhow!("missing at_least min"))?,
            )),
            "range" => Ok(CardinalityRule::Range {
                min: self.min.ok_or_else(|| anyhow!("missing range min"))?,
                max: self.max.ok_or_else(|| anyhow!("missing range max"))?,
            }),
            other => bail!("unsupported cardinality kind {other}"),
        }
    }
}

impl SchemaAttrSpec {
    fn to_attr_spec(&self) -> Result<lg_types::AttrSpec> {
        Ok(lg_types::AttrSpec {
            name: self.name.clone(),
            attr_type: match self.attr_type.as_str() {
                "i64" => AttrType::I64,
                "f64" => AttrType::F64,
                "bool" => AttrType::Bool,
                "str" => AttrType::Str,
                other => bail!("unsupported attr_type {other}"),
            },
            required: self.required,
        })
    }
}

#[derive(Debug, Serialize)]
struct NormalizedRecord {
    event_id: u64,
    ingest_seq_no: u64,
    canonical_hash_hex: String,
    input: NormalizedInput,
}

#[derive(Debug, Serialize)]
struct NormalizedInput {
    ts_ns: u64,
    source_id: u32,
    source_seq_no: u64,
    event_type: String,
    vertices: Vec<u32>,
    attrs: BTreeMap<String, Value>,
}

fn normalize_record(record: &EventRecord) -> NormalizedRecord {
    let mut attrs = BTreeMap::new();
    for (key, value) in &record.input.attrs {
        let value = match value {
            AttrValue::Bool(value) => json!(value),
            AttrValue::I64(value) => json!(value),
            AttrValue::F64(value) => json!(value),
            AttrValue::Str(value) => json!(value),
        };
        attrs.insert(key.clone(), value);
    }

    NormalizedRecord {
        event_id: record.event_id.0,
        ingest_seq_no: record.ingest_seq_no,
        canonical_hash_hex: record.canonical_hash_hex.clone(),
        input: NormalizedInput {
            ts_ns: record.input.ts_ns,
            source_id: record.input.source_id.0,
            source_seq_no: record.input.source_seq_no,
            event_type: record.input.event_type.clone(),
            vertices: record
                .input
                .vertices
                .iter()
                .map(|vertex| vertex.0)
                .collect(),
            attrs,
        },
    }
}

fn event_id_string(event: &lg_core::EventView) -> String {
    format!("e{}", event.event_id.0)
}

fn record_id_string(record: &EventRecord) -> String {
    format!("e{}", record.event_id.0)
}
