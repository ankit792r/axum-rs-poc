use mongodb::bson::{Bson, Document};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default)]
pub struct MemDocument {
    documents: Vec<Document>,
    unique: Vec<Vec<String>>,
    indexes: Vec<Vec<String>>,
}

#[derive(Clone, Default)]
pub struct MemoryDB {
    inner: Arc<Mutex<HashMap<String, MemDocument>>>,
}

impl MemoryDB {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, MemDocument>> {
        self.inner.lock().expect("memory database lock")
    }
}
