use env_logger::Target;
use futures_util::{SinkExt, StreamExt};
use log::{LevelFilter, error, info, warn};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::{accept_async, tungstenite::Message};
use tokio::time::{Duration, interval};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PriceUpdate {
    symbol: String,
    price: f64,
    source: String,
    timestamp: i64,
}

// Mot de passe encodé !
const DB_URL: &str =
    "postgresql://postgres:Rayan93200%21%3F%21%3F@localhost:5433/stockdb";

async fn handle_client(stream: TcpStream, mut rx: broadcast::Receiver<PriceUpdate>) {
    let addr = stream.peer_addr().unwrap();
    info!("New client connected: {}", addr);

    let ws_stream = match accept_async(stream).await {
        Ok(ws) => ws,
        Err(e) => {
            error!("Handshake failed: {}", e);
            return;
        }
    };

    let (mut write, mut read) = ws_stream.split();

    let welcome = serde_json::json!({
        "type": "connected",
        "message": "Connected to stock price feed"
    });
    let _ = write.send(Message::Text(welcome.to_string())).await;

    loop {
        tokio::select! {
            Ok(update) = rx.recv() => {
                if let Ok(json) = serde_json::to_string(&update) {
                    if write.send(Message::Text(json)).await.is_err() {
                        info!("Client disconnected: {}", addr);
                        break;
                    }
                }
            }

            msg = read.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        info!("Received from {}: {}", addr, text);
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        info!("Client closed: {}", addr);
                        break;
                    }
                    Some(Err(e)) => {
                        warn!("WebSocket error: {}", e);
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    info!("Connection handler finished: {}", addr);
}

async fn poll_database(pool: &PgPool, tx: &broadcast::Sender<PriceUpdate>) -> Result<(), sqlx::Error> {
    let prices = sqlx::query_as::<_, (String, f64, String, i64)>(
        r#"
        SELECT DISTINCT ON (symbol, source)
            symbol, price, source, timestamp
        FROM stock_prices
        ORDER BY symbol, source, timestamp DESC
        "#
    )
    .fetch_all(pool)
    .await?;

    for (symbol, price, source, timestamp) in prices {
        let update = PriceUpdate { symbol, price, source, timestamp };
        let _ = tx.send(update);
    }

    Ok(())
}

async fn database_poller(pool: PgPool, tx: broadcast::Sender<PriceUpdate>) {
    let mut interval = interval(Duration::from_secs(5));
    loop {
        interval.tick().await;
        if let Err(e) = poll_database(&pool, &tx).await {
            error!("Database poll error: {}", e);
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::new()
        .target(Target::Stdout)
        .filter_level(LevelFilter::Info)
        .init();

    // On utilise directement l'URL fixée
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(DB_URL)
        .await?;
    info!("Connected to database");

    let (tx, _rx) = broadcast::channel::<PriceUpdate>(100);

    let tx_clone = tx.clone();
    tokio::spawn(async move {
        database_poller(pool, tx_clone).await;
    });

    let listener = TcpListener::bind("127.0.0.1:9001").await?;
    info!("WebSocket server listening on ws://127.0.0.1:9001");


    while let Ok((stream, _)) = listener.accept().await {
        let rx = tx.subscribe();
        tokio::spawn(handle_client(stream, rx));
    }

    Ok(())
}
