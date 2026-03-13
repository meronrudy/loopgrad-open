use std::collections::HashMap;

use crate::error::StoreError;
use crate::model::{EdgeId, EdgeSpec, HyperEdge, Timestamp};
use crate::query::EdgeQuery;
use crate::store::TemporalHypergraphStore;

#[derive(Debug, Clone)]
pub struct EdgeCommand {
    pub relation: String,
    pub source_labels: Vec<String>,
    pub target_labels: Vec<String>,
    pub valid_from: Timestamp,
    pub valid_to: Option<Timestamp>,
    pub attributes: HashMap<String, String>,
}

impl EdgeCommand {
    pub fn new(
        relation: impl Into<String>,
        source_labels: Vec<String>,
        target_labels: Vec<String>,
        valid_from: Timestamp,
    ) -> Self {
        Self {
            relation: relation.into(),
            source_labels,
            target_labels,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeRecord {
    pub id: EdgeId,
    pub relation: String,
    pub source_labels: Vec<String>,
    pub target_labels: Vec<String>,
    pub valid_from: Timestamp,
    pub valid_to: Option<Timestamp>,
    pub attributes: HashMap<String, String>,
}

#[derive(Debug, Default)]
pub struct FoundationSdk {
    store: TemporalHypergraphStore,
}

impl FoundationSdk {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn store(&self) -> &TemporalHypergraphStore {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut TemporalHypergraphStore {
        &mut self.store
    }

    pub fn ingest(&mut self, command: EdgeCommand) -> Result<EdgeId, StoreError> {
        let source_ids = command
            .source_labels
            .into_iter()
            .map(|label| self.store.upsert_node(label))
            .collect();

        let target_ids = command
            .target_labels
            .into_iter()
            .map(|label| self.store.upsert_node(label))
            .collect();

        let spec = EdgeSpec::new(command.relation, source_ids, target_ids, command.valid_from)
            .with_valid_to(command.valid_to)
            .with_attributes(command.attributes);

        self.store.add_edge(spec)
    }

    pub fn query(&self, query: &EdgeQuery) -> Vec<EdgeRecord> {
        self.store
            .query_edges(query)
            .into_iter()
            .map(|edge| self.edge_to_record(edge))
            .collect()
    }

    pub fn neighbors_by_label(
        &self,
        node_label: &str,
        at: Timestamp,
    ) -> Result<Vec<String>, StoreError> {
        let node_id = self
            .store
            .node_id(node_label)
            .ok_or_else(|| StoreError::UnknownNodeLabel(node_label.to_owned()))?;

        let neighbor_ids = self.store.neighbors_at(node_id, at)?;
        Ok(neighbor_ids
            .into_iter()
            .map(|neighbor_id| {
                self.store
                    .node_label(neighbor_id)
                    .unwrap_or("<unknown>")
                    .to_owned()
            })
            .collect())
    }

    fn edge_to_record(&self, edge: &HyperEdge) -> EdgeRecord {
        EdgeRecord {
            id: edge.id,
            relation: edge.relation.clone(),
            source_labels: edge
                .sources
                .iter()
                .map(|id| self.store.node_label(*id).unwrap_or("<unknown>").to_owned())
                .collect(),
            target_labels: edge
                .targets
                .iter()
                .map(|id| self.store.node_label(*id).unwrap_or("<unknown>").to_owned())
                .collect(),
            valid_from: edge.valid_from,
            valid_to: edge.valid_to,
            attributes: edge.attributes.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use crate::query::EdgeQuery;
    use crate::sdk::{EdgeCommand, FoundationSdk};

    #[test]
    fn sdk_ingest_and_query_by_label() {
        let mut sdk = FoundationSdk::new();

        let mut attrs = HashMap::new();
        attrs.insert("kind".to_string(), "deployment".to_string());

        sdk.ingest(
            EdgeCommand::new(
                "depends_on",
                vec!["service:a".to_string()],
                vec!["service:b".to_string()],
                100,
            )
            .with_attributes(attrs),
        )
        .expect("ingest should work");

        let records = sdk.query(&EdgeQuery::new().relation("depends_on").at(100));
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].source_labels, vec!["service:a".to_string()]);
        assert_eq!(records[0].target_labels, vec!["service:b".to_string()]);
        assert_eq!(
            records[0].attributes.get("kind"),
            Some(&"deployment".to_string())
        );
    }
}
