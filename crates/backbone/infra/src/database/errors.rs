use mongodb::error::{ErrorKind, WriteFailure};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// A unique index (or `_id`) refused the write.
    #[error("a unique index rejected the write")]
    Duplicate,
    #[error("unsupported database operation: {0}")]
    Unsupported(String),
    #[error("encoding a document: {0}")]
    Encode(#[from] mongodb::bson::ser::Error),
    #[error("decoding a document: {0}")]
    Decode(#[from] mongodb::bson::de::Error),
    #[error(transparent)]
    Mongo(mongodb::error::Error),
}

const DUPLICATE_KEY: i32 = 11000;

impl From<mongodb::error::Error> for DbError {
    fn from(error: mongodb::error::Error) -> Self {
        match error.kind.as_ref() {
            ErrorKind::Write(WriteFailure::WriteError(write)) if write.code == DUPLICATE_KEY => {
                Self::Duplicate
            }
            ErrorKind::Command(command) if command.code == DUPLICATE_KEY => Self::Duplicate,
            _ => Self::Mongo(error),
        }
    }
}
