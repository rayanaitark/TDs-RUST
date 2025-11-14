use crate::models::StockPrice;
use sqlx::{postgres::PgPoolOptions, PgPool};

pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
}

pub async fn save_price(pool: &PgPool, p: &StockPrice) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO stock_prices(symbol, price, source, timestamp)
        VALUES ($1, $2, $3, $4)
        "#
    )
    .bind(&p.symbol)
    .bind(p.price)
    .bind(&p.source)
    .bind(p.timestamp)
    .execute(pool)
    .await?;

    Ok(())
}
