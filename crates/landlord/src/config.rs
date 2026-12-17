use config::{ConfigError, Environment, File};
use infra::cache::CacheConfig;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub request_timeout_seconds: u16,
}

impl ServerConfig {
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub cache: CacheConfig,
}

impl Config {
    pub fn new() -> Result<Self, ConfigError> {
        dotenvy::dotenv().ok();

        let c = config::Config::builder()
            .add_source(File::with_name("Docsy.toml"))
            .add_source(File::with_name("Docsy.override.toml").required(false))
            .add_source(Environment::default())
            .build()?;

        c.try_deserialize()
    }
}
