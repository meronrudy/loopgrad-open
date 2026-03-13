#![allow(clippy::useless_conversion)]

use indexmap::IndexMap;
use lg_core::{Query, Store};
use lg_io::{read_wal_records, restore_store, write_store_snapshot, WalWriter};
use lg_types::{
    AttrSpec, AttrType, AttrValue, CardinalityRule, EventInput, EventRecord, EventSchema, SourceId,
    VertexId,
};
use loopgrad_core::{EdgeQuery, EdgeSpec, StoreError, TemporalHypergraphStore};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList, PyType};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

fn to_py_error(err: StoreError) -> PyErr {
    PyValueError::new_err(err.to_string())
}

#[pyclass]
struct PyStore {
    inner: Mutex<Store>,
}

#[pymethods]
impl PyStore {
    #[new]
    fn new() -> Self {
        let mut store = Store::new();
        store.register_demo_schemas();
        Self {
            inner: Mutex::new(store),
        }
    }

    fn register_schema(&self, schema: &Bound<'_, PyDict>) -> PyResult<()> {
        let mut store = self
            .inner
            .lock()
            .map_err(|_| PyValueError::new_err("mutex poisoned"))?;
        store
            .register_schema(parse_schema(schema)?)
            .map_err(|err| PyValueError::new_err(err.to_string()))?;
        Ok(())
    }

    fn register_schemas(&self, schemas: &Bound<'_, PyList>) -> PyResult<()> {
        let mut store = self
            .inner
            .lock()
            .map_err(|_| PyValueError::new_err("mutex poisoned"))?;
        let mut parsed = Vec::with_capacity(schemas.len());
        for item in schemas.iter() {
            parsed.push(parse_schema(item.downcast::<PyDict>()?)?);
        }
        store
            .register_schemas(parsed)
            .map_err(|err| PyValueError::new_err(err.to_string()))?;
        Ok(())
    }

    fn ingest(&self, events: &Bound<'_, PyList>) -> PyResult<usize> {
        let mut store = self
            .inner
            .lock()
            .map_err(|_| PyValueError::new_err("mutex poisoned"))?;
        for item in events.iter() {
            let input = parse_event_input(item.downcast::<PyDict>()?)?;
            store
                .ingest(input)
                .map_err(|e| PyValueError::new_err(e.to_string()))?;
        }
        Ok(store.len())
    }

    #[pyo3(signature = (start_ns = None, end_ns = None, event_type = None, contains = None))]
    fn query(
        &self,
        start_ns: Option<u64>,
        end_ns: Option<u64>,
        event_type: Option<String>,
        contains: Option<Vec<u32>>,
    ) -> PyResult<String> {
        let store = self
            .inner
            .lock()
            .map_err(|_| PyValueError::new_err("mutex poisoned"))?;
        let q = Query {
            start_ns,
            end_ns,
            event_type,
            contains: contains
                .unwrap_or_default()
                .into_iter()
                .map(VertexId)
                .collect(),
        };
        let res = store.query(&q);
        serde_json::to_string(&res).map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn stats_by_type(&self) -> PyResult<String> {
        let store = self
            .inner
            .lock()
            .map_err(|_| PyValueError::new_err("mutex poisoned"))?;
        serde_json::to_string(&store.stats_by_type())
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    fn write_snapshot(&self, path: String) -> PyResult<()> {
        let store = self
            .inner
            .lock()
            .map_err(|_| PyValueError::new_err("mutex poisoned"))?;
        write_store_snapshot(PathBuf::from(path), &store)
            .map_err(|err| PyValueError::new_err(err.to_string()))
    }

    fn write_wal(&self, path: String) -> PyResult<()> {
        let store = self
            .inner
            .lock()
            .map_err(|_| PyValueError::new_err("mutex poisoned"))?;
        let mut wal = WalWriter::open(PathBuf::from(path))
            .map_err(|err| PyValueError::new_err(err.to_string()))?;
        for idx in 0..store.len() {
            wal.append(&store.record_at(idx))
                .map_err(|err| PyValueError::new_err(err.to_string()))?;
        }
        Ok(())
    }

    #[classmethod]
    fn from_snapshot(_cls: &Bound<'_, PyType>, path: String) -> PyResult<Self> {
        let store = restore_store(PathBuf::from(path))
            .map_err(|err| PyValueError::new_err(err.to_string()))?;
        Ok(Self {
            inner: Mutex::new(store),
        })
    }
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

#[pyfunction]
fn read_wal(py: Python<'_>, path: String) -> PyResult<Vec<PyObject>> {
    let records = read_wal_records(PathBuf::from(path))
        .map_err(|err| PyValueError::new_err(err.to_string()))?;
    let mut out = Vec::with_capacity(records.len());
    for record in &records {
        out.push(event_record_to_py(py, record)?);
    }
    Ok(out)
}

#[pymodule]
fn loopgrad(_py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyStore>()?;
    m.add_class::<TemporalHypergraph>()?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    m.add_function(wrap_pyfunction!(read_wal, m)?)?;
    Ok(())
}

fn parse_event_input(dict: &Bound<'_, PyDict>) -> PyResult<EventInput> {
    let ts_ns = extract_required::<u64>(dict, "ts_ns", "invalid ts_ns")?;
    let source_id = extract_optional::<u32>(dict, "source_id", "invalid source_id")?.unwrap_or(0);
    let source_seq_no =
        extract_optional::<u64>(dict, "source_seq_no", "invalid source_seq_no")?.unwrap_or(0);
    let event_type = extract_required::<String>(dict, "event_type", "invalid event_type")?;
    let vertices_any = dict
        .get_item("vertices")?
        .ok_or_else(|| PyValueError::new_err("missing vertices"))?;
    let vertices_raw: Vec<u32> = vertices_any
        .extract()
        .map_err(|_| PyValueError::new_err("invalid vertices"))?;
    let vertices = vertices_raw.into_iter().map(VertexId).collect::<Vec<_>>();

    Ok(EventInput {
        ts_ns,
        source_id: SourceId(source_id),
        source_seq_no,
        event_type,
        vertices,
        attrs: parse_attrs(dict)?,
    })
}

fn parse_schema(dict: &Bound<'_, PyDict>) -> PyResult<EventSchema> {
    let name = extract_required::<String>(dict, "name", "invalid schema name")?;
    let cardinality_any = dict
        .get_item("cardinality")?
        .ok_or_else(|| PyValueError::new_err("missing cardinality"))?;
    let cardinality = parse_cardinality(cardinality_any.downcast::<PyDict>()?)?;

    let mut attrs = Vec::new();
    if let Some(value) = dict.get_item("attrs")? {
        let attr_list = value.downcast::<PyList>()?;
        for item in attr_list.iter() {
            let attr = item.downcast::<PyDict>()?;
            attrs.push(AttrSpec {
                name: extract_required::<String>(attr, "name", "invalid attr name")?,
                attr_type: parse_attr_type(&extract_required::<String>(
                    attr,
                    "attr_type",
                    "invalid attr_type",
                )?)?,
                required: extract_optional::<bool>(attr, "required", "invalid attr required")?
                    .unwrap_or(false),
            });
        }
    }

    Ok(EventSchema {
        name,
        cardinality,
        attrs,
    })
}

fn parse_cardinality(dict: &Bound<'_, PyDict>) -> PyResult<CardinalityRule> {
    let kind = extract_required::<String>(dict, "kind", "invalid cardinality kind")?;
    match kind.as_str() {
        "exact" => Ok(CardinalityRule::Exact(extract_required::<u16>(
            dict,
            "value",
            "invalid cardinality value",
        )?)),
        "at_least" => Ok(CardinalityRule::AtLeast(extract_required::<u16>(
            dict,
            "min",
            "invalid cardinality min",
        )?)),
        "range" => Ok(CardinalityRule::Range {
            min: extract_required::<u16>(dict, "min", "invalid cardinality min")?,
            max: extract_required::<u16>(dict, "max", "invalid cardinality max")?,
        }),
        other => Err(PyValueError::new_err(format!(
            "unsupported cardinality kind {other}"
        ))),
    }
}

fn parse_attr_type(value: &str) -> PyResult<AttrType> {
    match value {
        "i64" => Ok(AttrType::I64),
        "f64" => Ok(AttrType::F64),
        "bool" => Ok(AttrType::Bool),
        "str" => Ok(AttrType::Str),
        other => Err(PyValueError::new_err(format!(
            "unsupported attr_type {other}"
        ))),
    }
}

fn parse_attrs(dict: &Bound<'_, PyDict>) -> PyResult<IndexMap<String, AttrValue>> {
    let mut attrs = IndexMap::new();
    if let Some(obj) = dict.get_item("attrs")? {
        let attr_dict = obj.downcast::<PyDict>()?;
        for (k, v) in attr_dict.iter() {
            let key: String = k.extract()?;
            attrs.insert(key.clone(), parse_attr_value(&key, &v)?);
        }
    }
    Ok(attrs)
}

fn parse_attr_value(key: &str, value: &Bound<'_, PyAny>) -> PyResult<AttrValue> {
    if let Ok(x) = value.extract::<bool>() {
        Ok(AttrValue::Bool(x))
    } else if let Ok(x) = value.extract::<i64>() {
        Ok(AttrValue::I64(x))
    } else if let Ok(x) = value.extract::<f64>() {
        Ok(AttrValue::F64(x))
    } else if let Ok(x) = value.extract::<String>() {
        Ok(AttrValue::Str(x))
    } else {
        Err(PyValueError::new_err(format!(
            "unsupported attr type for key {key}"
        )))
    }
}

fn extract_required<T>(dict: &Bound<'_, PyDict>, key: &str, invalid: &str) -> PyResult<T>
where
    for<'py> T: FromPyObject<'py>,
{
    let invalid = invalid.to_string();
    dict.get_item(key)?
        .ok_or_else(|| PyValueError::new_err(format!("missing {key}")))?
        .extract()
        .map_err(|_| PyValueError::new_err(invalid.clone()))
}

fn extract_optional<T>(dict: &Bound<'_, PyDict>, key: &str, invalid: &str) -> PyResult<Option<T>>
where
    for<'py> T: FromPyObject<'py>,
{
    let invalid = invalid.to_string();
    match dict.get_item(key)? {
        Some(value) => value
            .extract()
            .map(Some)
            .map_err(|_| PyValueError::new_err(invalid.clone())),
        None => Ok(None),
    }
}

fn event_record_to_py(py: Python<'_>, record: &EventRecord) -> PyResult<PyObject> {
    let row = PyDict::new_bound(py);
    row.set_item("event_id", record.event_id.0)?;
    row.set_item("ingest_seq_no", record.ingest_seq_no)?;
    row.set_item("canonical_hash_hex", record.canonical_hash_hex.clone())?;

    let input = PyDict::new_bound(py);
    input.set_item("ts_ns", record.input.ts_ns)?;
    input.set_item("source_id", record.input.source_id.0)?;
    input.set_item("source_seq_no", record.input.source_seq_no)?;
    input.set_item("event_type", record.input.event_type.clone())?;
    input.set_item(
        "vertices",
        record
            .input
            .vertices
            .iter()
            .map(|vertex| vertex.0)
            .collect::<Vec<_>>(),
    )?;

    let attrs = PyDict::new_bound(py);
    for (key, value) in &record.input.attrs {
        match value {
            AttrValue::Bool(v) => attrs.set_item(key, *v)?,
            AttrValue::I64(v) => attrs.set_item(key, *v)?,
            AttrValue::F64(v) => attrs.set_item(key, *v)?,
            AttrValue::Str(v) => attrs.set_item(key, v.clone())?,
        }
    }
    input.set_item("attrs", attrs)?;
    row.set_item("input", input)?;
    Ok(row.into_any().unbind())
}
