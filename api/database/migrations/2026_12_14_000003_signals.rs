use laravel::db::Transaction;
pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()>{
 tx.query("CREATE TABLE aidflow_feeds(source text NOT NULL, key text NOT NULL, fetched bigint NOT NULL, data jsonb NOT NULL, until_at bigint NOT NULL, PRIMARY KEY(source,key))").statement().await?;
 tx.query("CREATE TABLE aidflow_sources(source text PRIMARY KEY,fetched bigint NOT NULL,status text NOT NULL)").statement().await?;
 Ok(())
}
