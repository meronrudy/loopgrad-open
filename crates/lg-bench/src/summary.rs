use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunMetadata {
    pub generated_at_utc: String,
    pub rustc: String,
    pub profile: String,
    pub mode: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkMetric {
    pub tool: String,
    pub benchmark: String,
    pub scenario: String,
    pub metric: String,
    pub unit: String,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkSummary {
    pub run: RunMetadata,
    pub scenario_ids: Vec<String>,
    pub metrics: Vec<BenchmarkMetric>,
    pub notes: Vec<String>,
}

impl BenchmarkSummary {
    pub fn normalize(&mut self) {
        let mut scenarios = BTreeSet::new();
        for scenario in self.scenario_ids.drain(..) {
            scenarios.insert(scenario);
        }
        self.scenario_ids = scenarios.into_iter().collect();

        self.metrics.sort_by(|left, right| {
            (
                &left.tool,
                &left.benchmark,
                &left.scenario,
                &left.metric,
                left.value.to_bits(),
            )
                .cmp(&(
                    &right.tool,
                    &right.benchmark,
                    &right.scenario,
                    &right.metric,
                    right.value.to_bits(),
                ))
        });

        self.notes.sort();
        self.notes.dedup();
    }

    pub fn digest(&self) -> String {
        let value = serde_json::to_value(self).expect("summary should serialize");
        let canonical = canonicalize(value);
        let bytes = serde_json::to_vec(&canonical).expect("canonical summary should serialize");
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        format!("{:x}", hasher.finalize())
    }

    pub fn write_pretty_json(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).expect("summary should serialize to json");
        std::fs::write(path, bytes)
    }
}

fn canonicalize(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().cloned().collect();
            keys.sort();

            let mut canonical = Map::new();
            for key in keys {
                let child = map.get(&key).cloned().unwrap_or(Value::Null);
                canonical.insert(key, canonicalize(child));
            }
            Value::Object(canonical)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(canonicalize).collect()),
        primitive => primitive,
    }
}
