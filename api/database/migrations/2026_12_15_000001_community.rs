use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE aidflow_community (
 id uuid PRIMARY KEY, op uuid REFERENCES aidflow_ops(id), data jsonb NOT NULL,
 capability bytea UNIQUE NOT NULL CHECK(octet_length(capability)=32),
 contact bytea, contact_key bytea,
 created timestamptz NOT NULL DEFAULT now(), updated timestamptz NOT NULL DEFAULT now()
 )",
    )
    .statement()
    .await?;
    tx.query("CREATE INDEX community_inbox ON aidflow_community(op,created DESC)")
        .statement()
        .await?;
    tx.query("CREATE INDEX community_contact ON aidflow_community(contact_key,created)")
        .statement()
        .await?;
    tx.query("CREATE INDEX community_age ON aidflow_community(created)")
        .statement()
        .await?;
    tx.query(
        "CREATE INDEX community_calls ON aidflow_ops USING gin ((snapshot->'calls')) WHERE enabled",
    )
    .statement()
    .await?;
    Ok(())
}
