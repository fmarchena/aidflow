"""One ten-minute AidFlow import. Public places only, no user or vehicle data."""
import argparse
import csv
import io
import json
import os
import re
import sys
import time
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener
from xml.etree import ElementTree

PANAMA = (1159150667, 1159136879, 1159149505, 1159146487, 1159128433, 1159136885)
# Simulation-only proximity in km. These are NOT actual event footprints.
RADIUS = {"EQ": 100, "FL": 50, "TC": 200, "VO": 50, "WF": 30, "DR": 150, "TS": 100}
LEVEL = {"green": 1, "yellow": 2, "orange": 2, "red": 3}
GDACS = "https://www.gdacs.org/xml/rss_7d.xml"
USGS = "https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/4.5_day.geojson"
EMSC = "https://www.seismicportal.eu/fdsnws/event/1/query"
GEOFON = "https://geofon.gfz.de/fdsnws/event/1/query"
CBP = "https://bwt.cbp.gov/xml/bwt.xml"
FLOW = "https://api.tomtom.com/traffic/services/4/flowSegmentData/absolute/12/json"
# Latin American markets listed for Traffic Flow in the TomTom Maps coverage table.
FLOW_MARKETS = ("MEX", "COL", "ARG", "BRA", "PER", "CHL", "URY")
WEATHER = "temperature_2m,precipitation,wind_speed_10m,wind_gusts_10m,weather_code"
LIMIT = 4 * 1024 * 1024


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None  # Never forward the import token or a vendor key.


client = build_opener(NoRedirect)
client.addheaders = [("User-Agent", "AidFlow/1.0 (+https://github.com/fmarchena/aidflow)")]


def fetch(url, query=None):
    if query:
        url += "?" + urlencode(query, safe=",")
    with client.open(url, timeout=12) as response:
        data = response.read(LIMIT + 1)
        if not data and response.status != 204:
            raise ValueError("empty response")
    if len(data) > LIMIT:
        raise ValueError("response too large")
    return data


def xml(raw, tag):
    if b"<!" in raw and re.search(rb"<!\s*(?:DOCTYPE|ENTITY)", raw, re.I):
        raise ValueError("unexpected declarations")
    root = ElementTree.fromstring(raw.decode("utf-8-sig"))
    if root.tag != tag:
        raise ValueError("unexpected feed")
    return root


def number(value, low, high):
    if type(value) not in (float, int) or not low <= value <= high:
        raise ValueError("out of range")
    return value


def schedule(places, now):
    others = sorted(set(places) - set(PANAMA))
    return list(PANAMA) + others[(now // 600) % 12::12]


def weather(places, now, ids=None):
    if ids is None:
        ids = schedule(places, now)
    query = {"current": WEATHER, "timeformat": "unixtime", "timezone": "UTC",
             "temperature_unit": "celsius", "wind_speed_unit": "kmh", "precipitation_unit": "mm",
             "latitude": ",".join(str(places[i]["lat"]) for i in ids),
             "longitude": ",".join(str(places[i]["lon"]) for i in ids)}
    key = os.getenv("OPEN_METEO_API_KEY")
    if key:
        query["apikey"] = key
    host = "customer-api" if key else "api"
    results = json.loads(fetch(f"https://{host}.open-meteo.com/v1/forecast", query))
    if not isinstance(results, list) or len(ids) != len(results):
        raise ValueError("incomplete weather batch")
    rows = {}
    for entry in results:
        # Open-Meteo can omit location_id for the first point (index zero).
        i = entry.get("location_id", 0)
        if type(i) is not int or not 0 <= i < len(ids) or ids[i] in rows:
            raise ValueError("invalid weather index")
        loc = places[ids[i]]
        if abs(entry["latitude"] - loc["lat"]) > 0.5 or abs(entry["longitude"] - loc["lon"]) > 0.5:
            raise ValueError("unexpected grid location")
        c = entry["current"]
        if c["interval"] != 900:
            raise ValueError("unexpected precipitation interval")
        try:
            rows[ids[i]] = dict(place=ids[i], at=number(c["time"], now-1800, now+60),
                                temp=number(c["temperature_2m"], -90, 70),
                                mm=number(c["precipitation"], 0, 500),
                                wind=number(c["wind_speed_10m"], 0, 500),
                                gust=number(c["wind_gusts_10m"], 0, 600),
                                code=number(c["weather_code"], 0, 99))
        except (ValueError, KeyError):
            continue  # A missing model value must not become a zero.
    if not rows:
        raise ValueError("no usable model data")
    return list(rows.values())


def prime(places):
    # Run once before the regular CronJob. No 60-second span contains more
    # than 330 locations. Keep room for a regular update on the same IP.
    ids = list(PANAMA) + sorted(set(places) - set(PANAMA))
    for start in range(0, len(ids), 55):
        if start and start % 330 == 0:
            time.sleep(65)
        yield "open_meteo", ids[start:start+55]


def event(kind, identifier, when, lat, lon, level, mag, title, url, now):
    # Regional envelope includes the Caribbean, the Guianas and adjacent waters.
    if (kind not in RADIUS or not re.fullmatch(r"[a-zA-Z0-9]{1,32}", identifier)
            or not now-86400 <= when <= now+60
            or not (-57 <= lat <= 34 and -120 <= lon <= -31)
            or (lat > 25 and lon > -96)):
        return None
    if mag is not None:
        mag = number(mag, 0, 10)
    title = " ".join((title or "").split())
    if len(title) > 100:
        title = title[:99].rsplit(" ", 1)[0] + "…"
    return dict(id=identifier, kind=kind, at=when, lat=lat, lon=lon,
                level=LEVEL.get((level or "").lower(), 0), mag=mag,
                radius=RADIUS[kind], title=title, url=url)


def gdacs(places, now):
    feed = xml(fetch(GDACS), "rss").find("channel")
    if feed is None or "GDACS" not in feed.findtext("title", ""):
        raise ValueError("missing channel")
    number(parsedate_to_datetime(feed.findtext("pubDate", "")).timestamp(), now-1800, now+60)
    rows = {}
    for e in feed.findall("item"):
        kind = e.findtext("{*}eventtype")
        eid = e.findtext("{*}eventid", "")
        if not eid.isdecimal() or kind not in RADIUS or e.findtext("{*}iscurrent") != "true":
            continue
        try:
            lat, lon = map(float, e.findtext("{*}point", "").split())
            stamp = e.findtext("{*}fromdate" if kind == "EQ" else "pubDate", "")
            when = int(parsedate_to_datetime(stamp).timestamp())
            severity = e.find("{*}severity")
            mag = (float(severity.get("value")) if kind == "EQ" and severity is not None
                   and severity.get("unit") == "M" else None)
            row = event(kind, kind+eid, when, lat, lon, e.findtext("{*}alertlevel"),
                        mag, re.sub(r" UTC,.*", " UTC", e.findtext("title", "")),
                        f"https://www.gdacs.org/report.aspx?eventtype={kind}&eventid={eid}", now)
        except (TypeError, ValueError):
            continue
        if row and row["at"] >= rows.get(row["id"], {}).get("at", 0):
            rows[row["id"]] = row
    return list(rows.values())


def usgs(places, now):
    feed = json.loads(fetch(USGS))
    if feed["type"] != "FeatureCollection" or not isinstance(feed["features"], list):
        raise ValueError("unexpected USGS feed")
    number(feed["metadata"]["generated"] / 1000, now-1800, now+60)
    rows = []
    for e in feed["features"]:
        p, eid = e["properties"], e["id"]
        if p.get("type") != "earthquake" or p.get("status") == "deleted":
            continue
        lon, lat = e["geometry"]["coordinates"][:2]
        row = event("EQ", eid, p["time"]//1000, lat, lon, p.get("alert"), p.get("mag"),
                    p.get("title"), "https://earthquake.usgs.gov/earthquakes/eventpage/"+eid, now)
        if row:
            rows.append(row)
    return rows


def catalog(url, fmt, now):
    """FDSN defines HTTP 204 as a successful query without events."""
    start = datetime.fromtimestamp(now-86400, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S")
    return fetch(url, dict(minlat=-57, maxlat=34, minlon=-120, maxlon=-31,
                           minmag=4.5, starttime=start, format=fmt, limit=200, nodata=204))


def origin_time(value):
    # GEOFON can send tenths. Before Python 3.11, fromisoformat accepts
    # only millisecond or microsecond precision for fractional seconds.
    value = re.sub(r"(?<=:\d\d)\.(\d{1,6})(?=Z?$|[+-])",
                   lambda m: "." + m[1].ljust(6, "0"), value, count=1)
    instant = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if instant.tzinfo is None:  # FDSN text timestamps are UTC without the suffix.
        instant = instant.replace(tzinfo=timezone.utc)
    return int(instant.timestamp())


def emsc(places, now):
    body = catalog(EMSC, "json", now)
    if not body:
        return []
    feed = json.loads(body)
    if feed["type"] != "FeatureCollection" or not isinstance(feed["features"], list):
        raise ValueError("invalid EMSC result")
    rows = {}
    for item in feed["features"]:
        p = item["properties"]
        # source_id is EMSC's public website ID, distinct from the portal's unid.
        eid = str(p["source_id"])
        if p.get("evtype") not in ("ke", "earthquake") or not eid.isdecimal() or p["mag"] < 4.5:
            continue
        lon, lat = item["geometry"]["coordinates"][:2]
        row = event("EQ", eid, origin_time(p["time"]), lat, lon, None, p["mag"],
                    p.get("flynn_region"), "https://www.emsc-csem.org/Earthquake_information/earthquake.php?id="+eid, now)
        if row:
            rows[eid] = row
    return list(rows.values())


def geofon(places, now):
    body = catalog(GEOFON, "text", now)
    if not body:
        return []
    feed = csv.DictReader(io.StringIO(body.decode("utf-8-sig")), delimiter="|")
    if not {"#EventID", "Time", "Latitude", "Longitude", "Magnitude", "EventType"} <= set(feed.fieldnames or []):
        raise ValueError("invalid GEOFON result")
    rows = {}
    for p in feed:
        if p["EventType"] != "earthquake":
            continue
        eid, mag = p["#EventID"], float(p["Magnitude"])
        if mag < 4.5:
            continue
        row = event("EQ", eid, origin_time(p["Time"]), float(p["Latitude"]), float(p["Longitude"]),
                    None, mag, p.get("EventLocationName"), "https://geofon.gfz.de/eqinfo/event.php?id="+eid, now)
        if row:
            rows[eid] = row
    return list(rows.values())


# CBP port numbers mapped to the corresponding Mexican city in the public catalog.
CROSSINGS = {
    "250401": 1159150751, "250601": 1159150751,  # Tijuana
    "250301": 1159149659, "250302": 1159149659,  # Mexicali
    "240201": 1159146789, "240202": 1159146789,  # Ciudad Juárez
    "230402": 1159149679,                         # Nuevo Laredo
    "230501": 1159129247, "230503": 1159129247,  # Reynosa
    "535501": 1159149677, "535502": 1159149677, "535504": 1159149677,  # Matamoros
}
OFFSETS = {"PST": 8, "PDT": 7, "MST": 7, "MDT": 6, "CST": 6, "CDT": 5}


def cbp(places, now):
    feed = xml(fetch(CBP), "border_wait_time")
    if not feed.findall("port"):
        raise ValueError("missing ports")
    rows = []
    for port in feed.findall("port"):
        pid = port.findtext("port_number")
        lane = port.find("passenger_vehicle_lanes/standard_lanes")
        if (CROSSINGS.get(pid) not in places or port.findtext("border") != "Mexican Border"
                or port.findtext("port_status") != "Open" or lane is None
                or lane.findtext("operational_status") not in ("delay", "no delay")):
            continue
        try:
            clock, zone = lane.findtext("update_time", "").rsplit(" ", 1)
            local = datetime.strptime(port.findtext("date", "") + " " + clock, "%m/%d/%Y At %I:%M %p")
            at = int(local.replace(tzinfo=timezone.utc).timestamp()) + OFFSETS[zone] * 3600
            delay = number(int(lane.findtext("delay_minutes", "")), 0, 1440)
        except (KeyError, ValueError):
            continue
        if now-5400 <= at <= now+60:
            title = " · ".join(filter(None, (port.findtext("port_name"), port.findtext("crossing_name"))))
            rows.append(dict(id=pid, place=CROSSINGS[pid], title=title[:80], at=at, delay=delay))
    return rows


def tomtom(places, now):
    key = os.getenv("TOMTOM_API_KEY")
    if not key:
        return None
    # Alternate two groups. A missing capital does not change other markets' slots.
    capitals = {p["country"]: i for i, p in places.items() if p["rank"] == 0}
    targets = [capitals[cc] for cc in FLOW_MARKETS[(now // 600) % 2::2] if cc in capitals]
    # Optional public catalog IDs for a deployment in another region.
    # Keep the same hard quota and never accept arbitrary coordinates.
    configured = os.getenv("AIDFLOW_TRAFFIC_PLACES", "").strip()
    if configured:
        targets = list(dict.fromkeys(int(x) for x in configured.split(",")))
        if not 1 <= len(targets) <= 4 or any(i not in places for i in targets):
            raise ValueError("invalid traffic catalog selection")
    if not targets:
        return None
    rows = []
    for place in targets:
        p = places[place]
        try:
            raw = fetch(FLOW, {"key": key, "point": f"{p['lat']},{p['lon']}", "unit": "kmph"})
            m = json.loads(raw)["flowSegmentData"]
            if type(m["roadClosure"]) is not bool:
                raise ValueError("invalid road closure")
            rows.append(dict(place=place, at=now, speed=number(m["currentSpeed"], 0, 300),
                             free=number(m["freeFlowSpeed"], 1, 300),
                             confidence=number(m["confidence"], 0, 1), closed=m["roadClosure"]))
        except HTTPError as exc:
            if exc.code != 404:
                raise
        except (KeyError, TypeError, ValueError):
            continue
    if not rows:
        raise ValueError("no flow samples")
    return rows


def encode(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False, allow_nan=False).encode()


def batches(source, fetched, rows, status="ok"):
    packet = dict(source=source, fetched=fetched, rows=[], status=status)
    base = size = len(encode(packet))
    for row in rows:
        extra = len(encode(row)) + 1
        if base + extra > 29000:
            raise ValueError("oversized row")
        if len(packet["rows"]) == 75 or size + extra > 29000:
            yield encode(packet)
            packet["rows"] = []
            size = base
        packet["rows"].append(row)
        size += extra
    yield encode(packet)


def send(dest, token, data):
    req = Request(dest, data, headers={"Content-Type": "application/json",
                                       "Authorization": f"Bearer {token}"})
    # The application checks the canonical Host even on the internal Service.
    if os.getenv("AIDFLOW_IMPORT_HOST"):
        req.add_header("Host", os.environ["AIDFLOW_IMPORT_HOST"])
    with client.open(req, timeout=12) as response:
        if response.status not in range(200, 300):
            raise ValueError("import refused")


def reason(exc):
    return f"HTTP {exc.code}" if isinstance(exc, HTTPError) else type(exc).__name__


SOURCES = {"open_meteo": weather, "gdacs": gdacs, "emsc": emsc, "geofon": geofon,
           "usgs": usgs, "cbp": cbp, "tomtom": tomtom}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true", help="print JSON lines without posting")
    parser.add_argument("--source", choices=SOURCES, action="append")
    args = parser.parse_args()
    dest = os.getenv("AIDFLOW_IMPORT_URL", "http://api/api/aidflow/signals/import")
    token = os.getenv("AIDFLOW_COLLECTOR_TOKEN", "")
    target = urlsplit(dest)
    if not args.dry_run and (not token or target.username or target.query or target.fragment
            or not target.hostname or target.path != "/api/aidflow/signals/import"
            or not (target.scheme == "https" or (target.scheme == "http"
                    and (target.hostname in ("api", "localhost", "127.0.0.1") or
                         target.hostname.endswith((".svc", ".svc.cluster.local")))))):
        parser.error("provide a trusted import endpoint and collector token")
    here = Path(__file__).resolve().parent
    default = here/"places.json" if (here/"places.json").exists() else here.parent/"api/src/places.json"
    places = {int(i): p for i, p in json.loads(Path(os.getenv("AIDFLOW_PLACES", default)).read_text()).items()}
    failed = False
    work = (prime(places) if os.getenv("AIDFLOW_PRIME") == "1"
            else ((name, None) for name in dict.fromkeys(args.source or SOURCES)))
    for source, ids in work:
        now = int(time.time())
        try:
            rows = weather(places, now, ids) if ids else SOURCES[source](places, now)
            status = "unconfigured" if rows is None else "ok"
            packets = list(batches(source, now, rows or [], status))
        except Exception as exc:
            # Only a status and exception class are safe. URLs may carry API keys.
            print(source, "fetch failed:", reason(exc), file=sys.stderr)
            packets = batches(source, now, [], "error")
            if ids:
                failed = True
        for packet in packets:
            try:
                if args.dry_run:
                    print(packet.decode())
                else:
                    send(dest, token, packet)
                    print(source, "imported", len(packet), "bytes")
            except Exception as exc:
                failed = True
                print(source, "import failed:", reason(exc), file=sys.stderr)
        if ids and failed:
            break
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
