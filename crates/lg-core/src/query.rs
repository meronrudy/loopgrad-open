use lg_types::{EventId, TimestampNs, VertexId};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Query {
    pub start_ns: Option<TimestampNs>,
    pub end_ns: Option<TimestampNs>,
    pub event_type: Option<String>,
    pub contains: Vec<VertexId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventView {
    pub event_id: EventId,
    pub ts_ns: TimestampNs,
    pub event_type: String,
    pub vertices: Vec<VertexId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueryResult {
    pub events: Vec<EventView>,
}
