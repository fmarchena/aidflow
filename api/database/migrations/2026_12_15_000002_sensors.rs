use laravel::db::Transaction;

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()> {
 tx.query("CREATE TABLE aidflow_sensors(
 id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
 op uuid NOT NULL REFERENCES aidflow_ops(id) ON DELETE CASCADE,
 sponsor uuid NOT NULL REFERENCES aidflow_users(id),
 serial text NOT NULL,kind text NOT NULL CHECK(kind IN ('vehicle','container','chamber')),
 target uuid NOT NULL, trip uuid, settings jsonb NOT NULL,
 started bigint NOT NULL, expires bigint NOT NULL, stopped bigint,
 secret bytea UNIQUE CHECK(octet_length(secret)=32),
 latest bigint, rotated bigint, stopped_by uuid,
 CHECK(expires>started AND (stopped IS NULL OR secret IS NULL))
 )").statement().await?;
 tx.query("CREATE UNIQUE INDEX sensor_identity ON aidflow_sensors(op,lower(serial)) WHERE stopped IS NULL").statement().await?;
 tx.query("CREATE UNIQUE INDEX sensor_target ON aidflow_sensors(op,kind,target) WHERE stopped IS NULL").statement().await?;
 tx.query("CREATE INDEX sensor_history ON aidflow_sensors(op,started DESC)").statement().await?;
 tx.query("CREATE TABLE aidflow_samples(
 binding uuid NOT NULL REFERENCES aidflow_sensors(id) ON DELETE CASCADE,
 at bigint NOT NULL, temp integer NOT NULL CHECK(temp BETWEEN -100000 AND 80000),
 rh integer NOT NULL CHECK(rh BETWEEN 0 AND 100000),
 mv integer CHECK(mv BETWEEN 1000 AND 6000), PRIMARY KEY(binding,at)
 )").statement().await?;
 tx.query("CREATE INDEX sensor_expiry ON aidflow_samples(at)").statement().await?;
 tx.query("CREATE VIEW aidflow_sensors_allowed AS SELECT s.* FROM aidflow_sensors s
 JOIN aidflow_ops o ON o.id=s.op AND o.enabled
 JOIN aidflow_users u ON u.id=s.sponsor AND u.approved AND u.active AND NOT u.force_change
 WHERE s.stopped IS NULL AND s.expires>extract(epoch from clock_timestamp())
 AND (u.role='admin' OR (u.role='manager' AND jsonb_exists(o.snapshot->'members',s.sponsor::text)))").statement().await?;
 Ok(())
}
