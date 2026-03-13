use anyhow::Result;
use lg_core::Store;
use lg_types::{EventRecord, EventSchema};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
struct StoreSnapshot {
    schemas: Vec<EventSchema>,
    records: Vec<EventRecord>,
}

pub fn write_store_snapshot(path: impl AsRef<Path>, store: &Store) -> Result<()> {
    let mut records = Vec::with_capacity(store.len());
    for i in 0..store.len() {
        records.push(store.record_at(i));
    }
    let snapshot = StoreSnapshot {
        schemas: store.schemas.all(),
        records,
    };
    let writer = BufWriter::new(File::create(path)?);
    serde_json::to_writer(writer, &snapshot)?;
    Ok(())
}

pub fn restore_store(path: impl AsRef<Path>) -> Result<Store> {
    let path = path.as_ref();
    let reader = BufReader::new(File::open(path)?);
    let snapshot = match serde_json::from_reader::<_, StoreSnapshot>(reader) {
        Ok(snapshot) => snapshot,
        Err(_) => {
            let legacy_reader = BufReader::new(File::open(path)?);
            let records: Vec<EventRecord> = serde_json::from_reader(legacy_reader)?;
            StoreSnapshot {
                schemas: Vec::new(),
                records,
            }
        }
    };
    restore_snapshot(snapshot)
}

pub fn restore_store_with_schemas(
    path: impl AsRef<Path>,
    schemas: Vec<EventSchema>,
) -> Result<Store> {
    let path = path.as_ref();
    let reader = BufReader::new(File::open(path)?);
    let snapshot = match serde_json::from_reader::<_, StoreSnapshot>(reader) {
        Ok(snapshot) => StoreSnapshot {
            schemas,
            records: snapshot.records,
        },
        Err(_) => {
            let legacy_reader = BufReader::new(File::open(path)?);
            let records: Vec<EventRecord> = serde_json::from_reader(legacy_reader)?;
            StoreSnapshot { schemas, records }
        }
    };
    restore_snapshot(snapshot)
}

fn restore_snapshot(snapshot: StoreSnapshot) -> Result<Store> {
    let mut store = Store::new();
    store.register_schemas(snapshot.schemas)?;
    for rec in snapshot.records {
        store.ingest(rec.input)?;
    }
    Ok(store)
}
