"""Find local alternate road segments for simulated blockages (OSM, ODbL)."""
import json
import sys
from pathlib import Path
from heapq import heappush, heappop
from build_roads import CITY_FILE, SOURCES, DATE, REPO, distance, read_graph, routes, simplify, write_json


def bypass(graph, coords, turns, a, b, point, radius, limit):
    # Remove every directed road edge passing inside the disruption footprint.
    costs, queue, links = {(a, 0): 0}, [(0, 0, a, 0)], {}
    while queue:
        _, cost, node, prev = heappop(queue)
        state = node, prev
        if cost > costs[state]:
            continue
        if node == b:
            nodes = [b]
            while state in links:
                state, section = links[state]
                nodes.extend(section[-2::-1])
            return nodes[::-1]
        rules = turns.get(state, ())
        for nxt, way, duration, length, section in graph[node]:
            if any((road == way) != required for required, road in rules):
                continue
            ncost = cost + duration
            if ncost > limit or ncost >= costs.get((nxt, way), float("inf")):
                continue
            if any(distance(point, coords[p]) < radius for p in section):
                continue
            costs[nxt, way] = ncost
            links[nxt, way] = state, section
            heappush(queue, (ncost + distance(coords[nxt], coords[b]) / 96, ncost, nxt, way))
    return []


def alternate(graph, coords, turns, path, km, cache):
    cumulative = [0.]
    for x, y in zip(path, path[1:]):
        cumulative.append(cumulative[-1] + distance(coords[x], coords[y]))
    index = [i for i, n in enumerate(path) if n in graph]
    if len(index) < 5:
        return
    width = min(10, km * 0.12)
    for proportion in [0.68, 0.82, 0.53, 0.91, 0.4, 0.25]:
        at = min(index, key=lambda i: abs(cumulative[i] - proportion * km))
        low = [i for i in index if cumulative[i] < cumulative[at] - width]
        high = [i for i in index if cumulative[i] > cumulative[at] + width]
        a, b = low[-1] if low else 0, high[0] if high else index[-1]
        if at == a or at == b or cumulative[a] < 0.12 * km:
            continue
        key = path[a], path[b], path[at]
        if key not in cache:
            cache[key] = bypass(graph, coords, turns, *key[:2], coords[key[2]],
                                min(width / 8, 0.35), min(1.5, (width * 5 + 5)/48))
        nodes = cache[key]
        if not nodes:
            continue
        # Keep the common prefix and suffix of the original road.
        while len(nodes) > 2 and a < at and nodes[1] == path[a + 1]:
            a += 1
            nodes = nodes[1:]
        while len(nodes) > 2 and b > at and nodes[-2] == path[b - 1]:
            b -= 1
            nodes = nodes[:-1]
        real = sum(distance(coords[x], coords[y]) for x, y in zip(nodes, nodes[1:]))
        extra = round(real - (cumulative[b] - cumulative[a]))
        if extra < 1 or extra > 75 or a >= at or b <= at:
            continue
        shape = simplify([coords[n] for n in nodes], 0.00035)
        return {"extra": extra, "fork": round(cumulative[a] / km * 10000),
                "join": round(cumulative[b] / km * 10000),
                "cut": round(cumulative[at] / km * 10000),
                "points": [round(v * 100000) for p in shape for v in p]}


def main(directory):
    catalog = json.loads(CITY_FILE.read_text())
    cities = {k: (v["lon"], v["lat"]) for k, v in catalog.items() if v["country"] in SOURCES}
    files = [directory / f"{name}-{DATE}.osm.pbf" for name in SOURCES.values()]
    graph, coords, terminals, turns = read_graph(files, cities)
    names = {n: cid for cid, n in terminals.items()}
    out, cache = {}, {}
    for cid, source in terminals.items():
        for node, km, path in routes(graph, source, terminals, turns):
            data = alternate(graph, coords, turns, path, km, cache)
            if data:
                out[cid + "-" + names[node]] = data
        print(catalog[cid]["name"], len(out), flush=True)
    write_json(REPO / "api/src/detours.json", out)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
