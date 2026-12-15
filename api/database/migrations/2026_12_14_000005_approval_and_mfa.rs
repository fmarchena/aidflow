use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Existing password verifiers remain untouched. Bootstrap administrators
    // and accounts already using a personal password retain their access.
    tx.query(
        "ALTER TABLE aidflow_users
        ADD COLUMN approved boolean NOT NULL DEFAULT true,
        ADD COLUMN mfa_seed bytea CHECK (octet_length(mfa_seed)=48),
        ADD COLUMN mfa_step bigint NOT NULL DEFAULT -1,
        ADD CONSTRAINT aidflow_activation CHECK (approved OR force_change)",
    )
    .statement()
    .await?;
    tx.query(
        "UPDATE aidflow_users SET approved=false,revision=revision+1
        WHERE force_change AND role<>'admin' AND last_login IS NULL",
    )
    .statement()
    .await?;
    tx.query(
        "UPDATE aidflow_sessions s SET revoked_at=now() FROM aidflow_users u
        WHERE u.id=s.user_id AND NOT u.approved AND s.revoked_at IS NULL",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE aidflow_sessions
        ADD COLUMN setup_seed bytea CHECK (octet_length(setup_seed)=48),
        ADD COLUMN setup_until timestamptz,
        ADD COLUMN setup_attempts integer NOT NULL DEFAULT 0",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE TABLE aidflow_recovery (
        user_id uuid NOT NULL REFERENCES aidflow_users(id) ON DELETE CASCADE,
        verifier bytea NOT NULL CHECK (octet_length(verifier)=32),
        PRIMARY KEY(user_id,verifier))",
    )
    .statement()
    .await?;
    tx.query("CREATE INDEX aidflow_auth_audit_time ON aidflow_auth_audit(created_at)")
        .statement()
        .await?;
    Ok(())
}
