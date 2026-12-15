use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE TABLE aidflow_road (
       id uuid PRIMARY KEY, op uuid NOT NULL REFERENCES aidflow_ops(id), place bigint NOT NULL,
       author uuid NOT NULL REFERENCES aidflow_users(id), created timestamptz NOT NULL DEFAULT now(),
       expires timestamptz NOT NULL, minutes integer NOT NULL CHECK (minutes BETWEEN 0 AND 180),
       closed boolean NOT NULL, approved_by uuid REFERENCES aidflow_users(id),
       approved_at timestamptz, withdrawn_by uuid REFERENCES aidflow_users(id),
       withdrawn_at timestamptz, CHECK (closed OR minutes>0),
       CHECK (expires>created AND expires<=created+interval '1 hour'),
       CHECK (author<>approved_by)
    )").statement().await?;
    tx.query("CREATE INDEX aidflow_road_recent ON aidflow_road(op,expires)")
        .statement()
        .await?;
    tx.query("CREATE INDEX aidflow_road_expiry ON aidflow_road(expires)")
        .statement()
        .await?;
    tx.query("CREATE UNIQUE INDEX aidflow_road_active ON aidflow_road(op,author,place) WHERE withdrawn_at IS NULL").statement().await?;
    Ok(())
}
