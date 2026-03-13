use crate::cursor::ReplayCursor;
use crate::error::CoreError;
use crate::query::{EventView, Query, QueryResult};
use indexmap::IndexMap;
use lg_types::{
    AttrValue, EventId, EventInput, EventRecord, EventSchema, IngestSeqNo, SchemaRegistry,
    SourceId, TimestampNs, VertexId,
};
use roaring::RoaringBitmap;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Default)]
pub struct Store {
    pub schemas: SchemaRegistry,
    pub event_ids: Vec<EventId>,
    pub timestamps_ns: Vec<TimestampNs>,
    pub event_types: Vec<String>,
    pub edge_ranges: Vec<(u32, u32)>,
    pub memberships: Vec<VertexId>,
    pub attrs: Vec<IndexMap<String, AttrValue>>,
    pub source_ids: Vec<SourceId>,
    pub source_seq_nos: Vec<u64>,
    pub ingest_seq_nos: Vec<IngestSeqNo>,
    pub vertex_to_events: HashMap<VertexId, RoaringBitmap>,
    pub type_to_events: HashMap<String, RoaringBitmap>,
    next_event_id: u64,
    next_ingest_seq: u64,
    last_order_key: Option<(TimestampNs, SourceId, u64)>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.event_ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn ingest(&mut self, input: EventInput) -> Result<EventRecord, CoreError> {
        self.schemas
            .validate(&input.event_type, input.vertices.len(), &input.attrs)?;

        if let Some((last_ts, last_source_id, last_seq)) = self.last_order_key {
            if (input.ts_ns, input.source_id, input.source_seq_no)
                < (last_ts, last_source_id, last_seq)
            {
                return Err(CoreError::OrderingViolation);
            }
        }

        let event_id = EventId(self.next_event_id);
        let ingest_seq_no = self.next_ingest_seq;
        self.next_event_id += 1;
        self.next_ingest_seq += 1;
        self.last_order_key = Some((input.ts_ns, input.source_id, input.source_seq_no));

        let start = self.memberships.len() as u32;
        for v in &input.vertices {
            self.memberships.push(*v);
        }
        let end = self.memberships.len() as u32;

        self.event_ids.push(event_id);
        self.timestamps_ns.push(input.ts_ns);
        self.event_types.push(input.event_type.clone());
        self.edge_ranges.push((start, end));
        self.attrs.push(input.attrs.clone());
        self.source_ids.push(input.source_id);
        self.source_seq_nos.push(input.source_seq_no);
        self.ingest_seq_nos.push(ingest_seq_no);

        let ordinal = (self.len() - 1) as u32;
        for v in &input.vertices {
            self.vertex_to_events.entry(*v).or_default().insert(ordinal);
        }
        self.type_to_events
            .entry(input.event_type.clone())
            .or_default()
            .insert(ordinal);

        let mut rec = EventRecord {
            event_id,
            ingest_seq_no,
            input,
            canonical_hash_hex: String::new(),
        };
        rec.canonical_hash_hex = rec.compute_hash_hex();
        Ok(rec)
    }

    pub fn record_at(&self, idx: usize) -> EventRecord {
        let (start, end) = self.edge_ranges[idx];
        let input = EventInput {
            ts_ns: self.timestamps_ns[idx],
            source_id: self.source_ids[idx],
            source_seq_no: self.source_seq_nos[idx],
            event_type: self.event_types[idx].clone(),
            vertices: self.memberships[start as usize..end as usize].to_vec(),
            attrs: self.attrs[idx].clone(),
        };
        let mut rec = EventRecord {
            event_id: self.event_ids[idx],
            ingest_seq_no: self.ingest_seq_nos[idx],
            input,
            canonical_hash_hex: String::new(),
        };
        rec.canonical_hash_hex = rec.compute_hash_hex();
        rec
    }

    pub fn replay_from_start(&self) -> ReplayCursor<'_> {
        ReplayCursor::new(self, 0)
    }

    pub fn replay_at(&self, ts_ns: TimestampNs) -> ReplayCursor<'_> {
        let pos = self.timestamps_ns.partition_point(|probe| *probe < ts_ns);
        ReplayCursor::new(self, pos)
    }

    pub fn query(&self, q: &Query) -> QueryResult {
        let mut candidate: Option<RoaringBitmap> = None;

        for v in &q.contains {
            let bm = self.vertex_to_events.get(v).cloned().unwrap_or_default();
            candidate = Some(match candidate {
                Some(acc) => acc & bm,
                None => bm,
            });
        }

        if let Some(event_type) = &q.event_type {
            let bm = self
                .type_to_events
                .get(event_type)
                .cloned()
                .unwrap_or_default();
            candidate = Some(match candidate {
                Some(acc) => acc & bm,
                None => bm,
            });
        }

        let ords: Vec<u32> = match candidate {
            Some(bm) => bm.iter().collect(),
            None => (0..self.len() as u32).collect(),
        };

        let mut out = Vec::new();
        for ord in ords {
            let idx = ord as usize;
            let ts = self.timestamps_ns[idx];
            if let Some(start) = q.start_ns {
                if ts < start {
                    continue;
                }
            }
            if let Some(end) = q.end_ns {
                if ts > end {
                    continue;
                }
            }
            let (start, end) = self.edge_ranges[idx];
            out.push(EventView {
                event_id: self.event_ids[idx],
                ts_ns: ts,
                event_type: self.event_types[idx].clone(),
                vertices: self.memberships[start as usize..end as usize].to_vec(),
            });
        }

        out.sort_by_key(|e| (e.ts_ns, e.event_id.0));
        QueryResult { events: out }
    }

    pub fn register_schema(&mut self, schema: EventSchema) -> Result<(), CoreError> {
        self.schemas.register(schema)?;
        Ok(())
    }

    pub fn register_schemas(&mut self, schemas: Vec<EventSchema>) -> Result<(), CoreError> {
        for schema in schemas {
            self.register_schema(schema)?;
        }
        Ok(())
    }

    pub fn register_demo_schemas(&mut self) {
        use lg_types::{AttrSpec, AttrType, CardinalityRule, EventSchema};

        let collision_warning = EventSchema {
            name: "collision_warning".to_string(),
            cardinality: CardinalityRule::AtLeast(2),
            attrs: vec![AttrSpec {
                name: "distance_m".to_string(),
                attr_type: AttrType::F64,
                required: true,
            }],
        };

        let swarm_contact = EventSchema {
            name: "swarm_contact".to_string(),
            cardinality: CardinalityRule::AtLeast(2),
            attrs: vec![],
        };

        let formation_change = EventSchema {
            name: "formation_change".to_string(),
            cardinality: CardinalityRule::AtLeast(2),
            attrs: vec![AttrSpec {
                name: "delta".to_string(),
                attr_type: AttrType::I64,
                required: true,
            }],
        };

        let _ = self.register_schemas(vec![collision_warning, swarm_contact, formation_change]);
    }

    pub fn stats_by_type(&self) -> BTreeMap<String, usize> {
        let mut m = BTreeMap::new();
        for t in &self.event_types {
            *m.entry(t.clone()).or_insert(0) += 1;
        }
        m
    }
}
