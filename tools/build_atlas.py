"""Generate offline data from the three Natural Earth 5.1.2 10m layers."""

import json
from pathlib import Path
import sys

REPO = Path(__file__).resolve().parents[1]
COUNTRIES = dict(zip(
    'PAN MEX GTM BLZ HND SLV NIC CRI CUB DOM HTI PRI COL VEN ECU PER BOL BRA ARG PRY URY CHL GUY SUR'.split(),
    'Panamá|México|Guatemala|Belice|Honduras|El Salvador|Nicaragua|Costa Rica|Cuba|República Dominicana|Haití|Puerto Rico|Colombia|Venezuela|Ecuador|Perú|Bolivia|Brasil|Argentina|Paraguay|Uruguay|Chile|Guyana|Surinam'.split('|'),
))
NAMES = {'Panama City': 'Ciudad de Panamá',
         'Penonome': 'Penonomé',
         'Mexico City': 'Ciudad de México',
         'Guatemala City': 'Ciudad de Guatemala',
         'Havana': 'La Habana',
         'Port-au-Prince': 'Puerto Príncipe',
         'Bogota': 'Bogotá',
         'Belmopan': 'Belmopán',
         'Belize City': 'Ciudad de Belice'}
NEIGHBORS = "USA FRA JAM TTO BHS BRB ABW CUW LCA ATG VCT GRD DMA KNA FLK TCA".split()
DETAIL = "CRI GTM SLV HND BLZ PRI DOM HTI CUB NIC".split()


def features(root, layer):
    path = root / f"ne_10m_{layer}.geojson"
    if not path.exists():
        path = root / f"{layer}.geojson"
    return json.loads(path.read_text(encoding="utf-8"))["features"]


def save(path, data):
    content = json.dumps(data, ensure_ascii=False, separators=(",", ":"))
    (REPO / path).write_text(content + "\n", encoding="utf-8")


def locations(root):
    places = [item["properties"] for item in features(root, "populated_places_simple")]
    cities = {}
    for code in COUNTRIES:
        rows = [p for p in places if p["adm0_a3"] == code]
        rows.sort(key=lambda p: (-p["adm0cap"], -p["pop_max"]))
        seen = set()
        for rank, place in enumerate(rows[:40]):
            name = NAMES.get(place["name"], place["name"]).strip()
            if not name or name in seen or len(name) > 32 or not name[0].isalnum():
                continue
            if any(not (k.isalnum() or k in " .()-/") for k in name):
                continue
            seen.add(name)
            cities[place["ne_id"]] = {
                "name": name, "country": code,
                "lat": round(place["latitude"], 5), "lon": round(place["longitude"], 5),
                "rank": rank,
            }
        if len(seen) < 4:
            raise ValueError(f"Too few places for {code}")
    return cities


def simplify(points, tolerance):
    """Douglas–Peucker simplification in degrees for display only."""
    if len(points) < 3:
        return points
    x, y = points[0]
    a, b = points[-1][0] - x, points[-1][1] - y
    scale = a * a + b * b
    best, split = 0, 0
    for i, (u, v) in enumerate(points[1:-1], 1):
        ratio = ((u - x) * a + (v - y) * b) / scale if scale else 0
        m = max(0, min(1, ratio))
        distance = (u - x - m * a) ** 2 + (v - y - m * b) ** 2
        if distance > best:
            best, split = distance, i
    if best <= tolerance ** 2:
        return [points[0], points[-1]]
    return simplify(points[:split + 1], tolerance)[:-1] + simplify(points[split:], tolerance)


def svg(points, tolerance, closed=True):
    points = simplify(points, tolerance)
    if len(points) < (4 if closed else 2):
        return ""
    # Relative SVG lines reduce the payload. Round before subtracting to retain every vertex.
    coords = [(round(x * 1000), round(-y * 1000)) for x, y in points]
    lines = " ".join(f"{x-u},{y-v}" for (u, v), (x, y) in zip(coords, coords[1:]))
    return f"M{coords[0][0]},{coords[0][1]}l{lines}" + ("Z" if closed else "")


def atlas(root):
    paths, lines = {}, []
    for item in features(root, "admin_0_countries"):
        code = item["properties"]["ADM0_A3"]
        if code not in COUNTRIES and code not in NEIGHBORS:
            continue
        geometry = item["geometry"]
        polygons = geometry["coordinates"]
        if geometry["type"] == "Polygon":
            polygons = [polygons]
        tolerance = 0.003 if code == "PAN" else 0.009 if code in DETAIL else 0.03
        paths[code] = "".join(
            svg(p[0], tolerance) for p in polygons
            if any(-122 < x < -30 and -58 < y < 35 for x, y in p[0])
        )
    for item in features(root, "admin_1_states_provinces_lines"):
        geometry = item["geometry"]
        if not geometry or item["properties"]["ADM0_NAME"] != "Panama":
            continue
        segments = geometry["coordinates"]
        if geometry["type"] == "LineString":
            segments = [segments]
        for segment in segments:
            if all(-83.2 < x < -77 and 7 < y < 10 for x, y in segment):
                lines.append(svg(segment, 0.004, closed=False))
    return {"countries": COUNTRIES, "paths": paths, "provinces": "".join(lines)}


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 tools/build_atlas.py DIRECTORY")
    source = Path(sys.argv[1])
    places, shapes = locations(source), atlas(source)
    save("api/src/places.json", places)
    save("web/src/atlas.json", shapes)
    print(f"{len(places)} locations across {len(COUNTRIES)} countries and territories")
