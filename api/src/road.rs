//! Short-lived, explicitly approved observations. No GPS identifiers or free text.
use crate::{auth, field, signals::Entry};
use laravel::{db, prelude::*};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

pub fn register(r: &mut Router) {
    r.post("/aidflow/road/list", list);
    r.post("/aidflow/road/report", report);
    r.post("/aidflow/road/moderate", moderate);
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    op: Uuid,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    op: Uuid,
    id: Uuid,
    place: u32,
    minutes: u16,
    closed: bool,
    duration: u16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    op: Uuid,
    id: Uuid,
    publish: bool,
}
fn manager(r: &str) -> bool {
    matches!(r, "admin" | "manager" | "dispatcher")
}
async fn actor(req: &Request, op: &str) -> laravel::Result<auth::User> {
    let u = auth::require(req).await?;
    if !(manager(&u.role) || matches!(u.role.as_str(), "driver" | "volunteer" | "responder")) {
        return Err(laravel::abort(403));
    }
    field::access(op, &u).await?;
    Ok(u)
}
async fn list(req: Request) -> laravel::Result<Json<Value>> {
    let op = field::read::<Scope>(&req)?.op.to_string();
    let u = actor(&req, &op).await?;
    let manager = manager(&u.role);
    let uid = u.id;
    let row = db::query!(
        "SELECT COALESCE(jsonb_agg(jsonb_build_object(
 'id',id,'place',place,'closed',closed,'minutes',minutes,'mine',author::text={uid},
 'created',extract(epoch from created)::bigint,'expires',extract(epoch from expires)::bigint,
 'approved',approved_at IS NOT NULL) ORDER BY created DESC),'[]')::text AS result
 FROM aidflow_road WHERE op::text={op} AND expires>now() AND withdrawn_at IS NULL
 AND ({manager} OR author::text={uid} OR approved_at IS NOT NULL)"
    )
    .select_one()
    .await?
    .or_abort(500)?;
    let raw: String = row.try_get("result")?;
    Ok(Json(serde_json::from_str(&raw)?))
}
async fn report(req: Request) -> laravel::Result<Json<bool>> {
    let a: Report = field::read(&req)?;
    let op = a.op.to_string();
    let author = actor(&req, &op).await?.id;
    if a.id.is_nil()
        || a.minutes > 180
        || (a.minutes == 0 && !a.closed)
        || !matches!(a.duration, 15 | 30 | 60)
    {
        return Err(laravel::abort(422));
    }
    let id = a.id.to_string();
    let place = i64::from(a.place);
    let closed = a.closed;
    let delay = i32::from(a.minutes);
    let duration = i32::from(a.duration);
    db::query!("UPDATE aidflow_road SET withdrawn_at=expires WHERE op::text={op} AND author::text={author} AND place={place} AND expires<=now() AND withdrawn_at IS NULL").update().await?;
    let n=db::query!("INSERT INTO aidflow_road(id,op,place,author,expires,minutes,closed)
 SELECT CAST({id} AS text)::uuid,o.id,{place},CAST({author} AS text)::uuid,now()+make_interval(mins=>{duration}),{delay},{closed}
 FROM aidflow_ops o WHERE o.id::text={op} AND o.enabled
 AND EXISTS (SELECT 1 FROM jsonb_array_elements(o.snapshot->'nodes') n WHERE (n->>'place')::bigint={place})

 ON CONFLICT DO NOTHING").update().await?;
    if n != 1 {
        return Err(laravel::abort(409));
    }
    Ok(Json(true))
}
async fn moderate(req: Request) -> laravel::Result<Json<bool>> {
    let a: Decision = field::read(&req)?;
    let op = a.op.to_string();
    let id = a.id.to_string();
    let u = actor(&req, &op).await?;
    let can = manager(&u.role);
    let uid = u.id;
    let n = if a.publish {
        if !can {
            return Err(laravel::abort(403));
        }
        db::query!("UPDATE aidflow_road SET approved_at=now(),approved_by=CAST({uid} AS text)::uuid
 WHERE op::text={op} AND id::text={id} AND author::text<>{uid} AND approved_at IS NULL AND withdrawn_at IS NULL AND expires>now()
 AND EXISTS (SELECT 1 FROM aidflow_users WHERE id=author AND active AND approved AND NOT force_change)").update().await?
    } else {
        db::query!("UPDATE aidflow_road SET withdrawn_at=now(),withdrawn_by=CAST({uid} AS text)::uuid
 WHERE op::text={op} AND id::text={id} AND ({can} OR author::text={uid}) AND withdrawn_at IS NULL AND expires>now()").update().await?
    };
    if n != 1 {
        return Err(laravel::abort(409));
    }
    Ok(Json(true))
}
pub async fn published() -> laravel::Result<Vec<Entry>> {
    // One public summary per place. Its identifier cannot be linked back to an operation.
    let row=db::query!("SELECT COALESCE(jsonb_agg(jsonb_build_object('source','community','key',place::text,
 'fetched',extract(epoch from approved_at)::bigint, 'until',extract(epoch from expires)::bigint,
 'data',jsonb_build_object('at',extract(epoch from created)::bigint,'place',place,'minutes',minutes,'closed',closed))),'[]')::text AS result
 FROM (SELECT DISTINCT ON (r.place) r.* FROM aidflow_road r JOIN aidflow_ops o ON o.id=r.op
 JOIN aidflow_users a ON a.id=r.author JOIN aidflow_users m ON m.id=r.approved_by
 WHERE o.enabled AND r.approved_at IS NOT NULL AND r.withdrawn_at IS NULL AND r.expires>now()
 AND a.role IN ('admin','manager','dispatcher','driver','volunteer','responder') AND a.active AND m.active AND a.approved AND m.approved AND NOT a.force_change AND NOT m.force_change
 AND (a.role='admin' OR jsonb_exists(o.snapshot->'members',a.id::text))
 AND (m.role='admin' OR (m.role IN ('manager','dispatcher') AND jsonb_exists(o.snapshot->'members',m.id::text)))
 ORDER BY r.place,GREATEST(r.minutes,CASE WHEN r.closed THEN 30 ELSE 0 END) DESC,r.closed DESC,r.created DESC)x").select_one().await?.or_abort(500)?;
    let raw: String = row.try_get("result")?;
    Ok(serde_json::from_str(&raw)?)
}
pub async fn cleanup() -> laravel::Result<()> {
    db::query!("DELETE FROM aidflow_road WHERE expires < now()-interval '30 days'")
        .delete()
        .await?;
    Ok(())
}
