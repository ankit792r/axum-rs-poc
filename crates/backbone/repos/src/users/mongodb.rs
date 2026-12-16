use crate::users::UserRepository;

pub struct MongoDBUserRepo {
    // In a real app, this holds: collection: mongodb::sync::Collection<User>
    connection_uri: String,
    collection_name: String,
}

impl MongoDBUserRepo {
    pub fn new(uri: &str, collection: &str) -> Self {
        Self {
            connection_uri: uri.to_string(),
            collection_name: collection.to_string(),
        }
    }
}

impl UserRepository for MongoDBUserRepo {
    fn create(&self, user: super::User) -> Result<super::User, crate::errors::RepoError> {
        todo!()
    }

    fn get_by_id(&self, id: &str) -> Result<Option<super::User>, crate::errors::RepoError> {
        todo!()
    }

    fn update(&self, user: super::User) -> Result<super::User, crate::errors::RepoError> {
        todo!()
    }

    fn delete(&self, id: &str) -> Result<bool, crate::errors::RepoError> {
        todo!()
    }
}
