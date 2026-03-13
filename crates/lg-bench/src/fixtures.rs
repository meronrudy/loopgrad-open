use indexmap::IndexMap;
use lg_core::{Query, Store};
use lg_io::wal::WalWriter;
use lg_types::{AttrValue, EventInput, EventRecord, SourceId, VertexId};
use loopgrad_core::{EdgeCommand, EdgeQuery, FoundationSdk};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

const FIXTURE_SEED: u64 = 0x5A17_2026_0000_00F1;
type LegacyDigestRow = (String, Vec<String>, Vec<String>, u64, Option<u64>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum ScenarioSize {
    Small,
    Medium,
    Large,
}

impl ScenarioSize {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Small, Self::Medium, Self::Large]
    }

    pub fn event_count(self) -> usize {
        match self {
            Self::Small => 256,
            Self::Medium => 4_096,
            Self::Large => 16_384,
        }
    }

    pub fn legacy_edge_count(self) -> usize {
        match self {
            Self::Small => 256,
            Self::Medium => 2_048,
            Self::Large => 8_192,
        }
    }

    pub fn legacy_node_count(self) -> usize {
        match self {
            Self::Small => 64,
            Self::Medium => 256,
            Self::Large => 1_024,
        }
    }

    pub fn vertex_pool(self) -> u32 {
        match self {
            Self::Small => 128,
            Self::Medium => 512,
            Self::Large => 2_048,
        }
    }

    fn from_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "small" => Some(Self::Small),
            "medium" => Some(Self::Medium),
            "large" => Some(Self::Large),
            _ => None,
        }
    }
}

pub fn selected_scenarios_from_env(default: &[ScenarioSize]) -> Vec<ScenarioSize> {
    let raw = match std::env::var("LG_BENCH_SCENARIOS") {
        Ok(v) => v,
        Err(_) => {
            return default.to_vec();
        }
    };

    let mut out = Vec::new();
    for token in raw.split(',') {
        if let Some(size) = ScenarioSize::from_str(token) {
            out.push(size);
        }
    }

    if out.is_empty() {
        default.to_vec()
    } else {
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[derive(Debug, Clone)]
pub struct EventScenario {
    pub size: ScenarioSize,
    pub events: Vec<EventInput>,
    pub query_time: Query,
    pub query_type_contains: Query,
    pub replay_at: u64,
}

pub fn event_scenario(size: ScenarioSize) -> EventScenario {
    let mut rng = Lcg::new(FIXTURE_SEED ^ ((size as u64) + 1));
    let mut events = Vec::with_capacity(size.event_count());

    let mut ts_ns = 1_000_000_u64;
    for idx in 0..size.event_count() {
        if idx % 4 == 0 {
            ts_ns += 10;
        }

        let event_selector = (rng.next_u64() % 3) as u8;
        let (event_type, attrs) = match event_selector {
            0 => (
                "collision_warning",
                IndexMap::from([(
                    "distance_m".to_string(),
                    AttrValue::F64(((rng.next_u64() % 10_000) as f64 / 100.0) + 0.001),
                )]),
            ),
            1 => ("swarm_contact", IndexMap::new()),
            _ => (
                "formation_change",
                IndexMap::from([(
                    "delta".to_string(),
                    AttrValue::I64(((rng.next_u64() % 11) as i64) - 5),
                )]),
            ),
        };

        let vertex_count = 2 + (rng.next_u64() % 3) as usize;
        let mut vertices = BTreeSet::new();
        while vertices.len() < vertex_count {
            let vertex = 1 + (rng.next_u64() % (size.vertex_pool() as u64)) as u32;
            vertices.insert(VertexId(vertex));
        }

        let event = EventInput {
            ts_ns,
            source_id: SourceId(1),
            source_seq_no: (idx + 1) as u64,
            event_type: event_type.to_string(),
            vertices: vertices.into_iter().collect(),
            attrs,
        };
        events.push(event);
    }

    let midpoint = events.len() / 2;
    let replay_at = events[midpoint].ts_ns;
    let contains_vertex = events[midpoint]
        .vertices
        .first()
        .copied()
        .unwrap_or(VertexId(1));

    let start = events[events.len() / 4].ts_ns;
    let end = events[(events.len() * 3) / 4].ts_ns;

    EventScenario {
        size,
        events,
        query_time: Query {
            start_ns: Some(start),
            end_ns: Some(end),
            event_type: None,
            contains: vec![],
        },
        query_type_contains: Query {
            start_ns: Some(start),
            end_ns: Some(end),
            event_type: Some("swarm_contact".to_string()),
            contains: vec![contains_vertex],
        },
        replay_at,
    }
}

pub fn build_event_store(size: ScenarioSize) -> Store {
    let scenario = event_scenario(size);
    let mut store = Store::new();
    store.register_demo_schemas();
    for event in scenario.events {
        store
            .ingest(event)
            .expect("benchmark fixture should produce valid deterministic events");
    }
    store
}

pub fn collect_records(store: &Store) -> Vec<EventRecord> {
    (0..store.len()).map(|idx| store.record_at(idx)).collect()
}

#[derive(Debug, Clone)]
pub struct LegacyScenario {
    pub size: ScenarioSize,
    pub commands: Vec<EdgeCommand>,
    pub query: EdgeQuery,
    pub neighbors_label: String,
    pub neighbors_at: u64,
}

pub fn legacy_scenario(size: ScenarioSize) -> LegacyScenario {
    let mut commands = Vec::with_capacity(size.legacy_edge_count());
    let labels: Vec<String> = (0..size.legacy_node_count())
        .map(|idx| format!("n{idx}"))
        .collect();

    for edge_idx in 0..size.legacy_edge_count() {
        let relation = match edge_idx % 3 {
            0 => "depends_on",
            1 => "near",
            _ => "formation",
        };

        let src_idx = edge_idx % labels.len();
        let dst_a = (edge_idx * 7 + 3) % labels.len();
        let dst_b = (edge_idx * 11 + 5) % labels.len();

        let mut attrs = HashMap::new();
        attrs.insert("kind".to_string(), relation.to_string());

        let valid_from = 1_000 + (edge_idx / 2) as u64;
        let valid_to = if edge_idx % 5 == 0 {
            Some(valid_from + 150)
        } else {
            None
        };

        let command = EdgeCommand::new(
            relation,
            vec![labels[src_idx].clone()],
            vec![labels[dst_a].clone(), labels[dst_b].clone()],
            valid_from,
        )
        .with_valid_to(valid_to)
        .with_attributes(attrs);
        commands.push(command);
    }

    let neighbors_label = labels[labels.len() / 3].clone();
    let neighbors_at = 1_200;

    LegacyScenario {
        size,
        commands,
        query: EdgeQuery {
            relation: Some("depends_on".to_string()),
            node_id: None,
            at: Some(neighbors_at),
            limit: None,
        },
        neighbors_label,
        neighbors_at,
    }
}

pub fn build_legacy_sdk(size: ScenarioSize) -> FoundationSdk {
    let scenario = legacy_scenario(size);
    let mut sdk = FoundationSdk::new();
    for command in scenario.commands {
        sdk.ingest(command)
            .expect("legacy benchmark fixture should be valid");
    }
    sdk
}

pub fn write_wal_for_records(path: &Path, records: &[EventRecord]) {
    let mut writer = WalWriter::open(path).expect("wal open should succeed");
    for record in records {
        writer
            .append(record)
            .expect("wal append should succeed for deterministic fixture");
    }
}

pub fn event_fixture_digest(size: ScenarioSize) -> String {
    let scenario = event_scenario(size);
    hash_serializable(&scenario.events)
}

pub fn legacy_fixture_digest(size: ScenarioSize) -> String {
    let scenario = legacy_scenario(size);
    let digest_shape: Vec<LegacyDigestRow> = scenario
        .commands
        .iter()
        .map(|command| {
            (
                command.relation.clone(),
                command.source_labels.clone(),
                command.target_labels.clone(),
                command.valid_from,
                command.valid_to,
            )
        })
        .collect();
    hash_serializable(&digest_shape)
}

fn hash_serializable<T: Serialize>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).expect("fixture digest serialization should succeed");
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

#[derive(Debug, Clone)]
struct Lcg {
    state: u64,
}

impl Lcg {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.state
    }
}
