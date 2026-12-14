use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>)->laravel::Result<()>{
    tx.query("CREATE TABLE operations (
        token_hash bytea PRIMARY KEY,
        revision integer NOT NULL DEFAULT 0,
        snapshot text NOT NULL,
        expires_at timestamptz NOT NULL DEFAULT (now()+interval '24 hours')
    )").statement().await?;
    tx.query("CREATE INDEX operations_expiry ON operations (expires_at)").statement().await?;
    Ok(())
}
