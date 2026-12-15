//! Public environmental feed. Only the separate collector can write observations.
//! Neither GPS fixes nor operation identifiers are inputs to the collection network.
use crate::logistics::known;
use laravel::{db, prelude::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    time::{SystemTime, UNIX_EPOCH},
};
pub fn register(r: &mut Router) {
    r.get("/aidflow/signals", list);
    r.post("/aidflow/signals/import", ingest);
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    source: String,
    fetched: u64,
    rows: Vec<Value>,
    #[serde(default)]
    status: Option<String>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub source: String,
    pub key: String,
    pub fetched: u64,
    pub data: Value,
    pub until: u64,
}
fn in_range(v: &Value, k: &str, min: f64, max: f64) -> bool {
    v[k].as_f64().is_some_and(|n| n >= min && n <= max)
}
fn safe_id(v: &Value) -> Option<&str> {
    v["id"].as_str().filter(|s| {
        !s.is_empty()
            && s.len() < 110
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.:/".contains(&c))
    })
}
fn validate(source: &str, fetched: u64, v: &Value) -> Option<(String, u64)> {
    let observed = v["at"].as_u64()?;
    if observed > fetched + 900 || observed + 7 * 86400 < fetched {
        return None;
    }
    let place = v["place"]
        .as_u64()
        .and_then(|i| i.try_into().ok())
        .filter(|x| known(*x));
    let title = v["title"].as_str().unwrap_or_default();
    if title.chars().count() > 160 || title.chars().any(char::is_control) {
        return None;
    }
    let valid = match source {
        "open_meteo" => {
            if !in_range(v, "temp", -90., 70.)
                || !in_range(v, "mm", 0., 800.)
                || !in_range(v, "wind", 0., 600.)
                || !in_range(v, "gust", 0., 600.)
                || !in_range(v, "code", 0., 99.)
            {
                return None;
            }
            (place?.to_string(), observed + 9000)
        }
        "tomtom" => {
            if !in_range(v, "speed", 0., 300.)
                || !in_range(v, "free", 1., 300.)
                || !in_range(v, "confidence", 0., 1.)
                || !v["closed"].is_boolean()
            {
                return None;
            }
            (place?.to_string(), observed + 1200)
        }
        "cbp" => {
            place?;
            if !in_range(v, "delay", 0., 1440.) {
                return None;
            }
            (safe_id(v)?.into(), observed + 5400)
        }
        "gdacs" | "usgs" => {
            if !in_range(v, "lat", -90., 90.)
                || !in_range(v, "lon", -180., 180.)
                || !in_range(v, "level", 0., 3.)
                || !in_range(v, "radius", 0., 2000.)
                || !matches!(
                    v["kind"].as_str()?,
                    "EQ" | "TC" | "FL" | "VO" | "DR" | "WF" | "TS"
                )
            {
                return None;
            }
            if let Some(x) = v["url"].as_str()
                && ![
                    "https://www.gdacs.org/",
                    "https://gdacs.org/",
                    "https://earthquake.usgs.gov/",
                ]
                .iter()
                .any(|prefix| x.starts_with(prefix))
            {
                return None;
            }
            (safe_id(v)?.into(), (fetched + 1800).min(observed + 86400))
        }
        _ => return None,
    };
    Some(valid)
}
async fn ingest(r: Request) -> laravel::Result<Json<usize>> {
    let configured = std::env::var("AIDFLOW_COLLECTOR_TOKEN")
        .ok()
        .filter(|x| x.len() >= 32)
        .or_abort(403)?;
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, configured.as_bytes());
    let token = r.bearer_token().or_abort(401)?;
    let proof = ring::hmac::sign(&key, configured.as_bytes());
    ring::hmac::verify(&key, token.as_bytes(), proof.as_ref()).map_err(|_| laravel::abort(403))?;
    let bytes = r.content().or_abort(400)?;
    if bytes.len() > 32000 {
        return Err(laravel::abort(413));
    }
    let b: Batch = serde_json::from_slice(bytes.as_ref()).map_err(|_| laravel::abort(422))?;
    let time = now();
    let source = &b.source;
    let status = b.status.as_deref().unwrap_or("ok");
    if !matches!(
        source.as_str(),
        "open_meteo" | "tomtom" | "cbp" | "usgs" | "gdacs"
    ) || !matches!(status, "ok" | "unconfigured" | "error")
        || b.fetched.abs_diff(time) > 1200
        || b.rows.len() > 100
        || (status != "ok" && !b.rows.is_empty())
    {
        return Err(laravel::abort(422));
    }
    let mut ids = HashSet::new();
    let mut rows = vec![];
    for data in b.rows {
        let (id, until) = validate(source, b.fetched, &data).or_abort(422)?;
        if !ids.insert(id.clone()) {
            return Err(laravel::abort(422));
        }
        rows.push(Entry {
            source: source.clone(),
            key: id,
            fetched: b.fetched,
            data,
            until,
        });
    }
    let raw = serde_json::to_string(&rows)?;
    let fetched = b.fetched as i64;
    db::query!("WITH items AS (INSERT INTO aidflow_feeds(source,key,fetched,data,until_at)
 SELECT source,key,fetched,data,until FROM jsonb_to_recordset(CAST({raw} AS text)::jsonb) x(source text,key text,fetched bigint,data jsonb,until bigint)
 ON CONFLICT(source,key) DO UPDATE SET fetched=excluded.fetched,data=excluded.data,until_at=excluded.until_at
 WHERE aidflow_feeds.fetched<=excluded.fetched AND (excluded.data->>'at')::bigint >= (aidflow_feeds.data->>'at')::bigint)
 INSERT INTO aidflow_sources(source,fetched,status) VALUES({source},{fetched},{status})
 ON CONFLICT(source) DO UPDATE SET status=excluded.status,fetched=excluded.fetched WHERE aidflow_sources.fetched<=excluded.fetched").update().await?;
    db::query!("DELETE FROM aidflow_feeds WHERE until_at < extract(epoch from now())::bigint - 21600 OR (source='tomtom' AND until_at < extract(epoch from now())::bigint)").delete().await?;
    if matches!(source.as_str(), "gdacs" | "usgs") {
        crate::gps::cleanup().await?;
    }
    Ok(Json(rows.len()))
}
pub async fn readings(only_current: bool) -> laravel::Result<Vec<Entry>> {
    let cutoff = now() as i64 - if only_current { 0 } else { 21600 };
    let row=db::query!("SELECT COALESCE(jsonb_agg(jsonb_build_object('source',source,'key',key,'fetched',fetched,'data',data,'until',until_at) ORDER BY source,key),'[]')::text AS raw FROM aidflow_feeds WHERE until_at>{cutoff}").select_one().await?.or_abort(500)?;
    let raw: String = row.try_get("raw")?;
    Ok(serde_json::from_str(&raw)?)
}
async fn list() -> laravel::Result<Json<Value>> {
    let row=db::query!("SELECT COALESCE(jsonb_agg(jsonb_build_object('source',source,'fetched',fetched,'status',status) ORDER BY source),'[]')::text AS raw FROM aidflow_sources").select_one().await?.or_abort(500)?;
    let raw: String = row.try_get("raw")?;
    let sources: Value = serde_json::from_str(&raw)?;
    Ok(Json(
        json!({"now":now(),"sources":sources,"rows":readings(false).await?}),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_time_and_source_checks() {
        let mut v = json!({"at":5000,"place":1159150667,"speed":15,"free":50,"confidence":0.87,"closed":false});
        assert_eq!(validate("tomtom", 5000, &v).unwrap().1, 6200);
        assert!(validate("weather", 5000, &v).is_none());
        assert!(validate("tomtom", 1000, &v).is_none());
        v["confidence"] = json!(10);
        assert!(validate("tomtom", 5000, &v).is_none());
    }
}
