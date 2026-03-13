use crate::model::{NodeId, Timestamp};

#[derive(Debug, Clone, Default)]
pub struct EdgeQuery {
    pub relation: Option<String>,
    pub node_id: Option<NodeId>,
    pub at: Option<Timestamp>,
    pub limit: Option<usize>,
}

impl EdgeQuery {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn relation(mut self, relation: impl Into<String>) -> Self {
        self.relation = Some(relation.into());
        self
    }

    pub fn node(mut self, node_id: NodeId) -> Self {
        self.node_id = Some(node_id);
        self
    }

    pub fn at(mut self, ts: Timestamp) -> Self {
        self.at = Some(ts);
        self
    }

    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }
}
