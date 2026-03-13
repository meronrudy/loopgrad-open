#![allow(clippy::useless_conversion)]

use std::collections::HashMap;

use loopgrad_core::{EdgeQuery, EdgeSpec, StoreError, TemporalHypergraphStore};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

fn to_py_error(err: StoreError) -> PyErr {
    PyValueError::new_err(err.to_string())
}

#[pyclass]
#[derive(Default)]
struct TemporalHypergraph {
    inner: TemporalHypergraphStore,
}

#[pymethods]
impl TemporalHypergraph {
    #[new]
    fn new() -> Self {
        Self {
            inner: TemporalHypergraphStore::new(),
        }
    }

    fn upsert_node(&mut self, label: String) -> u64 {
        self.inner.upsert_node(label)
    }

    fn node_id(&self, label: String) -> Option<u64> {
        self.inner.node_id(&label)
    }

    fn node_label(&self, node_id: u64) -> Option<String> {
        self.inner.node_label(node_id).map(str::to_owned)
    }

    #[pyo3(signature = (relation, sources, targets, valid_from, valid_to = None, attributes = None))]
    fn add_edge(
        &mut self,
        relation: String,
        sources: Vec<u64>,
        targets: Vec<u64>,
        valid_from: u64,
        valid_to: Option<u64>,
        attributes: Option<HashMap<String, String>>,
    ) -> PyResult<u64> {
        let spec = EdgeSpec::new(relation, sources, targets, valid_from)
            .with_valid_to(valid_to)
            .with_attributes(attributes.unwrap_or_default());
        self.inner.add_edge(spec).map_err(to_py_error)
    }

    #[pyo3(signature = (relation, source_labels, target_labels, valid_from, valid_to = None, attributes = None))]
    fn connect_by_label(
        &mut self,
        relation: String,
        source_labels: Vec<String>,
        target_labels: Vec<String>,
        valid_from: u64,
        valid_to: Option<u64>,
        attributes: Option<HashMap<String, String>>,
    ) -> PyResult<u64> {
        let source_ids = source_labels
            .into_iter()
            .map(|label| self.inner.upsert_node(label))
            .collect();
        let target_ids = target_labels
            .into_iter()
            .map(|label| self.inner.upsert_node(label))
            .collect();

        self.add_edge(
            relation, source_ids, target_ids, valid_from, valid_to, attributes,
        )
    }

    fn neighbors_at(&self, node_id: u64, at: u64) -> PyResult<Vec<u64>> {
        self.inner.neighbors_at(node_id, at).map_err(to_py_error)
    }

    #[pyo3(signature = (relation = None, node_id = None, at = None, limit = None))]
    fn query(
        &self,
        py: Python<'_>,
        relation: Option<String>,
        node_id: Option<u64>,
        at: Option<u64>,
        limit: Option<usize>,
    ) -> PyResult<Vec<PyObject>> {
        let query = EdgeQuery {
            relation,
            node_id,
            at,
            limit,
        };

        let edges = self.inner.query_edges(&query);
        let mut rows = Vec::with_capacity(edges.len());

        for edge in edges {
            let source_labels: Vec<String> = edge
                .sources
                .iter()
                .map(|id| self.inner.node_label(*id).unwrap_or("<unknown>").to_owned())
                .collect();
            let target_labels: Vec<String> = edge
                .targets
                .iter()
                .map(|id| self.inner.node_label(*id).unwrap_or("<unknown>").to_owned())
                .collect();

            let row = PyDict::new_bound(py);
            row.set_item("id", edge.id)?;
            row.set_item("relation", edge.relation.clone())?;
            row.set_item("sources", edge.sources.clone())?;
            row.set_item("targets", edge.targets.clone())?;
            row.set_item("source_labels", source_labels)?;
            row.set_item("target_labels", target_labels)?;
            row.set_item("valid_from", edge.valid_from)?;
            row.set_item("valid_to", edge.valid_to)?;
            row.set_item("attributes", edge.attributes.clone())?;

            rows.push(row.into_any().unbind());
        }

        Ok(rows)
    }

    fn node_count(&self) -> usize {
        self.inner.node_count()
    }

    fn edge_count(&self) -> usize {
        self.inner.edge_count()
    }
}

#[pyfunction]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[pymodule]
fn loopgrad(_py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<TemporalHypergraph>()?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    Ok(())
}
