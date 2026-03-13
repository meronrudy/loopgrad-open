use std::collections::HashMap;

pub type NodeId = u64;
pub type EdgeId = u64;
pub type Timestamp = u64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HyperEdge {
    pub id: EdgeId,
    pub relation: String,
    pub sources: Vec<NodeId>,
    pub targets: Vec<NodeId>,
    pub valid_from: Timestamp,
    pub valid_to: Option<Timestamp>,
    pub attributes: HashMap<String, String>,
}

impl HyperEdge {
    pub fn is_active_at(&self, ts: Timestamp) -> bool {
        if ts < self.valid_from {
            return false;
        }

        match self.valid_to {
            Some(valid_to) => ts <= valid_to,
            None => true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EdgeSpec {
    pub relation: String,
    pub sources: Vec<NodeId>,
    pub targets: Vec<NodeId>,
    pub valid_from: Timestamp,
    pub valid_to: Option<Timestamp>,
    pub attributes: HashMap<String, String>,
}

impl EdgeSpec {
    pub fn new(
        relation: impl Into<String>,
        sources: Vec<NodeId>,
        targets: Vec<NodeId>,
        valid_from: Timestamp,
    ) -> Self {
        Self {
            relation: relation.into(),
            sources,
            targets,
            valid_from,
            valid_to: None,
            attributes: HashMap::new(),
        }
    }

    pub fn with_valid_to(mut self, valid_to: Option<Timestamp>) -> Self {
        self.valid_to = valid_to;
        self
    }

    pub fn with_attributes(mut self, attributes: HashMap<String, String>) -> Self {
        self.attributes = attributes;
        self
    }
}
