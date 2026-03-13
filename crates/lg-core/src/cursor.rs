use crate::store::Store;
use lg_types::{EventRecord, TimestampNs};

pub struct ReplayCursor<'a> {
    store: &'a Store,
    pos: usize,
}

impl<'a> ReplayCursor<'a> {
    pub(crate) fn new(store: &'a Store, pos: usize) -> Self {
        Self { store, pos }
    }

    pub fn seek_time(&mut self, ts: TimestampNs) {
        self.pos = self
            .store
            .timestamps_ns
            .partition_point(|probe| *probe < ts);
    }

    pub fn next_event(&mut self) -> Option<EventRecord> {
        let idx = self.pos;
        if idx >= self.store.len() {
            return None;
        }
        self.pos += 1;
        Some(self.store.record_at(idx))
    }

    pub fn state_len(&self) -> usize {
        self.pos.min(self.store.len())
    }
}
