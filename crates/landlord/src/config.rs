use std::time::Duration;

use config::{ConfigError, Environment, File};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub enum DbType {
    MongoDB,
    Reference,
}

#[derive(Debug, Deserialize)]
pub struct DatabaseConfig {
    pub db_type: DbType,
}

#[derive(Debug, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub request_timeout: Option<Duration>,
}

impl ServerConfig {
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
}

impl Config {
    pub fn new() -> Result<Self, ConfigError> {
        dotenvy::dotenv().ok();

        let c = config::Config::builder()
            .add_source(File::with_name("config.toml"))
            .add_source(File::with_name("config.override.toml").required(false))
            .add_source(Environment::default())
            .build()?;

        c.try_deserialize()
    }
}
