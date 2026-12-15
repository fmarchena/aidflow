use laravel::db::Transaction;

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()>{
 tx.query("CREATE TABLE aidflow_ops (
 id uuid PRIMARY KEY, enabled boolean NOT NULL DEFAULT true, revision integer NOT NULL DEFAULT 1,
 snapshot jsonb NOT NULL, updated timestamptz NOT NULL DEFAULT now())").statement().await?;
 tx.query("CREATE TABLE aidflow_actions (op uuid NOT NULL REFERENCES aidflow_ops(id), nonce uuid NOT NULL, actor uuid NOT NULL,
 revision integer NOT NULL, action jsonb NOT NULL, at timestamptz NOT NULL DEFAULT now(), PRIMARY KEY(op,nonce), UNIQUE(op,revision))").statement().await?;
 tx.query("CREATE INDEX aidflow_members_ix ON aidflow_ops USING gin ((snapshot->'members'))").statement().await?;
 Ok(())
}
