use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::user_model::{RepoError, User};

pub trait UserRepository {
    fn create(&self, user: User) -> Result<User, RepoError>;
    fn get_by_id(&self, id: &str) -> Result<Option<User>, RepoError>;
    fn update(&self, user: User) -> Result<User, RepoError>;
    fn delete(&self, id: &str) -> Result<bool, RepoError>;
}

pub struct InMemoryUserRepo {
    // Thread-safe map storing users by ID
    store: Arc<Mutex<HashMap<String, User>>>,
}

impl InMemoryUserRepo {
    pub fn new() -> Self {
        Self {
            store: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl UserRepository for InMemoryUserRepo {
    fn create(&self, user: User) -> Result<User, RepoError> {
        let mut db = self.store.lock().unwrap();
        if db.contains_key(&user.id) {
            return Err(RepoError::AlreadyExists);
        }
        db.insert(user.id.clone(), user.clone());
        Ok(user)
    }

    fn get_by_id(&self, id: &str) -> Result<Option<User>, RepoError> {
        let db = self.store.lock().unwrap();
        Ok(db.get(id).cloned())
    }

    fn update(&self, user: User) -> Result<User, RepoError> {
        let mut db = self.store.lock().unwrap();
        if !db.contains_key(&user.id) {
            return Err(RepoError::NotFound);
        }
        db.insert(user.id.clone(), user.clone());
        Ok(user)
    }

    fn delete(&self, id: &str) -> Result<bool, RepoError> {
        let mut db = self.store.lock().unwrap();
        Ok(db.remove(id).is_some())
    }
}

pub struct MongoUserRepo {
    // In a real app, this holds: collection: mongodb::sync::Collection<User>
    connection_uri: String,
    collection_name: String,
}

impl MongoUserRepo {
    pub fn new(uri: &str, collection: &str) -> Self {
        Self {
            connection_uri: uri.to_string(),
            collection_name: collection.to_string(),
        }
    }
}

impl UserRepository for MongoUserRepo {
    fn create(&self, user: User) -> Result<User, RepoError> {
        println!(
            "[MongoDB @ {}/{}] Executing insert_one({:?})",
            self.connection_uri, self.collection_name, user
        );
        // Real code: self.collection.insert_one(&user).run()?;
        Ok(user)
    }

    fn get_by_id(&self, id: &str) -> Result<Option<User>, RepoError> {
        println!(
            "[MongoDB @ {}/{}] Executing find_one(doc! {{ \"id\": \"{}\" }})",
            self.connection_uri, self.collection_name, id
        );
        // Real code: Ok(self.collection.find_one(doc! { "id": id }).run()?)
        Ok(Some(User {
            id: id.to_string(),
            username: "mongo_alice".to_string(),
            email: "alice@mongo.local".to_string(),
        }))
    }

    fn update(&self, user: User) -> Result<User, RepoError> {
        println!(
            "[MongoDB @ {}/{}] Executing replace_one(id: {}, ...)",
            self.connection_uri, self.collection_name, user.id
        );
        // Real code: self.collection.replace_one(doc! { "id": &user.id }, &user).run()?;
        Ok(user)
    }

    fn delete(&self, id: &str) -> Result<bool, RepoError> {
        println!(
            "[MongoDB @ {}/{}] Executing delete_one(id: {})",
            self.connection_uri, self.collection_name, id
        );
        // Real code: let res = self.collection.delete_one(doc! { "id": id }).run()?;
        Ok(true)
    }
}
