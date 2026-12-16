#[derive(Debug, PartialEq)]
pub enum RepoError {
    NotFound,
    AlreadyExists,
    DatabaseError(String),
}
