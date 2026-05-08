//! Lightweight in-memory pipeline run log. Holds the last N runs so the
//! Settings UI can show recent transcriptions for debugging.

use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use serde::Serialize;
use std::sync::Arc;

const MAX_ITEMS: usize = 50;

#[derive(Clone, Serialize)]
pub struct HistoryItem {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub raw: String,
    pub restructured: String,
    pub duration_ms: u64,
    pub error: Option<String>,
}

#[derive(Clone, Default)]
pub struct History {
    inner: Arc<Mutex<Vec<HistoryItem>>>,
}

impl History {
    pub fn push(&self, item: HistoryItem) {
        let mut v = self.inner.lock();
        v.insert(0, item);
        v.truncate(MAX_ITEMS);
    }
    pub fn list(&self) -> Vec<HistoryItem> {
        self.inner.lock().clone()
    }
    pub fn clear(&self) {
        self.inner.lock().clear();
    }
}
