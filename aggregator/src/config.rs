use std::env;

pub struct Config {
    pub symbols: Vec<String>,
    pub database_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        let symbols = env::var("SYMBOLS")
            .unwrap_or_else(|_| "AAPL,GOOGL,MSFT".into())
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();
        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgresql://user:Rayan93200!?!?@localhost/stockdb".into());
        Self { symbols, database_url }
    }
}

