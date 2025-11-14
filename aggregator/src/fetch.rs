use crate::models::StockPrice;
use chrono::Utc;
use serde::Deserialize;
use std::env;

#[derive(Deserialize, Debug)]
struct GlobalQuote {
    #[serde(rename = "Global Quote")]
    quote: Quote,
}

#[derive(Deserialize, Debug)]
struct Quote {
    #[serde(rename = "01. symbol")]
    symbol: String,
    #[serde(rename = "05. price")]
    price: String,
}

pub async fn fetch_alpha_vantage(symbol: &str) -> Result<StockPrice, Box<dyn std::error::Error>> {
    let api_key = env::var("ALPHA_VANTAGE_KEY")?;
    let url = format!(
        "https://www.alphavantage.co/query?function=GLOBAL_QUOTE&symbol={}&apikey={}",
        symbol, api_key
    );

    let resp = reqwest::get(url).await?.json::<GlobalQuote>().await?;
    let price: f64 = resp.quote.price.parse()?;

    Ok(StockPrice {
        symbol: symbol.into(),
        price,
        source: "alpha_vantage".into(),
        timestamp: Utc::now().timestamp(),
    })
}

#[derive(Deserialize)]
struct FinnResp {
    c: f64, // current price
}

pub async fn fetch_finnhub(symbol: &str) -> Result<StockPrice, Box<dyn std::error::Error>> {
    let api_key = env::var("FINNHUB_KEY")?; // plus propre !

    let url = format!(
        "https://finnhub.io/api/v1/quote?symbol={}&token={}",
        symbol, api_key
    );

    let resp = reqwest::get(url).await?.json::<FinnResp>().await?;

    if resp.c <= 0.0 {
        return Err("Finnhub returned invalid price (0)".into());
    }

    Ok(StockPrice {
        symbol: symbol.into(),
        price: resp.c,
        source: "finnhub".into(),
        timestamp: Utc::now().timestamp(),
    })
}
