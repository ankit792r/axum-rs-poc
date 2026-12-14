
#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub id: String,
    pub username: String,
    pub email: String,
}

#[derive(Debug, PartialEq)]
pub enum RepoError {
    NotFound,
    AlreadyExists,
    DatabaseError(String),
}
