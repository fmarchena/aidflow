"""Compute the demo's directed road atlas from local Geofabrik OSM extracts.

Run with Python 3.12, osmium 4.4.0 and the inputs listed in docs/rutas.md.
Geometry and distances are OpenStreetMap-derived data, under ODbL 1.0.
"""

from collections import defaultdict
from heapq import heappop, heappush
from math import asin, cos, radians, sin, sqrt
from pathlib import Path
import json
import sys

import osmium


REPO = Path(__file__).resolve().parents[1]
SOURCES = {"PAN": "panama", "CRI": "costa-rica"}
# Class weights only select the path. The simulator uses its own fleet speeds.
SPEEDS = {
    "motorway": 95, "trunk": 80, "primary": 65, "secondary": 50, "tertiary": 40,
    "unclassified": 30, "residential": 20, "living_street": 10,
}
BLOCKED = {"private", "no", "delivery", "agricultural", "forestry", "customers"}
DATE = "261213"
CITY_FILE = REPO / "api/src/places.json"


def distance(p, q):
    x1, y1 = p
    x2, y2 = q
    a = sin(radians(y2 - y1) / 2) ** 2
    b = cos(radians(y1)) * cos(radians(y2)) * sin(radians(x2 - x1) / 2) ** 2
    return 12742 * asin(min(1, sqrt(a + b)))


def accessible(tags):
    for tag in ("motorcar", "motor_vehicle", "vehicle", "access"):
        if tag in tags:
            return tags[tag] not in BLOCKED
    return True


def neighborhood(point):
    x, y = point
    return int(x * 20), int(y * 20)


def read_graph(files, cities):
    # Retain local streets near terminals plus the intercity network everywhere.
    tiles = set()
    for p in cities.values():
        x, y = neighborhood(p)
        tiles.update((x + dx, y + dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1))
    coords, ways = {}, {}
    denied = set()
    turns = defaultdict(list)
    for path in files:
        for obj in osmium.FileProcessor(path).with_locations():
            tags = obj.tags
            if obj.is_node():
                if "barrier" in tags and (not accessible(tags) or tags["barrier"] in {
                    "bollard", "block", "cycle_barrier", "bus_trap", "jersey_barrier",
                }):
                    denied.add(obj.id)
            elif obj.is_way():
                highway = tags.get("highway", "")
                road = highway.removesuffix("_link")
                if road not in SPEEDS or not accessible(tags) or tags.get("area") == "yes":
                    continue
                if len(obj.nodes) < 2 or obj.id in ways:
                    continue
                start = obj.nodes[0]
                if road in {"residential", "living_street"} and neighborhood(
                    (start.lon, start.lat)
                ) not in tiles:
                    continue
                ids = []
                for n in obj.nodes:
                    coords[n.ref] = (n.lon, n.lat)
                    ids.append(n.ref)
                implicit = tags.get("junction") == "roundabout" or highway == "motorway"
                oneway = tags.get("oneway", "yes" if implicit else "no")
                if oneway == "-1":
                    ids.reverse()
                speed = SPEEDS[road]
                if highway.endswith("_link"):
                    speed = min(speed, 35)
                if tags.get("surface") in ("unpaved", "gravel", "sand", "dirt", "ground"):
                    speed = min(speed, 15)
                ways[obj.id] = (ids, oneway in ("yes", "true", "1", "-1"), speed)
            elif tags.get("type") == "restriction":
                rule = tags.get("restriction", "")
                members = {(m.role, m.type): m.ref for m in obj.members}
                via = members.get(("via", "n"))
                incoming = members.get(("from", "w"))
                outgoing = members.get(("to", "w"))
                if via and incoming and outgoing and incoming != outgoing:
                    turns[via, incoming].append((rule.startswith("only_"), outgoing))

    graph, ends = defaultdict(list), set()
    seen = set()
    for ids, _, _ in ways.values():
        for node in ids:
            if node in seen:
                ends.add(node)
            seen.add(node)
    # Snap each catalog reference to a nearby motor road in the same area.
    cells = defaultdict(list)
    for node, point in coords.items():
        key = neighborhood(point)
        if key in tiles and node not in denied:
            cells[key].append(node)
    terminals = {}
    for cid, point in cities.items():
        x, y = neighborhood(point)
        nearest = min(
            (n for i in (-1, 0, 1) for j in (-1, 0, 1) for n in cells[x+i, y+j]),
            key=lambda n: distance(point, coords[n]), default=None,
        )
        if nearest is not None and distance(coords[nearest], point) <= 3:
            terminals[cid] = nearest
            ends.add(nearest)
    for way, (ids, single, speed) in ways.items():
        first = 0
        for i in range(1, len(ids)):
            if ids[i] not in ends and i < len(ids) - 1:
                continue
            section = ids[first:i+1]
            first = i
            if denied.intersection(section):
                continue
            length = sum(distance(coords[a], coords[b]) for a, b in zip(section, section[1:]))
            a, b = section[0], section[-1]
            graph[a].append((b, way, length / speed, length, section))
            if not single:
                graph[b].append((a, way, length / speed, length, section[::-1]))
    return graph, coords, terminals, turns


def routes(graph, source, terminals, turns):
    # Track incoming ways at junctions with mapped turn restrictions.
    pending = set(terminals.values()) - {source}
    queue, costs, links = [(0, source, 0)], {(source, 0): 0}, {}
    restricted = {node for node, _ in turns}
    while queue and pending:
        cost, node, prev = heappop(queue)
        if cost != costs[node, prev]:
            continue
        if node in pending:
            pending.remove(node)
            state = (node, prev)
            km, nodes = 0, [node]
            while state in links:
                state, length, section = links[state]
                nodes.extend(section[-2::-1])
                km += length
            yield node, km, nodes[::-1]
        rules = turns.get((node, prev), ())
        for nxt, way, duration, length, section in graph[node]:
            if any((road == way) != required for required, road in rules):
                continue
            state = (nxt, way if nxt in restricted else 0)
            candidate = cost + duration
            if candidate < costs.get(state, float("inf")):
                costs[state] = candidate
                links[state] = ((node, prev), length, section)
                heappush(queue, (candidate, *state))


def simplify(points, tolerance=0.00065):
    """Simplify only the displayed line. Distances use all OSM vertices."""
    if len(points) < 3:
        return points
    x, y = points[0]
    a, b = points[-1][0] - x, points[-1][1] - y
    scale = a * a + b * b
    best, index = 0, 0
    for i, (u, v) in enumerate(points[1:-1], 1):
        m = max(0, min(1, ((u - x)*a + (v - y)*b) / scale)) if scale else 0
        d = (u - x - m*a) ** 2 + (v - y - m*b) ** 2
        if d > best:
            best, index = d, i
    if best <= tolerance ** 2:
        return [points[0], points[-1]]
    return simplify(points[:index+1])[:-1] + simplify(points[index:])


def compress(paths, coords):
    # Split where selected paths diverge. Share geometry in either direction.
    edges = defaultdict(set)
    cuts = set()
    for nodes in paths.values():
        cuts.update([nodes[0], nodes[-1]])
        for a, b in zip(nodes, nodes[1:]):
            edges[a].add(b)
            edges[b].add(a)
    cuts.update(n for n, neighbors in edges.items() if len(neighbors) != 2)
    cache, arcs, indexes = {}, [], {}
    for key, nodes in paths.items():
        ids, first = [], 0
        for end in range(1, len(nodes)):
            if nodes[end] not in cuts:
                continue
            arc = tuple(nodes[first:end+1])
            first = end
            if arc not in cache:
                shape = simplify([coords[n] for n in arc])
                arcs.append([round(value * 100000) for p in shape for value in p])
                cache[arc] = len(arcs)
                cache[arc[::-1]] = -len(arcs)
            ids.append(cache[arc])
        indexes[key] = ids
    return arcs, indexes


def validate(data, lengths, cities):
    """Reject disconnected shapes and mismatched planner distances before saving."""
    if not lengths or data["routes"].keys() != lengths.keys():
        raise ValueError("Route keys do not match distance table")
    for key, indexes in data["routes"].items():
        source, dest = key.split("-")
        shape = []
        for index in indexes:
            arc = data["arcs"][abs(index) - 1]
            coords = [(x / 100000, y / 100000) for x, y in zip(arc[::2], arc[1::2])]
            if index < 0:
                coords.reverse()
            if shape and shape[-1] != coords[0]:
                raise ValueError(f"Disconnected road segments in {key}")
            shape.extend(coords[1:] if shape else coords)
        if distance(shape[0], cities[source]) > 3 or distance(shape[-1], cities[dest]) > 3:
            raise ValueError(f"Road endpoint outside the 3 km tolerance for {key}")
        displayed = sum(distance(a, b) for a, b in zip(shape, shape[1:]))
        if abs(displayed - lengths[key]) > 1 + 0.05 * lengths[key]:
            raise ValueError(f"Excessive simplification on {key}")


def write_json(path, data):
    encoded = json.dumps(data, separators=(",", ":"), ensure_ascii=False) + "\n"
    if not path.exists() or path.read_text(encoding="utf-8") != encoded:
        path.write_text(encoded, encoding="utf-8")


def main(directory):
    catalog = json.loads(CITY_FILE.read_text(encoding="utf-8"))
    cities = {k: (v["lon"], v["lat"]) for k, v in catalog.items() if v["country"] in SOURCES}
    sources = [f"{region}-{DATE}.osm.pbf" for region in SOURCES.values()]
    graph, coords, terminals, turns = read_graph([directory / name for name in sources], cities)
    names = {n: cid for cid, n in terminals.items()}
    paths, lengths = {}, {}
    for cid, node in terminals.items():
        for dest, km, nodes in routes(graph, node, terminals, turns):
            key = cid + "-" + names[dest]
            paths[key] = nodes
            lengths[key] = max(1, round(km))
        print(catalog[cid]["name"], round(distance(cities[cid], coords[node]), 2), "km snap")
    arcs, indexes = compress(paths, coords)
    data = {
        "attribution": "© OpenStreetMap contributors",
        "copyright": "https://www.openstreetmap.org/copyright",
        "license": "https://opendatacommons.org/licenses/odbl/1-0/",
        "extracts": ["https://download.geofabrik.de/central-america/" + f for f in sources],
        "arcs": arcs,
        "routes": indexes,
    }
    validate(data, lengths, cities)
    print(len(paths), "directed routes,", len(arcs), "shared arcs")
    write_json(REPO / "web/src/roads.json", data)
    write_json(REPO / "api/src/distances.json", lengths)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
