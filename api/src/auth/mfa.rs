//! Optional RFC 6238 enrollment. The database only gets an authenticated
//! ciphertext bound to the account UUID and digests of one-time backup codes.
use super::*;
use ring::{aead, hmac};
use time::OffsetDateTime;

pub(super) fn register(router: &mut Router) {
    router.get("/aidflow/auth/mfa", status);
    router.post("/aidflow/auth/mfa/start", start);
    router.post("/aidflow/auth/mfa/confirm", confirm);
    router.post("/aidflow/auth/mfa/renew", renew);
    router.post("/aidflow/auth/mfa/disable", disable);
    router.post("/aidflow/auth/reauth", reauth);
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    current_password: String,
    #[serde(default)]
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin {
    code: String,
}

#[derive(Serialize)]
struct Status {
    enabled: bool,
    available: bool,
    remaining: i64,
}

#[derive(Serialize)]
struct Enrollment {
    seed: String,
    expires: i64,
}

#[derive(Serialize)]
struct Rotation {
    session: Session,
    recovery_codes: Vec<String>,
}

// Derive an application-specific key from the deployment secret. Never use
// the database password or a hardcoded fallback if the key is unavailable.
fn encryption_key() -> laravel::Result<aead::LessSafeKey> {
    let input = std::env::var("APP_KEY")
        .ok()
        .filter(|s| s.trim().len() >= 32)
        .or_abort(503)?;
    let key = hmac::Key::new(hmac::HMAC_SHA256, input.as_bytes());
    let bytes = hmac::sign(&key, b"AidFlow / TOTP / AES-256-GCM / v1");
    Ok(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, bytes.as_ref())
            .map_err(|_| laravel::abort(503))?,
    ))
}

fn seal(user: &str, seed: &[u8]) -> laravel::Result<Vec<u8>> {
    let mut packet = random(12)?;
    let nonce = aead::Nonce::try_assume_unique_for_key(&packet).map_err(|_| laravel::abort(500))?;
    let mut data = seed.to_vec();
    encryption_key()?
        .seal_in_place_append_tag(nonce, aead::Aad::from(user.as_bytes()), &mut data)
        .map_err(|_| laravel::abort(500))?;
    packet.extend(data);
    Ok(packet)
}

fn open(user: &str, packet: &[u8]) -> laravel::Result<Vec<u8>> {
    let (nonce, data) = packet.split_at_checked(12).or_abort(503)?;
    let nonce = aead::Nonce::try_assume_unique_for_key(nonce).map_err(|_| laravel::abort(503))?;
    let mut data = data.to_vec();
    Ok(encryption_key()?
        .open_in_place(nonce, aead::Aad::from(user.as_bytes()), &mut data)
        .map_err(|_| laravel::abort(503))?
        .to_vec())
}

fn base32(seed: &[u8]) -> String {
    const ABC: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    let (mut bits, mut buffer) = (0u32, 0u16);
    for &b in seed {
        buffer = buffer << 8 | b as u16;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ABC[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ABC[((buffer << (5 - bits)) & 31) as usize] as char)
    }
    out
}

// SHA-1 is the interoperable RFC 6238 HOTP default for manual entry.
// It is used only as HMAC for the authenticator's six-digit code.
fn pin(seed: &[u8], step: i64) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, seed);
    let mac = hmac::sign(&key, &step.to_be_bytes());
    let bytes = mac.as_ref();
    let offset = (bytes[19] & 0x0f) as usize;
    let n = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", n % 1_000_000)
}

fn accepted_step(seed: &[u8], code: &str, now: i64, last: i64) -> Option<i64> {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let key = hmac::Key::new(hmac::HMAC_SHA256, seed);
    let tag = hmac::sign(&key, code.as_bytes());
    let step = now / 30;
    [step, step - 1].into_iter().find(|&counter| {
        counter > last && hmac::verify(&key, pin(seed, counter).as_bytes(), tag.as_ref()).is_ok()
    })
}

fn backup_digest(user: &str, code: &str) -> Vec<u8> {
    fingerprint(&format!("AidFlow/recovery/v1/{user}/{code}"))
}

// Called after password verification with the account row locked. A failed
// factor counts against the same account lock as a failed password.
pub(super) async fn check(
    tx: &mut Transaction<'_>,
    row: &db::Row,
    id: &str,
    code: &str,
) -> laravel::Result<bool> {
    let Some(packet): Option<Vec<u8>> = row.try_get("mfa_seed")? else {
        return Ok(true);
    };
    let code = code.trim();
    if code.is_empty() {
        return Err(laravel::abort(428));
    }
    let recovery = code.replace(['-', ' '], "").to_ascii_lowercase();
    if recovery.len() == 32 && recovery.bytes().all(|c| c.is_ascii_hexdigit()) {
        let hash = backup_digest(id, &recovery);
        let used = db::query!(
            tx,
            "DELETE FROM aidflow_recovery WHERE user_id={id}::text::uuid AND verifier={hash}"
        )
        .delete()
        .await?;
        if used == 1 {
            audit(tx, "recovery_used", id, id, "").await?
        }
        return Ok(used == 1);
    }
    let last: i64 = row.try_get("mfa_step")?;
    let Some(step) = accepted_step(
        &open(id, &packet)?,
        code,
        OffsetDateTime::now_utc().unix_timestamp(),
        last,
    ) else {
        return Ok(false);
    };
    db::query!(
        tx,
        "UPDATE aidflow_users SET mfa_step={step} WHERE id={id}::text::uuid"
    )
    .update()
    .await?;
    Ok(true)
}

async fn status(r: Request) -> laravel::Result<Json<Status>> {
    let user = require(&r).await?;
    let row = db::query!(
        "SELECT mfa_seed IS NOT NULL AS enabled,
        (SELECT count(*) FROM aidflow_recovery WHERE user_id=u.id) AS remaining
        FROM aidflow_users u WHERE username={user.username}"
    )
    .select_one()
    .await?
    .or_abort(401)?;
    Ok(Json(Status {
        enabled: row.try_get("enabled")?,
        remaining: row.try_get("remaining")?,
        available: encryption_key().is_ok(),
    }))
}

async fn proof(r: &Request) -> laravel::Result<(Transaction<'static>, User)> {
    let actor = require(r).await?;
    let input: Proof = read(r)?;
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
    current(&mut tx, r, &user.id).await?;
    Ok((tx, user))
}

async fn reauth(r: Request) -> laravel::Result<Json<Session>> {
    let (mut tx, user) = proof(&r).await?;
    let hash = key(&r)?;
    db::query!(tx, "DELETE FROM aidflow_sessions WHERE token_hash={hash}")
        .delete()
        .await?;
    audit(&mut tx, "reauth", &user.id, &user.id, "").await?;
    let next = issue(&mut tx, user, false).await?;
    tx.commit().await?;
    Ok(Json(next))
}

async fn start(r: Request) -> laravel::Result<Json<Enrollment>> {
    let (mut tx, user) = proof(&r).await?;
    let hash = key(&r)?;
    let seed = random(20)?;
    let packet = seal(&user.id, &seed)?;
    let expires = db::query!(
        tx,
        "UPDATE aidflow_sessions s SET setup_seed={packet},
        setup_until=LEAST(s.expires_at,now()+interval '10 minutes'),setup_attempts=0
        FROM aidflow_users u WHERE u.id=s.user_id AND u.mfa_seed IS NULL AND s.token_hash={hash}
        RETURNING (extract(epoch FROM setup_until)*1000)::bigint AS expires"
    )
    .update_returning()
    .await?
    .or_abort(409)?
    .try_get("expires")?;
    audit(&mut tx, "mfa_start", &user.id, &user.id, "").await?;
    tx.commit().await?;
    Ok(Json(Enrollment {
        seed: base32(&seed),
        expires,
    }))
}

async fn confirm(r: Request) -> laravel::Result<Json<Rotation>> {
    let user = require(&r).await?;
    let input: Pin = read(&r)?;
    let hash = key(&r)?;
    let mut tx = db::begin().await?;
    db::query!(tx,"SELECT 1 FROM aidflow_users WHERE username={user.username} AND mfa_seed IS NULL AND active
       AND approved AND NOT force_change AND (locked_until IS NULL OR locked_until<=now()) FOR UPDATE")
       .select_one().await?.or_abort(409)?;
    current(&mut tx, &r, &user.id).await?;
    let packet: Vec<u8> = db::query!(
        tx,
        "SELECT setup_seed FROM aidflow_sessions
        WHERE token_hash={hash} AND setup_until>now() AND setup_attempts<5"
    )
    .select_one()
    .await?
    .or_abort(409)?
    .try_get("setup_seed")?;
    let Some(step) = accepted_step(
        &open(&user.id, &packet)?,
        input.code.trim(),
        OffsetDateTime::now_utc().unix_timestamp(),
        -1,
    ) else {
        let attempts: i32 = db::query!(
            tx,
            "UPDATE aidflow_sessions SET setup_attempts=setup_attempts+1,
            setup_seed=CASE WHEN setup_attempts>=4 THEN NULL ELSE setup_seed END,
            setup_until=CASE WHEN setup_attempts>=4 THEN NULL ELSE setup_until END
            WHERE token_hash={hash} RETURNING setup_attempts"
        )
        .update_returning()
        .await?
        .or_abort(409)?
        .try_get("setup_attempts")?;
        audit(&mut tx, "mfa_rejected", &user.id, &user.id, "").await?;
        tx.commit().await?;
        return Err(laravel::abort(if attempts >= 5 { 409 } else { 403 }));
    };
    db::query!(
        tx,
        "UPDATE aidflow_users SET mfa_seed={packet},mfa_step={step} WHERE username={user.username}"
    )
    .update()
    .await?;
    rotate(tx, user, "mfa_enabled", true).await
}

async fn renew(r: Request) -> laravel::Result<Json<Rotation>> {
    let (tx, user) = proof(&r).await?;
    rotate(tx, user, "mfa_renewed", true).await
}

async fn disable(r: Request) -> laravel::Result<Json<Rotation>> {
    let (tx, user) = proof(&r).await?;
    rotate(tx, user, "mfa_disabled", false).await
}

async fn rotate(
    mut tx: Transaction<'static>,
    user: User,
    event: &str,
    enabled: bool,
) -> laravel::Result<Json<Rotation>> {
    let id = &user.id;
    let changed=db::query!(tx,"UPDATE aidflow_users SET revision=revision+1,changed_at=now(),
        mfa_seed=CASE WHEN {enabled} THEN mfa_seed END, mfa_step=CASE WHEN {enabled} THEN mfa_step ELSE -1 END
        WHERE username={user.username} AND mfa_seed IS NOT NULL").update().await?;
    if changed != 1 {
        return Err(laravel::abort(409));
    }
    db::query!(
        tx,
        "DELETE FROM aidflow_recovery WHERE user_id={id}::text::uuid"
    )
    .delete()
    .await?;
    let mut recovery_codes = Vec::new();
    if enabled {
        for _ in 0..8 {
            let code = secret(16)?;
            let verifier = backup_digest(id, &code);
            db::query!(tx,"INSERT INTO aidflow_recovery(user_id,verifier) VALUES ({id}::text::uuid,{verifier})").insert().await?;
            recovery_codes.push(format!(
                "{}-{}-{}-{}",
                &code[..8],
                &code[8..16],
                &code[16..24],
                &code[24..]
            ));
        }
    }
    invalidate(&mut tx, id).await?;
    audit(&mut tx, event, id, id, "").await?;
    let session = issue(&mut tx, user, false).await?;
    tx.commit().await?;
    Ok(Json(Rotation {
        session,
        recovery_codes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rfc6238_and_replay_window() {
        let seed = b"12345678901234567890";
        assert_eq!(base32(seed), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(pin(seed, 1), "287082");
        assert_eq!(pin(seed, 1111111109 / 30), "081804");
        assert_eq!(accepted_step(seed, "287082", 59, -1), Some(1));
        assert_eq!(accepted_step(seed, "287082", 60, -1), Some(1));
        assert_eq!(accepted_step(seed, "287082", 90, -1), None);
        assert_eq!(accepted_step(seed, "287082", 59, 1), None);
        assert_eq!(accepted_step(seed, "287082", 29, -1), None);
    }
}
