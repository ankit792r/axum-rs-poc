use landlord::config::Config;
use repos::{tables::TableRepository, users::{UserRepository, mongodb::MongoDBUserRepo}};

pub struct Repository<'a> {
    user_repo: &'a dyn UserRepository,
    table_repo: &'a dyn TableRepository,
}

impl<'a> Repository<'a> {
    fn new(self, user_repo: &'a dyn UserRepository, table_repo: &'a dyn TableRepository) -> Self {
        Repository {
            user_repo: user_repo,
            table_repo: table_repo,
        }
    }

    fn init(conf: Config) -> Self {
        let ur: UserRepository = match conf.database.db_type {
            landlord::config::DbType::MongoDB => &MongoDBUserRepo::new("", ""),
            landlord::config::DbType::Reference => todo!(),
        };
    }
}
