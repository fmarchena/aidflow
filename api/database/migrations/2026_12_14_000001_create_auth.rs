use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE aidflow_users (
            id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
            username text UNIQUE NOT NULL CHECK (username ~ '^[a-z0-9][a-z0-9._-]{2,39}$'),
            role text NOT NULL CHECK (role IN ('admin','manager','dispatcher','warehouse','driver',
                'volunteer','responder','observer','auditor')),
            active boolean NOT NULL DEFAULT true,
            revision integer NOT NULL DEFAULT 0,
            salt bytea NOT NULL CHECK (octet_length(salt)=16),
            verifier bytea NOT NULL CHECK (octet_length(verifier)=32),
            iterations integer NOT NULL DEFAULT 600000 CHECK (iterations BETWEEN 600000 AND 2000000),
            force_change boolean NOT NULL DEFAULT true,
            temporary_until timestamptz DEFAULT (now()+interval '24 hours'),
            failures integer NOT NULL DEFAULT 0,
            failure_window timestamptz,
            locked_until timestamptz,
            created_at timestamptz NOT NULL DEFAULT now(),
            changed_at timestamptz NOT NULL DEFAULT now(),
            last_login timestamptz,
            CHECK (force_change=(temporary_until IS NOT NULL))
        )",
    ).statement().await?;
    tx.query(
        "CREATE TABLE aidflow_sessions (
            token_hash bytea PRIMARY KEY CHECK (octet_length(token_hash)=32),
            user_id uuid NOT NULL REFERENCES aidflow_users(id),
            created_at timestamptz NOT NULL DEFAULT now(),
            activity timestamptz NOT NULL DEFAULT now(),
            expires_at timestamptz NOT NULL,
            revoked_at timestamptz
        )",
    )
    .statement()
    .await?;
    tx.query("CREATE INDEX aidflow_sessions_by_user ON aidflow_sessions(user_id,expires_at)")
        .statement()
        .await?;
    tx.query("CREATE INDEX aidflow_sessions_by_expiry ON aidflow_sessions(expires_at)")
        .statement()
        .await?;
    tx.query(
        "CREATE TABLE aidflow_auth_audit (
            sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            created_at timestamptz NOT NULL DEFAULT now(),
            event text NOT NULL,
            actor_id uuid REFERENCES aidflow_users(id),
            target_id uuid REFERENCES aidflow_users(id),
            detail text NOT NULL DEFAULT ''
        )",
    )
    .statement()
    .await?;
    Ok(())
}
