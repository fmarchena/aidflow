use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE TABLE aidflow_gps (
        id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
        op uuid NOT NULL REFERENCES aidflow_ops(id) ON DELETE CASCADE,
        vehicle uuid NOT NULL,
        actor uuid NOT NULL UNIQUE REFERENCES aidflow_users(id) ON DELETE CASCADE,
        sponsor uuid NOT NULL REFERENCES aidflow_users(id) ON DELETE CASCADE,
        source text NOT NULL CHECK (source IN ('phone','external','traccar')),
        device bigint NOT NULL DEFAULT 0,
        accepted_at timestamptz,
        expires_at timestamptz NOT NULL,
        secret bytea UNIQUE,
        issued_at timestamptz,
        latest bigint,
        UNIQUE(op, vehicle),
        CHECK (actor <> sponsor),
        CHECK ((source='traccar' AND device>0) OR (source<>'traccar' AND device=0)),
        CHECK (secret IS NULL OR (octet_length(secret)=32 AND accepted_at IS NOT NULL AND issued_at IS NOT NULL))
    )").statement().await?;
    tx.query(
        "CREATE TABLE aidflow_fixes (
        track uuid NOT NULL REFERENCES aidflow_gps(id) ON DELETE CASCADE,
        at_ms bigint NOT NULL,
        lat double precision NOT NULL CHECK (lat BETWEEN -90 AND 90),
        lon double precision NOT NULL CHECK (lon BETWEEN -180 AND 180),
        accuracy double precision CHECK (accuracy>0 AND accuracy<=10000),
        PRIMARY KEY(track, at_ms)
    )",
    )
    .statement()
    .await?;
    tx.query("CREATE INDEX aidflow_fixes_expiry ON aidflow_fixes(at_ms)")
        .statement()
        .await?;
    // Reads and writes independently enforce the same scope, even before a purge runs.
    tx.query(
        "CREATE VIEW aidflow_gps_allowed AS
        SELECT g.* FROM aidflow_gps g
        JOIN aidflow_ops o ON o.id=g.op AND o.enabled
        JOIN aidflow_users u ON u.id=g.actor AND u.active AND NOT u.force_change
        JOIN aidflow_users c ON c.id=g.sponsor AND c.active AND NOT c.force_change
        WHERE g.expires_at>now()
          AND u.role IN ('driver','volunteer','responder')
          AND c.role IN ('admin','manager','dispatcher')
          AND (c.role='admin' OR jsonb_exists(o.snapshot->'members',g.sponsor::text))
          AND jsonb_exists(o.snapshot->'members',g.actor::text)
          AND EXISTS (SELECT 1 FROM jsonb_array_elements(o.snapshot->'vehicles') AS v
                      WHERE v->>'id'=g.vehicle::text)
          AND (g.source<>'phone' OR g.issued_at IS NULL OR
               COALESCE(to_timestamp(g.latest/1000.0),g.issued_at)>now()-interval '3 minutes')
    ",
    )
    .statement()
    .await?;
    Ok(())
}
