use std::collections::{BTreeSet, HashMap};

use crate::error::StoreError;
use crate::model::{EdgeId, EdgeSpec, HyperEdge, Node, NodeId, Timestamp};
use crate::query::EdgeQuery;

#[derive(Debug)]
pub struct TemporalHypergraphStore {
    next_node_id: NodeId,
    next_edge_id: EdgeId,
    nodes: HashMap<NodeId, Node>,
    node_index: HashMap<String, NodeId>,
    edges: Vec<HyperEdge>,
    edge_lookup: HashMap<EdgeId, usize>,
    adjacency: HashMap<NodeId, Vec<EdgeId>>,
}

impl Default for TemporalHypergraphStore {
    fn default() -> Self {
        Self {
            next_node_id: 1,
            next_edge_id: 1,
            nodes: HashMap::new(),
            node_index: HashMap::new(),
            edges: Vec::new(),
            edge_lookup: HashMap::new(),
            adjacency: HashMap::new(),
        }
    }
}

impl TemporalHypergraphStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn upsert_node(&mut self, label: impl Into<String>) -> NodeId {
        let label = label.into();
        if let Some(node_id) = self.node_index.get(&label) {
            return *node_id;
        }

        let node_id = self.next_node_id;
        self.next_node_id += 1;

        self.nodes.insert(
            node_id,
            Node {
                id: node_id,
                label: label.clone(),
            },
        );
        self.node_index.insert(label, node_id);

        node_id
    }

    pub fn node_id(&self, label: &str) -> Option<NodeId> {
        self.node_index.get(label).copied()
    }

    pub fn node_label(&self, node_id: NodeId) -> Option<&str> {
        self.nodes.get(&node_id).map(|node| node.label.as_str())
    }

    pub fn add_edge(&mut self, spec: EdgeSpec) -> Result<EdgeId, StoreError> {
        Self::validate_temporal_range(spec.valid_from, spec.valid_to)?;
        for node_id in spec.sources.iter().chain(spec.targets.iter()) {
            self.ensure_node_exists(*node_id)?;
        }

        let edge_id = self.next_edge_id;
        self.next_edge_id += 1;

        let edge = HyperEdge {
            id: edge_id,
            relation: spec.relation,
            sources: spec.sources,
            targets: spec.targets,
            valid_from: spec.valid_from,
            valid_to: spec.valid_to,
            attributes: spec.attributes,
        };

        let mut endpoints = BTreeSet::new();
        for node_id in edge.sources.iter().chain(edge.targets.iter()) {
            endpoints.insert(*node_id);
        }

        let index = self.edges.len();
        self.edge_lookup.insert(edge_id, index);
        self.edges.push(edge);

        for node_id in endpoints {
            self.adjacency.entry(node_id).or_default().push(edge_id);
        }

        Ok(edge_id)
    }

    pub fn get_edge(&self, edge_id: EdgeId) -> Option<&HyperEdge> {
        self.edge_lookup
            .get(&edge_id)
            .and_then(|index| self.edges.get(*index))
    }

    pub fn neighbors_at(&self, node_id: NodeId, at: Timestamp) -> Result<Vec<NodeId>, StoreError> {
        self.ensure_node_exists(node_id)?;

        let mut neighbors = BTreeSet::new();

        if let Some(edge_ids) = self.adjacency.get(&node_id) {
            for edge_id in edge_ids {
                if let Some(edge) = self.get_edge(*edge_id) {
                    if !edge.is_active_at(at) {
                        continue;
                    }
                    for candidate in edge.sources.iter().chain(edge.targets.iter()) {
                        if *candidate != node_id {
                            neighbors.insert(*candidate);
                        }
                    }
                }
            }
        }

        Ok(neighbors.into_iter().collect())
    }

    pub fn query_edges(&self, query: &EdgeQuery) -> Vec<&HyperEdge> {
        let mut matches = Vec::new();

        for edge in &self.edges {
            if let Some(relation) = &query.relation {
                if edge.relation != *relation {
                    continue;
                }
            }

            if let Some(node_id) = query.node_id {
                let touches_node =
                    edge.sources.contains(&node_id) || edge.targets.contains(&node_id);
                if !touches_node {
                    continue;
                }
            }

            if let Some(at) = query.at {
                if !edge.is_active_at(at) {
                    continue;
                }
            }

            matches.push(edge);

            if let Some(limit) = query.limit {
                if matches.len() >= limit {
                    break;
                }
            }
        }

        matches
    }

    pub fn query_edges_owned(&self, query: &EdgeQuery) -> Vec<HyperEdge> {
        self.query_edges(query).into_iter().cloned().collect()
    }

    fn ensure_node_exists(&self, node_id: NodeId) -> Result<(), StoreError> {
        if self.nodes.contains_key(&node_id) {
            Ok(())
        } else {
            Err(StoreError::UnknownNode(node_id))
        }
    }

    fn validate_temporal_range(
        valid_from: Timestamp,
        valid_to: Option<Timestamp>,
    ) -> Result<(), StoreError> {
        if let Some(valid_to) = valid_to {
            if valid_to < valid_from {
                return Err(StoreError::InvalidTemporalRange {
                    valid_from,
                    valid_to,
                });
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::model::EdgeSpec;
    use crate::query::EdgeQuery;
    use crate::store::TemporalHypergraphStore;

    #[test]
    fn temporal_query_filters_edges_by_validity_window() {
        let mut store = TemporalHypergraphStore::new();
        let a = store.upsert_node("service:a");
        let b = store.upsert_node("service:b");
        let c = store.upsert_node("service:c");

        store
            .add_edge(EdgeSpec::new("depends_on", vec![a], vec![b], 10).with_valid_to(Some(20)))
            .expect("edge should be inserted");

        store
            .add_edge(EdgeSpec::new("depends_on", vec![a], vec![c], 21))
            .expect("edge should be inserted");

        let at_15 = store.query_edges(&EdgeQuery::new().relation("depends_on").at(15));
        assert_eq!(at_15.len(), 1);
        assert_eq!(at_15[0].targets, vec![b]);

        let at_30 = store.query_edges(&EdgeQuery::new().relation("depends_on").at(30));
        assert_eq!(at_30.len(), 1);
        assert_eq!(at_30[0].targets, vec![c]);
    }

    #[test]
    fn neighbors_are_deduplicated_for_active_edges() {
        let mut store = TemporalHypergraphStore::new();
        let a = store.upsert_node("a");
        let b = store.upsert_node("b");
        let c = store.upsert_node("c");

        store
            .add_edge(EdgeSpec::new("connects", vec![a], vec![b, c], 1))
            .expect("edge should be inserted");
        store
            .add_edge(EdgeSpec::new("connects", vec![c], vec![a], 1))
            .expect("edge should be inserted");

        let neighbors = store.neighbors_at(a, 1).expect("query should work");
        assert_eq!(neighbors, vec![b, c]);
    }

    #[test]
    fn invalid_temporal_range_is_rejected() {
        let mut store = TemporalHypergraphStore::new();
        let a = store.upsert_node("a");
        let b = store.upsert_node("b");

        let result =
            store.add_edge(EdgeSpec::new("connects", vec![a], vec![b], 10).with_valid_to(Some(9)));

        assert!(result.is_err());
    }
}
