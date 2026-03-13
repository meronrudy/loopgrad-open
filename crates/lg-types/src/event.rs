use crate::{AttrValue, EventId, IngestSeqNo, SourceId, TimestampNs, VertexId};
use blake3::Hasher;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventInput {
    pub ts_ns: TimestampNs,
    pub source_id: SourceId,
    pub source_seq_no: u64,
    pub event_type: String,
    pub vertices: Vec<VertexId>,
    pub attrs: IndexMap<String, AttrValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventRecord {
    pub event_id: EventId,
    pub ingest_seq_no: IngestSeqNo,
    pub input: EventInput,
    pub canonical_hash_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonicalEvent {
    pub ts_ns: TimestampNs,
    pub source_id: SourceId,
    pub source_seq_no: u64,
    pub ingest_seq_no: IngestSeqNo,
    pub event_type: String,
    pub vertices: Vec<VertexId>,
    pub attrs: IndexMap<String, AttrValue>,
}

impl EventRecord {
    pub fn canonical_event(&self) -> CanonicalEvent {
        CanonicalEvent {
            ts_ns: self.input.ts_ns,
            source_id: self.input.source_id,
            source_seq_no: self.input.source_seq_no,
            ingest_seq_no: self.ingest_seq_no,
            event_type: self.input.event_type.clone(),
            vertices: self.input.vertices.clone(),
            attrs: self.input.attrs.clone(),
        }
    }

    pub fn canonical_bytes(&self) -> Vec<u8> {
        bincode::serialize(&self.canonical_event()).expect("canonical serialize")
    }

    pub fn compute_hash_hex(&self) -> String {
        let mut hasher = Hasher::new();
        hasher.update(&self.canonical_bytes());
        hasher.finalize().to_hex().to_string()
    }
}
