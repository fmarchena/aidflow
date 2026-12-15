//! Credentials for real operations are isolated from anonymous simulation keys.
use laravel::{
    db::{self, Transaction},
    prelude::*,
};
use ring::{
    digest, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;
use tokio::sync::Semaphore;

mod accounts;
mod mfa;

pub fn register(router: &mut Router) {
    mfa::register(router);
    router.post("/aidflow/auth/activate", accounts::activate);
    router.post("/aidflow/auth/login", login);
    router.post("/aidflow/auth/password", password);
    router.post("/aidflow/auth/logout", logout);
    router.get("/aidflow/auth/me", me);
    router.get("/aidflow/auth/field", field);
    router.get("/aidflow/auth/users", accounts::users);
    router.get("/aidflow/auth/audit", accounts::events);
    router.post("/aidflow/auth/create", accounts::create);
    router.post("/aidflow/auth/update", accounts::update);
    router.post("/aidflow/auth/reset", accounts::reset);
    router.post("/aidflow/auth/revoke", accounts::revoke);
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct User {
    pub id: String,
    pub username: String,
    pub role: String,
}

impl User {
    fn from_row(row: &db::Row) -> laravel::Result<Self> {
        Ok(Self {
            id: row.try_get("id")?,
            username: row.try_get("username")?,
            role: row.try_get("role")?,
        })
    }
}

#[derive(Serialize)]
struct Session {
    user: User,
    must_change: bool,
    token: String,
    expires: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    #[serde(default)]
    code: String,
    username: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    #[serde(default)]
    code: String,
    current_password: String,
    password: String,
}

fn read<T: serde::de::DeserializeOwned>(request: &Request) -> laravel::Result<T> {
    let bytes = request.content().or_abort(400)?;
    if bytes.len() > 4096 {
        return Err(laravel::abort(413));
    }
    serde_json::from_slice(bytes.as_ref()).map_err(|_| laravel::abort(422))
}

fn normalize(name: &str) -> laravel::Result<String> {
    let name = name.trim().to_ascii_lowercase();
    if !(3..=40).contains(&name.len())
        || !name.as_bytes()[0].is_ascii_alphanumeric()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(laravel::abort(422));
    }
    Ok(name)
}

pub(crate) fn random(n: usize) -> laravel::Result<Vec<u8>> {
    let mut bytes = vec![0; n];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| laravel::abort(500))?;
    Ok(bytes)
}

pub(crate) fn secret(n: usize) -> laravel::Result<String> {
    use std::fmt::Write;
    let mut s = String::with_capacity(n * 2);
    for b in random(n)? {
        write!(&mut s, "{b:02x}").unwrap()
    }
    Ok(s)
}

pub(crate) fn fingerprint(token: &str) -> Vec<u8> {
    digest::digest(&digest::SHA256, token.as_bytes())
        .as_ref()
        .to_vec()
}

fn key(request: &Request) -> laravel::Result<Vec<u8>> {
    let token = request.bearer_token().or_abort(401)?;
    if token.len() != 68
        || !token.starts_with("afu-")
        || !token.as_bytes()[4..].iter().all(u8::is_ascii_hexdigit)
    {
        return Err(laravel::abort(401));
    }
    Ok(fingerprint(token))
}

// Limit expensive work independently from the HTTP worker and connection pools.
// The permit travels with the blocking task, even after a client disconnects.
const ROUNDS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();
static KDF: Semaphore = Semaphore::const_new(3);

async fn derive(password: String) -> laravel::Result<(Vec<u8>, Vec<u8>)> {
    let permit = KDF.try_acquire().map_err(|_| laravel::abort(429))?;
    let salt = random(16)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mut verifier = vec![0; 32];
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ROUNDS,
            &salt,
            password.as_bytes(),
            &mut verifier,
        );
        (salt, verifier)
    })
    .await
    .map_err(|_| laravel::abort(500))
}

async fn audit(
    tx: &mut Transaction<'_>,
    event: &str,
    actor: &str,
    target: &str,
    detail: &str,
) -> laravel::Result<()> {
    db::query!(
        tx,
        "INSERT INTO aidflow_auth_audit(event,actor_id,target_id,detail)
      VALUES ({event},NULLIF({actor},'')::uuid,NULLIF({target},'')::uuid,{detail})"
    )
    .insert()
    .await?;
    Ok(())
}

// Counter and successful issuance share a row lock. In particular, reset and
// deactivation cannot race a verifier checked against an earlier password.
async fn verify(
    tx: &mut Transaction<'_>,
    name: &str,
    password: String,
    code: &str,
) -> laravel::Result<Option<(User, bool)>> {
    let permit = KDF.try_acquire().map_err(|_| laravel::abort(429))?;
    let row=db::query!(tx,"SELECT id::text AS id,username,role,force_change,salt,verifier,iterations,mfa_seed,mfa_step,
      active AND approved AND (NOT force_change OR temporary_until>now()) AND (locked_until IS NULL OR locked_until<=now()) AS enabled
      FROM aidflow_users WHERE username={name} FOR UPDATE").select_one().await?;
    let (salt, verifier, iterations): (Vec<u8>, Vec<u8>, i32) = match &row {
        Some(r) => (
            r.try_get("salt")?,
            r.try_get("verifier")?,
            r.try_get("iterations")?,
        ),
        // Keep the same computational cost for an unknown username.
        None => (vec![0; 16], vec![0; 32], ROUNDS.get() as i32),
    };
    let valid = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        pbkdf2::verify(
            pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(iterations as u32).unwrap(),
            &salt,
            password.as_bytes(),
            &verifier,
        )
        .is_ok()
    })
    .await
    .map_err(|_| laravel::abort(500))?;
    let Some(row) = row else {
        audit(tx, "denied", "", "", "").await?;
        return Ok(None);
    };
    let user = User::from_row(&row)?;
    let enabled: bool = row.try_get("enabled")?;
    let valid = valid && enabled && mfa::check(tx, &row, &user.id, code).await?;
    if !valid {
        let mut event = "denied";
        if enabled {
            let lock:bool=db::query!(tx,"UPDATE aidflow_users SET
              failures=CASE WHEN failure_window>now()-interval '15 minutes' THEN failures+1 ELSE 1 END,
              failure_window=CASE WHEN failure_window>now()-interval '15 minutes' THEN failure_window ELSE now() END,
              locked_until=CASE WHEN failure_window>now()-interval '15 minutes' AND failures>=4 THEN now()+interval '15 minutes' END
              WHERE username={name} RETURNING locked_until IS NOT NULL AS blocked")
              .update_returning().await?.or_abort(409)?.try_get("blocked")?;
            if lock {
                event = "locked"
            }
        }
        audit(tx, event, "", &user.id, "").await?;
        return Ok(None);
    }
    Ok(Some((user, row.try_get("force_change")?)))
}

async fn issue(
    tx: &mut Transaction<'_>,
    user: User,
    must_change: bool,
) -> laravel::Result<Session> {
    let token = format!("afu-{}", secret(32)?);
    let hash = fingerprint(&token);
    db::query!(tx,"UPDATE aidflow_users SET failures=0,failure_window=NULL,locked_until=NULL,last_login=now() WHERE username={user.username}").update().await?;
    db::query!(tx,"DELETE FROM aidflow_sessions WHERE user_id={user.id}::text::uuid AND (revoked_at IS NOT NULL OR expires_at<now() OR activity<now()-interval '30 minutes')").delete().await?;
    let expires=db::query!(tx,"INSERT INTO aidflow_sessions(token_hash,user_id,expires_at)
        SELECT {hash},id,CASE WHEN force_change THEN LEAST(temporary_until,now()+interval '15 minutes') ELSE now()+interval '8 hours' END
        FROM aidflow_users WHERE username={user.username}
        RETURNING (extract(epoch FROM expires_at)*1000)::bigint AS expires")
        .insert_returning().await?.or_abort(409)?.try_get("expires")?;
    audit(
        tx,
        "login",
        &user.id,
        &user.id,
        if must_change { "temporary" } else { "" },
    )
    .await?;
    Ok(Session {
        user,
        must_change,
        token,
        expires,
    })
}

async fn authenticate(r: &Request) -> laravel::Result<(User, bool)> {
    let hash = key(r)?;
    let row = db::query!(
        "UPDATE aidflow_sessions s SET activity=GREATEST(s.activity,now())
        FROM aidflow_users u WHERE s.user_id=u.id AND s.token_hash={hash} AND s.revoked_at IS NULL
        AND s.expires_at>now() AND s.activity>now()-interval '30 minutes' AND u.active AND u.approved
        AND (NOT u.force_change OR u.temporary_until>now())
        RETURNING u.id::text AS id,u.username,u.role,u.force_change"
    )
    .update_returning()
    .await?
    .or_abort(401)?;
    Ok((User::from_row(&row)?, row.try_get("force_change")?))
}

pub(crate) async fn require(r: &Request) -> laravel::Result<User> {
    let (user, temporary) = authenticate(r).await?;
    if temporary {
        return Err(laravel::abort(403));
    }
    Ok(user)
}

pub(crate) async fn active_field_user(id: &str) -> laravel::Result<bool> {
    let Ok(uuid) = uuid::Uuid::parse_str(id) else {
        return Ok(false);
    };
    let id = uuid.to_string();
    Ok(db::query!(
        "SELECT 1 FROM aidflow_users WHERE id={id}::text::uuid AND active AND approved AND NOT force_change
        AND role IN ('driver','volunteer','responder')"
    )
    .select_one()
    .await?
    .is_some())
}

async fn me(r: Request) -> laravel::Result<Json<User>> {
    Ok(Json(require(&r).await?))
}

async fn field(r: Request) -> laravel::Result<Json<Vec<User>>> {
    let user = require(&r).await?;
    if !matches!(user.role.as_str(), "admin" | "manager") {
        return Err(laravel::abort(403));
    }
    let rows = db::query!(
        "SELECT id::text AS id,username,role FROM aidflow_users WHERE active AND approved AND NOT force_change
        AND role IN ('driver','volunteer','responder') ORDER BY username"
    )
    .select()
    .await?;
    Ok(Json(
        rows.iter()
            .map(User::from_row)
            .collect::<laravel::Result<_>>()?,
    ))
}

async fn login(r: Request) -> laravel::Result<Json<Session>> {
    let input: Login = read(&r)?;
    let name = normalize(&input.username).map_err(|_| laravel::abort(401))?;
    let mut tx = db::begin().await?;
    let Some((user, temporary)) = verify(&mut tx, &name, input.password, &input.code).await? else {
        tx.commit().await?;
        return Err(laravel::abort(401));
    };
    let session = issue(&mut tx, user, temporary).await?;
    tx.commit().await?;
    Ok(Json(session))
}

async fn logout(r: Request) -> laravel::Result<Json<bool>> {
    let hash = key(&r)?;
    let mut tx = db::begin().await?;
    if let Some(row) = db::query!(
        tx,
        "UPDATE aidflow_sessions SET revoked_at=now(),setup_seed=NULL,setup_until=NULL WHERE token_hash={hash}
        AND revoked_at IS NULL RETURNING user_id::text AS id"
    )
    .update_returning()
    .await?
    {
        let id: String = row.try_get("id")?;
        audit(&mut tx, "logout", &id, &id, "").await?;
    }
    tx.commit().await?;
    Ok(Json(true))
}

async fn invalidate(tx: &mut Transaction<'_>, id: &str) -> laravel::Result<()> {
    db::query!(tx,"UPDATE aidflow_sessions SET revoked_at=now(),setup_seed=NULL,setup_until=NULL WHERE user_id={id}::text::uuid AND revoked_at IS NULL").update().await?;
    Ok(())
}

// Recheck inside sensitive transactions after acquiring the user lock.
async fn current(tx: &mut Transaction<'_>, r: &Request, id: &str) -> laravel::Result<()> {
    let hash = key(r)?;
    db::query!(tx,"SELECT 1 FROM aidflow_sessions WHERE user_id={id}::text::uuid AND token_hash={hash}
        AND revoked_at IS NULL AND expires_at>now() AND activity>now()-interval '30 minutes' FOR UPDATE")
        .select_one().await?.or_abort(401)?;
    Ok(())
}

fn acceptable(password: &str, username: &str) -> bool {
    let len = password.chars().count();
    let common = [
        "password",
        "password123456789",
        "123456789012345",
        "1234567890123456",
        "12345678901234567890",
        "abcdefghijklmnopqrstuvwxyz",
        "qwertyuiopasdfghjkl",
        "contraseña123456",
        "cambiame123456789",
    ];
    let folded = password.trim().to_lowercase();
    (15..=128).contains(&len)
        && !password.contains('\0')
        && folded != username
        && !common.contains(&folded.as_str())
        && password.chars().any(|c| !password.starts_with(c))
}

async fn password(r: Request) -> laravel::Result<Json<Session>> {
    let (actor, _) = authenticate(&r).await?;
    let input: Change = read(&r)?;
    if !acceptable(&input.password, &actor.username) || input.current_password == input.password {
        return Err(laravel::abort(422));
    }
    let mut tx = db::begin().await?;
    let Some((user, _)) = verify(
        &mut tx,
        &actor.username,
        input.current_password,
        &input.code,
    )
    .await?
    else {
        tx.commit().await?;
        return Err(laravel::abort(403));
    };
    current(&mut tx, &r, &user.id).await?;
    let (salt, verifier) = derive(input.password).await?;
    db::query!(tx,"UPDATE aidflow_users SET salt={salt},verifier={verifier},iterations=600000,
        force_change=false,temporary_until=NULL,revision=revision+1,changed_at=now() WHERE username={user.username}").update().await?;
    invalidate(&mut tx, &user.id).await?;
    audit(&mut tx, "password", &user.id, &user.id, "").await?;
    let session = issue(&mut tx, user, false).await?;
    tx.commit().await?;
    Ok(Json(session))
}

// The scheduled feed ingestion job calls this even on days without alerts.
pub(crate) async fn cleanup() -> laravel::Result<()> {
    let days = std::env::var("AIDFLOW_AUTH_AUDIT_DAYS")
        .ok()
        .and_then(|s| s.parse::<i32>().ok())
        .filter(|n| (1..=3650).contains(n))
        .unwrap_or(180);
    db::query!("DELETE FROM aidflow_auth_audit WHERE created_at<now()-make_interval(days=>{days})")
        .delete()
        .await?;
    db::query!(
        "DELETE FROM aidflow_sessions WHERE revoked_at IS NOT NULL OR expires_at<=now()
        OR activity<=now()-interval '30 minutes'"
    )
    .delete()
    .await?;
    db::query!(
        "UPDATE aidflow_sessions SET setup_seed=NULL,setup_until=NULL WHERE setup_until<=now()"
    )
    .update()
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_and_password_rules() {
        assert_eq!(normalize(" A.123 ").unwrap(), "a.123");
        for name in ["a", "Fran /1", "_name", "user@host", "Náme"] {
            assert!(normalize(name).is_err())
        }
        assert!(acceptable("Frase larga con ñ y espacios 🧭", "rescate"));
        assert!(acceptable(&"🧭a".repeat(64), "rescate"));
        for value in [
            "breve",
            "123456789012345",
            "aaaaaaaaaaaaaaaa",
            "OperadorCentral",
        ] {
            assert!(!acceptable(value, "operadorcentral"));
        }
        assert!(!acceptable(&"🧭a".repeat(65), "rescate"));
    }
}
