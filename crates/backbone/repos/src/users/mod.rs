pub mod mongodb;
pub mod reference;

use crate::errors::RepoError;

#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub id: String,
    pub username: String,
    pub email: String,
}

pub trait UserRepository {
    fn create(&self, user: User) -> Result<User, RepoError>;
    fn get_by_id(&self, id: &str) -> Result<Option<User>, RepoError>;
    fn update(&self, user: User) -> Result<User, RepoError>;
    fn delete(&self, id: &str) -> Result<bool, RepoError>;
}
