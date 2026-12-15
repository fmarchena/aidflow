//! Administrator mutations use optimistic revision checks and serialize changes
//! to the administrative roster. An administrator cannot remove their own access.
use super::*;
use uuid::Uuid;

#[derive(Serialize)]
pub(super) struct Record {
    #[serde(flatten)]
    user: User,
    active: bool,
    revision: i32,
    force_change: bool,
    approved: bool,
    mfa: bool,
    locked: bool,
    expired: bool,
    last_login: i64,
    sessions: i64,
}

#[derive(Serialize)]
pub(super) struct Entry {
    at: i64,
    event: String,
    actor: String,
    target: String,
    detail: String,
}

#[derive(Serialize)]
pub(super) struct Issued {
    user: User,
    temporary_password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct New {
    username: String,
    role: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    id: Uuid,
    role: String,
    active: bool,
    revision: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    id: Uuid,
    revision: i32,
}

fn role(value: &str) -> laravel::Result<()> {
    if !matches!(
        value,
        "admin"
            | "manager"
            | "dispatcher"
            | "warehouse"
            | "driver"
            | "volunteer"
            | "responder"
            | "observer"
            | "auditor"
    ) {
        return Err(laravel::abort(422));
    }
    Ok(())
}

async fn admin(r: &Request) -> laravel::Result<User> {
    let u = require(r).await?;
    if u.role != "admin" {
        return Err(laravel::abort(403));
    }
    Ok(u)
}

async fn editing(tx: &mut Transaction<'_>, r: &Request, actor: &User) -> laravel::Result<()> {
    // Different administrators editing each other must not deadlock or both succeed.
    db::query!(tx, "SELECT pg_advisory_xact_lock(77012481)")
        .select_one()
        .await?;
    db::query!(
        tx,
        "SELECT 1 FROM aidflow_users WHERE username={actor.username} AND active
        AND approved AND NOT force_change AND role='admin' FOR UPDATE"
    )
    .select_one()
    .await?
    .or_abort(403)?;
    current(tx, r, &actor.id).await?;
    let hash = key(r)?;
    db::query!(tx,"SELECT 1 FROM aidflow_sessions WHERE token_hash={hash} AND created_at>now()-interval '10 minutes'")
        .select_one().await?.or_abort(412)?;
    Ok(())
}

async fn target(
    tx: &mut Transaction<'_>,
    r: &Request,
    actor: &User,
    id: &str,
    revision: i32,
) -> laravel::Result<()> {
    if actor.id == id {
        return Err(laravel::abort(403));
    }
    editing(tx, r, actor).await?;
    db::query!(
        tx,
        "SELECT 1 FROM aidflow_users WHERE id={id}::text::uuid AND revision={revision} FOR UPDATE"
    )
    .select_one()
    .await?
    .or_abort(409)?;
    Ok(())
}

pub(super) async fn users(r: Request) -> laravel::Result<Json<Vec<Record>>> {
    admin(&r).await?;
    let rows=db::query!("SELECT u.id::text AS id,u.username,u.role,u.revision,u.active,u.approved,u.force_change,u.mfa_seed IS NOT NULL AS mfa,
        COALESCE(u.locked_until>now(),false) AS locked,
        COALESCE(u.temporary_until<=now(),false) AS expired,
        COALESCE((extract(epoch FROM u.last_login)*1000)::bigint,0) AS last_login,
        (SELECT count(*) FROM aidflow_sessions s WHERE s.user_id=u.id AND s.revoked_at IS NULL AND s.expires_at>now()
        AND s.activity>now()-interval '30 minutes') AS sessions
        FROM aidflow_users u ORDER BY u.username").select().await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(Record {
            user: User::from_row(&row)?,
            active: row.try_get("active")?,
            approved: row.try_get("approved")?,
            mfa: row.try_get("mfa")?,
            revision: row.try_get("revision")?,
            force_change: row.try_get("force_change")?,
            locked: row.try_get("locked")?,
            expired: row.try_get("expired")?,
            last_login: row.try_get("last_login")?,
            sessions: row.try_get("sessions")?,
        });
    }
    Ok(Json(out))
}

pub(super) async fn events(r: Request) -> laravel::Result<Json<Vec<Entry>>> {
    let actor = require(&r).await?;
    if !matches!(actor.role.as_str(), "admin" | "auditor") {
        return Err(laravel::abort(403));
    }
    let rows = db::query!(
        "SELECT (extract(epoch FROM a.created_at)*1000)::bigint AS at, a.event, a.detail,
        COALESCE(u.username,'') AS actor,COALESCE(t.username,'') AS target
        FROM aidflow_auth_audit a LEFT JOIN aidflow_users u ON a.actor_id=u.id
        LEFT JOIN aidflow_users t ON a.target_id=t.id ORDER BY a.sequence DESC LIMIT 100"
    )
    .select()
    .await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(Entry {
            at: row.try_get("at")?,
            event: row.try_get("event")?,
            actor: row.try_get("actor")?,
            target: row.try_get("target")?,
            detail: row.try_get("detail")?,
        });
    }
    Ok(Json(out))
}

pub(super) async fn create(r: Request) -> laravel::Result<Json<Issued>> {
    let actor = admin(&r).await?;
    let input: New = read(&r)?;
    let name = normalize(&input.username)?;
    role(&input.role)?;
    let temporary_password = secret(16)?;
    let (salt, verifier) = derive(temporary_password.clone()).await?;
    let mut tx = db::begin().await?;
    editing(&mut tx, &r, &actor).await?;
    let row = db::query!(
        tx,
        "INSERT INTO aidflow_users(username,role,salt,verifier,approved)
        VALUES ({name},{input.role},{salt},{verifier},false) ON CONFLICT (username) DO NOTHING
        RETURNING id::text AS id,username,role"
    )
    .insert_returning()
    .await?
    .or_abort(409)?;
    let user = User::from_row(&row)?;
    audit(&mut tx, "create", &actor.id, &user.id, &user.role).await?;
    tx.commit().await?;
    Ok(Json(Issued {
        user,
        temporary_password,
    }))
}

pub(super) async fn update(r: Request) -> laravel::Result<Json<bool>> {
    let actor = admin(&r).await?;
    let input: Edit = read(&r)?;
    role(&input.role)?;
    let id = input.id.to_string();
    let mut tx = db::begin().await?;
    target(&mut tx, &r, &actor, &id, input.revision).await?;
    db::query!(
        tx,
        "UPDATE aidflow_users SET role={input.role},active={input.active},revision=revision+1,
        changed_at=now() WHERE id={id}::text::uuid"
    )
    .update()
    .await?;
    invalidate(&mut tx, &id).await?;
    audit(
        &mut tx,
        if input.active { "update" } else { "disable" },
        &actor.id,
        &id,
        &input.role,
    )
    .await?;
    tx.commit().await?;
    crate::gps::cleanup().await?;
    Ok(Json(true))
}

pub(super) async fn reset(r: Request) -> laravel::Result<Json<Issued>> {
    let actor = admin(&r).await?;
    let input: Target = read(&r)?;
    let id = input.id.to_string();
    let temporary_password = secret(16)?;
    let (salt, verifier) = derive(temporary_password.clone()).await?;
    let mut tx = db::begin().await?;
    target(&mut tx, &r, &actor, &id, input.revision).await?;
    let row=db::query!(tx,"UPDATE aidflow_users SET salt={salt},verifier={verifier},iterations=600000,revision=revision+1,
        force_change=true,temporary_until=now()+interval '24 hours',failures=0,locked_until=NULL,
        failure_window=NULL,changed_at=now() WHERE id={id}::text::uuid AND active
        RETURNING id::text AS id,username,role").update_returning().await?.or_abort(409)?;
    let user = User::from_row(&row)?;
    invalidate(&mut tx, &id).await?;
    audit(&mut tx, "reset", &actor.id, &id, "").await?;
    tx.commit().await?;
    crate::gps::cleanup().await?;
    Ok(Json(Issued {
        user,
        temporary_password,
    }))
}

pub(super) async fn revoke(r: Request) -> laravel::Result<Json<bool>> {
    let actor = admin(&r).await?;
    let input: Target = read(&r)?;
    let id = input.id.to_string();
    let mut tx = db::begin().await?;
    target(&mut tx, &r, &actor, &id, input.revision).await?;
    db::query!(
        tx,
        "UPDATE aidflow_users SET revision=revision+1,changed_at=now() WHERE id={id}::text::uuid"
    )
    .update()
    .await?;
    invalidate(&mut tx, &id).await?;
    audit(&mut tx, "revoke", &actor.id, &id, "").await?;
    tx.commit().await?;
    Ok(Json(true))
}

pub(super) async fn activate(r: Request) -> laravel::Result<Json<bool>> {
    let actor = admin(&r).await?;
    let input: Target = read(&r)?;
    let id = input.id.to_string();
    let mut tx = db::begin().await?;
    target(&mut tx, &r, &actor, &id, input.revision).await?;
    // Approval permits team assignment. Only the owner can clear force_change.
    let row=db::query!(tx,"UPDATE aidflow_users SET approved=true,revision=revision+1,changed_at=now()
        WHERE id={id}::text::uuid AND active AND NOT approved AND force_change AND temporary_until>now()
        RETURNING role").update_returning().await?.or_abort(409)?;
    let role: String = row.try_get("role")?;
    invalidate(&mut tx, &id).await?;
    audit(&mut tx, "activate", &actor.id, &id, &role).await?;
    tx.commit().await?;
    Ok(Json(true))
}
