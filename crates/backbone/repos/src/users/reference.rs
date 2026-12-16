use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use crate::users::{User, UserRepository};

pub struct ReferenceUserRepo {
    // Thread-safe map storing users by ID
    store: Arc<Mutex<HashMap<String, User>>>,
}

impl ReferenceUserRepo {
    pub fn new() -> Self {
        Self {
            store: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl UserRepository for ReferenceUserRepo {
    fn create(&self, user: User) -> Result<User, crate::errors::RepoError> {
        todo!()
    }

    fn get_by_id(&self, id: &str) -> Result<Option<User>, crate::errors::RepoError> {
        todo!()
    }

    fn update(&self, user: User) -> Result<User, crate::errors::RepoError> {
        todo!()
    }

    fn delete(&self, id: &str) -> Result<bool, crate::errors::RepoError> {
        todo!()
    }
}
