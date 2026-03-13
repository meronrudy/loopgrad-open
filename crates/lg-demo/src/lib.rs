use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use indexmap::IndexMap;
use lg_types::{AttrValue, EventInput, SourceId, VertexId};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DemoSummary {
    pub demo_name: String,
    pub counts: BTreeMap<String, u64>,
    pub id_lists: BTreeMap<String, Vec<String>>,
    pub stats_by_type: BTreeMap<String, u64>,
    pub flags: BTreeMap<String, bool>,
    pub negative_path: Option<String>,
    pub canonical_digest: String,
}

impl DemoSummary {
    pub fn with_digest(mut self) -> Self {
        self.canonical_digest = digest_summary(&self);
        self
    }
}

#[derive(Debug, Serialize)]
struct DigestPayload<'a> {
    demo_name: &'a str,
    counts: &'a BTreeMap<String, u64>,
    id_lists: &'a BTreeMap<String, Vec<String>>,
    stats_by_type: &'a BTreeMap<String, u64>,
    flags: &'a BTreeMap<String, bool>,
    negative_path: &'a Option<String>,
}

fn digest_summary(summary: &DemoSummary) -> String {
    let payload = DigestPayload {
        demo_name: &summary.demo_name,
        counts: &summary.counts,
        id_lists: &summary.id_lists,
        stats_by_type: &summary.stats_by_type,
        flags: &summary.flags,
        negative_path: &summary.negative_path,
    };

    let value = serde_json::to_value(payload).expect("digest payload should serialize");
    let canonical = canonicalize_value(value);
    let bytes = serde_json::to_vec(&canonical).expect("canonical value should serialize");
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn canonicalize_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, canonicalize_value(v));
            }
            let mut out = Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(values) => Value::Array(values.into_iter().map(canonicalize_value).collect()),
        other => other,
    }
}

pub fn assert_summary_matches(expected: &DemoSummary, actual: &DemoSummary) {
    if expected == actual {
        return;
    }

    let expected_value = serde_json::to_value(expected).expect("expected summary serialize");
    let actual_value = serde_json::to_value(actual).expect("actual summary serialize");
    let diff = first_diff("$", &expected_value, &actual_value)
        .unwrap_or_else(|| "unknown semantic mismatch".to_string());

    panic!(
        "summary mismatch\nsemantic_diff: {diff}\nexpected: {}\nactual: {}",
        serde_json::to_string_pretty(expected).expect("expected pretty json"),
        serde_json::to_string_pretty(actual).expect("actual pretty json")
    );
}

fn first_diff(path: &str, expected: &Value, actual: &Value) -> Option<String> {
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => {
            for key in e.keys() {
                if !a.contains_key(key) {
                    return Some(format!("{path}.{key}: missing in actual"));
                }
            }
            for key in a.keys() {
                if !e.contains_key(key) {
                    return Some(format!("{path}.{key}: unexpected in actual"));
                }
            }
            for key in e.keys() {
                let child_path = format!("{path}.{key}");
                if let Some(diff) = first_diff(&child_path, &e[key], &a[key]) {
                    return Some(diff);
                }
            }
            None
        }
        (Value::Array(e), Value::Array(a)) => {
            if e.len() != a.len() {
                return Some(format!(
                    "{path}: array length differs ({} != {})",
                    e.len(),
                    a.len()
                ));
            }
            for (idx, (ev, av)) in e.iter().zip(a.iter()).enumerate() {
                let child_path = format!("{path}[{idx}]");
                if let Some(diff) = first_diff(&child_path, ev, av) {
                    return Some(diff);
                }
            }
            None
        }
        _ => {
            if expected == actual {
                None
            } else {
                Some(format!("{path}: expected {expected}, got {actual}"))
            }
        }
    }
}

pub fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/fixtures")
        .join(name)
}

pub fn load_fixture<T: DeserializeOwned>(name: &str) -> T {
    let path = fixture_path(name);
    let contents = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read fixture {}: {err}", path.display()));
    serde_json::from_str(&contents)
        .unwrap_or_else(|err| panic!("failed to parse fixture {}: {err}", path.display()))
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventFixture {
    pub schema_count: u64,
    pub events: Vec<EventFixtureEvent>,
    pub query: EventFixtureQuery,
    pub replay: EventFixtureReplay,
    pub invalid_event: EventFixtureEvent,
    pub expected_summaries: BTreeMap<String, DemoSummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventFixtureEvent {
    pub ts_ns: u64,
    pub source_id: u32,
    pub source_seq_no: u64,
    pub event_type: String,
    pub vertices: Vec<u32>,
    #[serde(default)]
    pub attrs: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventFixtureQuery {
    pub start_ns: Option<u64>,
    pub end_ns: Option<u64>,
    pub event_type: Option<String>,
    #[serde(default)]
    pub contains: Vec<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventFixtureReplay {
    pub at: u64,
    pub take: usize,
    pub boundary: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventOrderingFixture {
    pub events: Vec<EventFixtureEvent>,
    pub expected_summary: DemoSummary,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LegacyFixture {
    pub edges: Vec<LegacyEdgeFixture>,
    pub query: LegacyQueryFixture,
    pub neighbors: LegacyNeighborsFixture,
    pub invalid_edge: LegacyEdgeFixture,
    pub expected_summaries: BTreeMap<String, DemoSummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LegacyEdgeFixture {
    pub relation: String,
    pub source_labels: Vec<String>,
    pub target_labels: Vec<String>,
    pub valid_from: u64,
    pub valid_to: Option<u64>,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LegacyQueryFixture {
    pub relation: Option<String>,
    pub at: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LegacyNeighborsFixture {
    pub node_label: String,
    pub at: u64,
}

pub fn to_event_input(event: &EventFixtureEvent) -> EventInput {
    EventInput {
        ts_ns: event.ts_ns,
        source_id: SourceId(event.source_id),
        source_seq_no: event.source_seq_no,
        event_type: event.event_type.clone(),
        vertices: event.vertices.iter().copied().map(VertexId).collect(),
        attrs: to_attr_map(&event.attrs),
    }
}

pub fn to_attr_map(attrs: &BTreeMap<String, Value>) -> IndexMap<String, AttrValue> {
    let mut out = IndexMap::new();
    for (key, value) in attrs {
        let attr = match value {
            Value::Bool(v) => AttrValue::Bool(*v),
            Value::Number(v) => {
                if let Some(i) = v.as_i64() {
                    AttrValue::I64(i)
                } else if let Some(f) = v.as_f64() {
                    AttrValue::F64(f)
                } else {
                    panic!("unsupported numeric value for attr {key}: {v}");
                }
            }
            Value::String(v) => AttrValue::Str(v.clone()),
            _ => panic!("unsupported attr value for key {key}: {value}"),
        };
        out.insert(key.clone(), attr);
    }
    out
}

pub fn expected_summary(
    fixture_summaries: &BTreeMap<String, DemoSummary>,
    name: &str,
) -> DemoSummary {
    fixture_summaries
        .get(name)
        .unwrap_or_else(|| panic!("missing expected summary for {name}"))
        .clone()
}
