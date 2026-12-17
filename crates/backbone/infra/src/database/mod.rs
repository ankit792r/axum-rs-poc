pub mod errors;

use mongodb::{Client, Collection, Database, bson::doc, options::ClientOptions};

use errors::DbError;
use serde::Serialize;

pub struct MongoDB {
    database: Database,
}

impl MongoDB {
    pub async fn connect(uri: &str, db: &str) -> Result<Self, DbError> {
        let mut opt = ClientOptions::parse(uri).await?;
        opt.app_name = Some("axum-rm".into());

        let db = Client::with_options(opt)?.database(db);
        db.run_command(doc! { "ping": 1}).await?;

        Ok(Self { database: db })
    }

    pub async fn collection<T>(&self, name: &str) -> Collection<T>
    where
        T: Sync + Send + Serialize,
    {
        self.database.collection(name)
    }
}
