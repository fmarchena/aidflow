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

// Earthquake catalogs publish different estimates of a single event. These
// thresholds are exercise heuristics, not official seismic associations.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Origin {
    lat: f64,
    lon: f64,
    mag: Option<f64>,
    at: u64,
}
impl Origin {
    pub(crate) fn from_entry(row: &Entry) -> Option<Self> {
        let v = &row.data;
        if v["kind"] != "EQ" {
            return None;
        }
        Some(Self {
            lat: v["lat"].as_f64()?,
            lon: v["lon"].as_f64()?,
            mag: v["mag"].as_f64(),
            at: v["at"].as_u64()?,
        })
    }
    pub(crate) fn matches(&self, other: &Self) -> bool {
        if self.at.abs_diff(other.at) > 90
            || self
                .mag
                .zip(other.mag)
                .is_some_and(|(a, b)| (a - b).abs() > 1.0)
        {
            return false;
        }
        let h = ((self.lat - other.lat).to_radians() / 2.).sin().powi(2)
            + self.lat.to_radians().cos()
                * other.lat.to_radians().cos()
                * ((self.lon - other.lon).to_radians() / 2.).sin().powi(2);
        12742. * h.sqrt().min(1.).asin() <= 75.
    }
}
/// Keep every source for display but use one reference location per exercise.
/// Never merge two events from the same catalog or chain matches via a third.
pub(crate) fn representatives(rows: &[Entry], stamp: u64) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..rows.len()).collect();
    let mut quakes: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.until > stamp)
        .filter_map(|(i, r)| Origin::from_entry(r).map(|q| (i, q)))
        .collect();
    // Prefer a published alert level, then the larger reported magnitude.
    quakes.sort_by(|(i, a), (j, b)| {
        rows[*j].data["level"]
            .as_u64()
            .cmp(&rows[*i].data["level"].as_u64())
            .then_with(|| {
                b.mag
                    .unwrap_or_default()
                    .total_cmp(&a.mag.unwrap_or_default())
            })
            .then_with(|| rows[*i].source.cmp(&rows[*j].source))
    });
    let mut groups: Vec<(usize, Origin, Vec<&str>)> = Vec::new();
    for (i, origin) in quakes {
        let provider = rows[i].source.as_str();
        if let Some((primary, _, sources)) = groups
            .iter_mut()
            .filter(|(_, q, sources)| !sources.contains(&provider) && q.matches(&origin))
            .min_by_key(|(_, q, _)| q.at.abs_diff(origin.at))
        {
            indices[i] = *primary;
            sources.push(provider);
        } else {
            groups.push((i, origin, vec![provider]));
        }
    }
    indices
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
    if observed > fetched + 900
        || observed.saturating_add(7 * 86400) < fetched
        || v.get("group").is_some()
    {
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
        "gdacs" | "usgs" | "emsc" | "geofon" => {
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
            let id = safe_id(v)?;
            if matches!(source, "emsc" | "geofon") {
                if v["kind"] != "EQ"
                    || v["level"] != 0
                    || !in_range(v, "mag", 4.5, 10.)
                    || !id.bytes().all(|b| b.is_ascii_alphanumeric())
                    || id.len() > 32
                {
                    return None;
                }
                let prefix = if source == "emsc" {
                    "https://www.emsc-csem.org/Earthquake_information/earthquake.php?id="
                } else {
                    "https://geofon.gfz.de/eqinfo/event.php?id="
                };
                if v["url"].as_str()?.strip_prefix(prefix)? != id {
                    return None;
                }
            } else if let Some(x) = v["url"].as_str()
                && !match source {
                    "gdacs" => {
                        x.starts_with("https://www.gdacs.org/")
                            || x.starts_with("https://gdacs.org/")
                    }
                    _ => x.starts_with("https://earthquake.usgs.gov/"),
                }
            {
                return None;
            }
            (id.into(), (fetched + 1800).min(observed + 86400))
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
        "open_meteo" | "tomtom" | "cbp" | "usgs" | "gdacs" | "emsc" | "geofon"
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
        crate::road::cleanup().await?;
        crate::auth::cleanup().await?;
        crate::field::cleanup().await?;
    }
    Ok(Json(rows.len()))
}
pub async fn readings(only_current: bool) -> laravel::Result<Vec<Entry>> {
    let cutoff = now() as i64 - if only_current { 0 } else { 21600 };
    let row=db::query!("SELECT COALESCE(jsonb_agg(jsonb_build_object('source',source,'key',key,'fetched',fetched,'data',data,'until',until_at) ORDER BY source,key),'[]')::text AS raw FROM aidflow_feeds WHERE until_at>{cutoff}").select_one().await?.or_abort(500)?;
    let raw: String = row.try_get("raw")?;
    let mut rows: Vec<Entry> = serde_json::from_str(&raw)?;
    rows.extend(crate::road::published().await?);
    Ok(rows)
}
async fn list() -> laravel::Result<Json<Value>> {
    let row=db::query!("SELECT COALESCE(jsonb_agg(jsonb_build_object('source',source,'fetched',fetched,'status',status) ORDER BY source),'[]')::text AS raw FROM aidflow_sources").select_one().await?.or_abort(500)?;
    let raw: String = row.try_get("raw")?;
    let sources: Value = serde_json::from_str(&raw)?;
    let mut rows = readings(false).await?;
    let stamp = now();
    for (i, primary) in representatives(&rows, stamp).into_iter().enumerate() {
        if i != primary {
            let r = &rows[primary];
            rows[i].data["group"] = json!(format!("{}:{}", r.source, r.key));
        }
    }
    Ok(Json(json!({"now":stamp,"sources":sources,"rows":rows})))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_public_seismic_products_can_be_imported_here() {
        let mut reading = json!({"id":"123","kind":"EQ","lat":-30.6,"lon":-68.1,"level":0,
            "radius":100,"at":90000,"mag":4.6,"url":"https://www.emsc-csem.org/Earthquake_information/earthquake.php?id=123"});
        assert_eq!(
            validate("emsc", 90100, &reading),
            Some(("123".into(), 91900))
        );
        assert_eq!(validate("geofon", 90100, &reading), None);
        reading["url"] = json!("https://geofon.gfz.de/eqinfo/event.php?id=123");
        assert!(validate("geofon", 90100, &reading).is_some());
        reading["group"] = json!("gdacs:EQ77");
        assert_eq!(validate("geofon", 90100, &reading), None);
        assert!(
            validate(
                "community",
                90100,
                &json!({"place":1159150667_u64,"at":90000,"closed":true,"minutes":50})
            )
            .is_none()
        );
    }

    #[test]
    fn separate_nearby_aftershocks_and_correlate_independent_catalogs() {
        let quake = |source: &str, seconds: i64, lon: f64, mag: f64, level: u8| Entry {
            key: format!("{source}{seconds}"),
            source: source.into(),
            fetched: 90000,
            until: 91800,
            data: json!({"kind":"EQ","at":89900+seconds,"level":level,"lat":-30.63,"lon":lon,"mag":mag}),
        };
        let rows = [
            quake("emsc", 4, -68.125, 4.6, 0),
            quake("geofon", 5, -68.178, 4.73, 0),
            quake("gdacs", 0, -67.947, 4.6, 1),
            quake("gdacs", 8, -67.947, 4.6, 1),
            quake("usgs", 2, -65., 4.5, 0),
            quake("emsc", 94, -68.125, 7., 0),
        ];
        assert_eq!(representatives(&rows[..3], 90000), vec![2, 2, 2]);
        assert_eq!(representatives(&rows[2..], 90000), vec![0, 1, 2, 3]);
        assert_eq!(representatives(&rows[..3], 91800), vec![0, 1, 2]);
        let mut mixed = rows[..3].to_vec();
        mixed[2].until = 90000;
        assert_eq!(representatives(&mixed, 90000), vec![1, 1, 2]);
    }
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
