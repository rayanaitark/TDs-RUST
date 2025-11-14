mod models;
mod fetch;
mod db;
mod config;

use crate::{
    config::Config,
    db::{connect, save_price},
    fetch::fetch_finnhub,
};

use tokio::time::{interval, Duration};
use tokio::signal;
use tracing::{info, error};
use sqlx::PgPool;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {

    dotenvy::dotenv().ok();
    println!("DATABASE_URL = {}", std::env::var("DATABASE_URL").unwrap());


    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("info"))
        .init();


    info!("Starting stock price aggregator");

    // Charger config (symbols + DATABASE_URL)
    let cfg = Config::from_env();

    // Connexion PostgreSQL
    let pool = connect(&cfg.database_url).await?;
    info!("Connected to database");

    let mut every_minute = interval(Duration::from_secs(60));

    loop {
        tokio::select! {
            _ = every_minute.tick() => {
                if let Err(e) = fetch_and_save_all(&pool, &cfg.symbols).await {
                    error!("Fetch cycle error: {e}");
                }
            }
            _ = signal::ctrl_c() => {
                info!("Shutdown signal received");
                break;
            }
        }
    }

    info!("Closing database connections...");
    pool.close().await;
    info!("Shutdown complete");

    Ok(())
}

async fn fetch_and_save_all(pool: &PgPool, symbols: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    info!("Starting fetch cycle for {} symbols", symbols.len());

    for symbol in symbols {
        match fetch_finnhub(symbol).await {
            Ok(p) => {
                if let Err(e) = save_price(pool, &p).await {
                    error!("Save finnhub failed: {e}");
                }
            }
            Err(e) => error!("Fetch finnhub failed for {symbol}: {e}"),
        }
    }

    info!("Completed fetch cycle");
    Ok(())
}
