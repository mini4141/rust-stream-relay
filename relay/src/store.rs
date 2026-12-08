use crate::node::Node;
use anyhow::Result;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::sync::Arc;
use std::time::Duration;

/// Relay stats table: `stats(node, received, forwarded, deduped, updated_at)`.
pub async fn open(data_dir: &str) -> Result<SqlitePool> {
    std::fs::create_dir_all(data_dir)?;
    let opts = SqliteConnectOptions::new()
        .filename(format!("{data_dir}/relay.db"))
        .create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(opts)
        .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS stats (
            node TEXT PRIMARY KEY,
            received INTEGER NOT NULL,
            forwarded INTEGER NOT NULL,
            deduped INTEGER NOT NULL,
            updated_at TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await?;
    Ok(pool)
}

pub async fn flush(pool: &SqlitePool, node: &Node) -> Result<()> {
    let s = node.snapshot();
    sqlx::query(
        "INSERT INTO stats (node, received, forwarded, deduped, updated_at)
         VALUES (?1, ?2, ?3, ?4, datetime('now'))
         ON CONFLICT(node) DO UPDATE SET received = ?2, forwarded = ?3, deduped = ?4, updated_at = datetime('now')",
    )
    .bind(&s.node)
    .bind(s.received as i64)
    .bind(s.forwarded as i64)
    .bind(s.deduped as i64)
    .execute(pool)
    .await?;
    Ok(())
}

pub fn spawn_flusher(pool: SqlitePool, node: Arc<Node>) {
    tokio::spawn(async move {
        loop {
            if let Err(e) = flush(&pool, &node).await {
                tracing::warn!(error = %e, "stats flush failed");
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sinks::Sinks;

    #[tokio::test]
    async fn counters_are_written_to_the_stats_table() {
        let dir = std::env::temp_dir().join(format!("relay-test-{}", uuid::Uuid::new_v4()));
        let pool = open(dir.to_str().unwrap()).await.unwrap();
        let node = Node::new("t", Sinks::none(), None);
        node.metrics.received.inc_by(3);
        flush(&pool, &node).await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT received FROM stats WHERE node = 't'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(n, 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
