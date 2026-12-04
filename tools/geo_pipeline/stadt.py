"""Stadt-Daten für Ruinen, Bauwerke und Fluss-Strömung (Teil von build_innsbruck.py).

Ein: Rahmen `f`, OSM (Cache), Zusatz-OSM (Bahn, Orte; einmal nachgeladen, Cache raw_data/osm_innsbruck_<size>_extra.json),
     Höhen (roh und mit Flussbetten), Maske, Wasserspiegel. Aus: raw_data/geo/stadt.json, raw_data/geo/flow.bin.
Tuning: ZONEN (Altstadt/Kern/Mariahilf), LEVELS_* (Stockwerke ohne OSM-Angabe), FLOW_SPEED (m/s je Gewässer).
Leistung: vektorisiert bzw. STRtree, ein Lauf < 1 min.
"""
import json
import math

import numpy as np
from shapely.geometry import LineString, MultiPolygon, Point, Polygon
from shapely.ops import linemerge, unary_union
from shapely.prepared import prep
from shapely.strtree import STRtree

Y0_M = 520.0
CENTER_LL = (47.26861, 11.39333)  # Goldenes Dachl
ALTSTADT_R, KERN_R, MARIAHILF_D = 230.0, 1600.0, 75.0
LEVELS_KERN, LEVELS_AUSSEN = (3, 5), (1, 2)
FLOW_SPEED = {"Inn": 1.6, "Sill": 2.4, "river": 1.2, "stream": 0.9, "canal": 0.5}
HEROES = {  # Schlüssel → (Name in OSM, erlaubte Elementtypen)
    "triumphpforte": ("Triumphpforte", "node"), "annasaeule": ("Annasäule", "node"), "stadtturm": ("Stadtturm", "way"),
    "goldenes_dachl": ("Goldenes Dachl", "way"), "dom": ("Dom zu St. Jakob", "way"), "bergisel": ("Bergisel-Sprungschanze", "way"),
}
KIND = {"innmauer": 0, "viadukt": 1, "standseilbahn": 2, "strasse": 3, "fuss": 4}
FOOT = {"footway", "path", "cycleway", "steps", "pedestrian", "bridleway"}


def load_extra(f, raw, fetch, log, overpass):
    path = raw / f"osm_innsbruck_{int(f.size)}_extra.json"
    if path.exists():
        return json.loads(path.read_text(encoding="utf-8"))
    m = 300
    lat_a, lon_a = f.latlon(f.x0 - m, f.z0 + f.size + m)
    lat_b, lon_b = f.latlon(f.x0 + f.size + m, f.z0 - m)
    bb = f"{min(lat_a, lat_b):.5f},{min(lon_a, lon_b):.5f},{max(lat_a, lat_b):.5f},{max(lon_a, lon_b):.5f}"
    q = f"""[out:json][timeout:180];
(
  way["railway"~"^(rail|light_rail|tram|funicular|narrow_gauge|subway)$"]({bb});
  node["place"~"^(suburb|quarter|neighbourhood|village|hamlet|locality)$"]({bb});
);
out body geom;"""
    for url in overpass:
        log(f"OSM-Zusatz (Bahn, Orte): frage {url} ab")
        r = fetch(url, data={"data": q}, timeout=240, tries=2, ok=lambda r: len(r.content) > 20000 and b'"elements"' in r.content[:2000])
        if r is not None:
            path.write_bytes(r.content)
            return r.json()
    log("OSM-Zusatz nicht ladbar: ohne Bahn-Viadukte und Ortsnamen weiter")
    return {"elements": []}


def _ll_to_world(f, lat, lon):
    x, z = f.world(lon, lat)
    return float(x), float(z)


def _sample(f, a, x, z):
    from scipy import ndimage
    u, v = f.cell(np.asarray(x, np.float64), np.asarray(z, np.float64))
    return ndimage.map_coordinates(a, [np.atleast_1d(v), np.atleast_1d(u)], order=1, mode="nearest")


def _num(s):
    try:
        return float(str(s).replace("m", "").replace(",", ".").strip())
    except ValueError:
        return None


def _inn(osm, shapes, rivers):
    """Inn als Linie (flussab) und als Wasserfläche."""
    inn = rivers.get("Inn")
    lines = list(inn.geoms) if inn is not None and hasattr(inn, "geoms") else ([inn] if inn is not None else [])
    line = linemerge(lines) if lines else None
    if line is not None and line.geom_type == "MultiLineString":
        line = max(line.geoms, key=lambda g: g.length)
    near = line.buffer(45) if line is not None else None
    water = unary_union([g for g in shapes[2] if not g.is_empty and near is not None and g.intersects(near)]) if near is not None else None
    return line, water


def buildings(f, osm, inn_line, inn_water, hero_names):
    """Gebäude-Umrisse mit Stockwerken und Zone (0 außen, 1 Kern, 2 Mariahilf-Zeile, 3 Altstadt)."""
    cx, cz = _ll_to_world(f, *CENTER_LL)
    mh = prep(inn_water.buffer(MARIAHILF_D)) if inn_water is not None else None
    out, n_lv = [], 0
    for g, t, e in osm.geoms(lambda t: "building" in t):
        if not isinstance(g, (Polygon, MultiPolygon)) or t.get("name") in hero_names or t.get("tunnel") or t.get("location") == "underground":
            continue
        for p in (g.geoms if isinstance(g, MultiPolygon) else [g]):
            if p.area < 30 or p.is_empty:
                continue
            c = p.centroid
            if not (f.x0 < c.x < f.x0 + f.size and f.z0 < c.y < f.z0 + f.size):
                continue
            s = p.simplify(0.6)
            if not isinstance(s, Polygon) or s.is_empty or len(s.exterior.coords) < 4:
                continue
            d = math.hypot(c.x - cx, c.y - cz)
            zone = 3 if d < ALTSTADT_R else 1 if d < KERN_R else 0
            if zone != 3 and mh is not None and mh.contains(c) and inn_line is not None and abs(c.x - cx) < 1100:
                q = inn_line.interpolate(inn_line.project(c))
                if c.y < q.y:  # nördlich des Inns (z wächst nach Süden)
                    zone = 2
            lv = _num(t.get("building:levels"))
            hg = _num(t.get("height"))
            if lv is None and hg is not None:
                lv = hg / 3.2
            if lv is not None:
                n_lv += 1
            else:
                lo, hi = LEVELS_KERN if zone else LEVELS_AUSSEN
                lv = lo + (e["id"] * 2654435761 >> 7) % (hi - lo + 1)
                if zone >= 2:
                    lv = max(lv, 4)
            if t.get("building") in ("garage", "garages", "shed", "hut", "carport", "roof", "kiosk"):
                lv = min(lv, 1)
            pts = [[round(x, 1), round(z, 1)] for x, z in s.exterior.coords[:-1]]
            out.append({"z": zone, "l": int(max(1, min(16, round(lv)))), "p": pts})
    return out, n_lv


def deck_heights(f, h_raw, wl, pts):
    """Fahrbahnhöhe (Welt-y) je Punkt: zwischen den Widerlagern (höchster Boden 0..8 m außerhalb der Enden) linear, über Wasser ≥ Spiegel + 2 m."""
    a, b = np.array(pts[0]), np.array(pts[-1])

    def end(p, q):
        d = p - q
        d = d / max(np.linalg.norm(d), 1e-6)
        s = np.array([p + d * k for k in (0, 2, 4, 6, 8)])
        return float(_sample(f, h_raw, s[:, 0], s[:, 1]).max())

    ha, hb = end(a, np.array(pts[1])), end(b, np.array(pts[-2]))
    line = LineString(pts)
    L = max(line.length, 1e-3)
    w = _sample(f, np.nan_to_num(wl, nan=0.0), [p[0] for p in pts], [p[1] for p in pts])
    # OSM teilt Brücken oft in der Flussmitte: ein Ende über Wasser hat kein Widerlager, dort gilt das andere Ende
    if w[0] > 100:
        ha = max(hb, float(w[0]) + 2.0)
    if w[-1] > 100:
        hb = max(ha, float(w[-1]) + 2.0)
    ys = []
    for p, wv in zip(pts, w):
        y = ha + (hb - ha) * line.project(Point(p)) / L
        if wv > 100:
            y = max(y, float(wv) + 2.0)
        ys.append(round(y - Y0_M, 2))
    return ys


def lines(f, extra, h_raw, wl, bridges, inn_water, urban):
    """Innmauer, Bahn-Viadukte, Standseilbahn-Brücke, Straßen- und Fußgängerbrücken (mit Fahrbahnhöhen)."""
    out = []
    if inn_water is not None:
        bank = inn_water.boundary.intersection(urban)
        for ln in getattr(bank, "geoms", [bank]):
            if isinstance(ln, LineString) and ln.length > 25:
                s = ln.simplify(1.5)
                out.append({"k": KIND["innmauer"], "w": 1.2, "p": [[round(x, 1), round(z, 1)] for x, z in s.coords]})
    for e in extra.get("elements", []):
        t = e.get("tags", {})
        if e["type"] != "way" or "railway" not in t or t.get("bridge") in (None, "no") or "geometry" not in e:
            continue
        if t.get("tunnel") not in (None, "no"):
            continue
        x, z = f.world([g["lon"] for g in e["geometry"]], [g["lat"] for g in e["geometry"]])
        pts = [[round(float(a), 1), round(float(b), 1)] for a, b in zip(x, z)]
        if len(pts) < 2 or not any(f.x0 < p[0] < f.x0 + f.size and f.z0 < p[1] < f.z0 + f.size for p in pts):
            continue
        k = KIND["standseilbahn"] if t["railway"] == "funicular" else KIND["viadukt"]
        out.append({"k": k, "w": 4.0 if t["railway"] != "rail" else 7.0, "p": pts, "y": deck_heights(f, h_raw, wl, pts), "n": t.get("name", "")})
    for g, t, bw in bridges:
        pts = [[round(x, 1), round(z, 1)] for x, z in g.coords]
        if len(pts) < 2:
            continue
        k = KIND["fuss"] if t.get("highway") in FOOT else KIND["strasse"]
        out.append({"k": k, "w": round(float(bw), 1), "p": pts, "y": deck_heights(f, h_raw, wl, pts), "n": t.get("name", "")})
    return out


def heroes(f, osm, h_raw):
    """Wahrzeichen an ihrer echten Stelle: Ort, Grundriss, Ausrichtung (Hauptachse bzw. nächste Straße), Bodenhöhe."""
    roads = [(g, t) for g, t, _ in osm.geoms(lambda t: t.get("highway") in ("pedestrian", "primary", "secondary", "tertiary", "residential", "living_street")) if isinstance(g, LineString)]
    tree = STRtree([g for g, _ in roads])
    found = {}
    for g, t, e in osm.geoms(lambda t: t.get("name") in {v[0] for v in HEROES.values()}):
        for key, (name, typ) in HEROES.items():
            if t.get("name") != name or e["type"] != typ or key in found:
                continue
            c = g.centroid
            outline, yaw, size = None, 0.0, [0.0, 0.0]
            if isinstance(g, Polygon):
                outline = [[round(x, 1), round(z, 1)] for x, z in g.exterior.coords[:-1]]
                r = list(g.minimum_rotated_rectangle.exterior.coords)
                e1, e2 = np.subtract(r[1], r[0]), np.subtract(r[2], r[1])
                lng, sht = (e1, e2) if np.linalg.norm(e1) >= np.linalg.norm(e2) else (e2, e1)
                yaw = math.atan2(lng[0], lng[1])
                size = [round(float(np.linalg.norm(lng)), 1), round(float(np.linalg.norm(sht)), 1)]
            else:
                road = roads[tree.nearest(c)][0]
                p0 = road.interpolate(max(0.0, road.project(c) - 5))
                p1 = road.interpolate(min(road.length, road.project(c) + 5))
                yaw = math.atan2(p1.x - p0.x, p1.y - p0.y)  # Straßenrichtung
            found[key] = {"key": key, "name": name, "x": round(c.x, 1), "z": round(c.y, 1), "yaw": round(yaw, 4), "size": size,
                          "y": round(float(_sample(f, h_raw, c.x, c.y)[0]) - Y0_M, 2), "outline": outline}
    return [found[k] for k in HEROES if k in found]


def flow(f, osm, wl_grid, wres, wl):
    """Strömung je Wasserpunkt (8 m): Richtung der nächsten Gewässerlinie (flussab nach dem Spiegel), Betrag nach Gewässer; Teiche 0."""
    ln, sp = [], []
    for g, t, _ in osm.geoms(lambda t: t.get("waterway") in ("river", "stream", "canal")):
        if isinstance(g, LineString) and g.length > 20:
            ln.append(g)
            sp.append(FLOW_SPEED.get(t.get("name"), FLOW_SPEED.get(t["waterway"], 0.6)))
    n = wl_grid.shape[0]
    out = np.zeros((n, n, 2), np.int8)
    if not ln:
        return out
    # flussab ausrichten: Spiegel am Anfang höher als am Ende
    lw = np.nan_to_num(wl, nan=0.0)
    for i, g in enumerate(ln):
        a, b = g.coords[0], g.coords[-1]
        ya, yb = _sample(f, lw, [a[0], b[0]], [a[1], b[1]])
        if ya > 100 and yb > 100 and ya < yb:
            ln[i] = LineString(list(g.coords)[::-1])
    tree = STRtree(ln)
    jj, ii = np.nonzero(~np.isnan(wl_grid))
    xs = f.x0 + (ii + 0.5) * wres
    zs = f.z0 + (jj + 0.5) * wres
    for j, i, x, z in zip(jj, ii, xs, zs):
        p = Point(x, z)
        k = tree.nearest(p)
        g = ln[k]
        if g.distance(p) > 40:
            continue
        s = g.project(p)
        q0, q1 = g.interpolate(max(0, s - 3)), g.interpolate(min(g.length, s + 3))
        d = np.array([q1.x - q0.x, q1.y - q0.y])
        d = d / max(np.linalg.norm(d), 1e-6) * sp[k]
        out[j, i] = np.clip(np.round(d * 50), -127, 127)
    return out


def export(f, osm, extra, h_raw, h, wl, wl_grid, wres, bridges, shapes, rivers, out_dir, log):
    inn_line, inn_water = _inn(osm, shapes, rivers)
    hs = heroes(f, osm, h_raw)
    bs, n_lv = buildings(f, osm, inn_line, inn_water, {v[0] for v in HEROES.values()})
    cx, cz = _ll_to_world(f, *CENTER_LL)
    urban = unary_union([g for g in shapes[16] if not g.is_empty]).buffer(25).intersection(Point(cx, cz).buffer(2600))
    ls = lines(f, extra, h_raw, wl, bridges, inn_water, urban)
    fl = flow(f, osm, wl_grid, wres, wl)
    (out_dir / "flow.bin").write_bytes(fl.tobytes())
    (out_dir / "stadt.json").write_text(json.dumps({"buildings": bs, "lines": ls, "heroes": hs}, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    cnt = {k: sum(1 for x in ls if x["k"] == v) for k, v in KIND.items()}
    log(f"Stadt: {len(bs)} Gebäude ({n_lv} mit OSM-Höhe, Zonen {np.bincount([b['z'] for b in bs], minlength=4).tolist()}), Linien {cnt}, "
        f"Wahrzeichen {[x['key'] for x in hs]}, Strömung an {int((np.abs(fl).sum(axis=2) > 0).sum())} Wasserpunkten")
    return hs, ls, inn_line
