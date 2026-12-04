"""Dunkle Innsbruck-Karte für das Spiel (Taste M) und Ortsnamen (Teil von build_innsbruck.py).

Ein: Rahmen `f`, Höhen, Maske, OSM (Cache) + Zusatz-OSM (Orte, Bahn), Wahrzeichen und Brücken aus stadt.py.
Aus: raw_data/geo/map_base.webp (MAP_PX², Norden oben, deckt genau den Datenkasten) und raw_data/geo/map_labels.json.
Tuning: MAP_PX, Farben in FARBE, Hauptachsen in TIER1, Ersatz-Orte in ORTE_EXTRA.
Leistung: numpy/rasterio, ~20 s. Das Spiel lädt beides nur, wenn die Karte zum ersten Mal aufgeht.
"""
import json

import numpy as np
import rasterio
from rasterio.features import rasterize
from rasterio.transform import Affine
from scipy import ndimage
from shapely.geometry import LineString, MultiLineString
from shapely.ops import linemerge, substring

MAP_PX = 2048
FARBE = {
    "tief": (21, 24, 29), "hoch": (46, 52, 60), "wald": (20, 33, 26), "fels": (58, 58, 60), "stadt": (30, 29, 29),
    "haus": (56, 55, 60), "weg": (66, 68, 72), "haupt": (122, 116, 101), "wasser": (22, 47, 71), "bahn": (120, 120, 126),
}
TIER1 = {"Maria-Theresien-Straße", "Herzog-Friedrich-Straße", "Innrain", "Rennweg", "Museumstraße", "Salurner Straße", "Mariahilfstraße",
         "Südring", "Leopoldstraße", "Anichstraße", "Universitätsstraße", "Brennerstraße", "Innstraße", "Amraser Straße", "Höttinger Au"}
ORTE_EXTRA = [("Sillschlucht", 47.2525, 11.4025, 1), ("Bergisel", 47.2489, 11.3998, 1), ("Nordkette", 47.2935, 11.3930, 1), ("Innenstadt", 47.2650, 11.3955, 2)]
HERO_NAME = {"triumphpforte": "Triumphpforte", "annasaeule": "Annasäule", "stadtturm": "Stadtturm", "goldenes_dachl": "Goldenes Dachl",
             "dom": "Dom zu St. Jakob", "bergisel": "Bergiselschanze"}
MAIN_HW = {"motorway", "trunk", "primary", "secondary"}
MINOR_HW = {"tertiary", "unclassified", "residential", "living_street", "pedestrian"}


def _blend(img, sel, col, a):
    img[sel] = img[sel] * (1 - a) + np.array(col, np.float32) * a


def base(f, h, m, osm, extra, res, out):
    n = h.shape[0]
    tr = Affine(res, 0, f.x0, 0, res, f.z0)
    hs = ndimage.gaussian_filter(h, 1.0)
    gz, gx = np.gradient(hs, res)
    shade = np.clip(0.55 + 0.45 * (-gx * 0.7 - gz * 0.7) / np.sqrt(1 + gx * gx + gz * gz) * 2.2, 0, 1)
    rel = np.clip((h - h.min()) / max(1.0, float(h.max() - h.min())), 0, 1)
    lo, hi = np.array(FARBE["tief"], np.float32), np.array(FARBE["hoch"], np.float32)
    img = (lo + (hi - lo) * (rel[..., None] * 0.6 + 0.4 * shade[..., None])) * (0.65 + 0.5 * shade[..., None])
    for bit, key, a in ((16, "stadt", 0.35), (1, "wald", 0.6), (8, "fels", 0.4), (32, "haus", 0.9)):
        _blend(img, (m & bit) > 0, FARBE[key], a)
    # Höhenlinien: alle 50 m dünn, alle 250 m kräftiger
    for step, a in ((50.0, 0.10), (250.0, 0.22)):
        b = np.floor(hs / step)
        edge = (b != np.roll(b, 1, 0)) | (b != np.roll(b, 1, 1))
        img[edge] = img[edge] * (1 + a) + 6 * a
    # Straßen nach Klasse (Hauptstraßen breiter und heller), dann Wasser, Brücken obenauf, Bahn gestrichelt
    minor, main = [], []
    for g, t, _ in osm.geoms(lambda t: t.get("highway") in MAIN_HW | MINOR_HW | {"service", "track", "footway", "path", "cycleway", "steps"}):
        if not isinstance(g, LineString) or t.get("tunnel") not in (None, "no"):
            continue
        hw = t["highway"]
        (main if hw in MAIN_HW or t.get("name") in TIER1 else minor).append(g.buffer({"footway": 0.9, "path": 0.7, "steps": 0.9, "track": 1.2, "service": 1.5}.get(hw, 3.2 if hw in MINOR_HW else 5.0)))
    ras = lambda gs: rasterize(((g, 1) for g in gs if not g.is_empty), out_shape=(n, n), transform=tr, fill=0, dtype="uint8") > 0 if gs else np.zeros((n, n), bool)
    _blend(img, ras(minor), FARBE["weg"], 0.85)
    _blend(img, (m & 2) > 0, FARBE["wasser"], 0.95)
    _blend(img, ras(main) | ((m & 64) > 0), FARBE["haupt"], 0.9)
    dashes = []
    for e in extra.get("elements", []):
        t = e.get("tags", {})
        if e["type"] == "way" and t.get("railway") in ("rail", "light_rail", "narrow_gauge", "funicular") and "geometry" in e and t.get("tunnel") in (None, "no"):
            x, z = f.world([g["lon"] for g in e["geometry"]], [g["lat"] for g in e["geometry"]])
            ln = LineString(list(zip(x, z)))
            for s in np.arange(0, ln.length, 14.0):
                dashes.append(substring(ln, s, min(ln.length, s + 8.0)).buffer(1.6))
    _blend(img, ras(dashes), FARBE["bahn"], 0.9)
    img = ndimage.zoom(img, (MAP_PX / n, MAP_PX / n, 1), order=1)
    a = np.clip(img, 0, 255).astype(np.uint8).transpose(2, 0, 1)
    with rasterio.open(out, "w", driver="WEBP", width=MAP_PX, height=MAP_PX, count=3, dtype="uint8", QUALITY=88) as dst:
        dst.write(a)


def labels(f, osm, extra, heroes, lines_, inn_line, out):
    def inside(x, z):
        return f.x0 <= x <= f.x0 + f.size and f.z0 <= z <= f.z0 + f.size

    districts, seen = [], set()
    for e in extra.get("elements", []):
        t = e.get("tags", {})
        if e["type"] == "node" and t.get("place") in ("suburb", "quarter", "neighbourhood", "village", "hamlet") and t.get("name"):
            x, z = f.world(e["lon"], e["lat"])
            if inside(x, z) and t["name"] not in seen:
                seen.add(t["name"])
                districts.append({"name": t["name"], "x": round(float(x), 1), "z": round(float(z), 1), "tier": 1 if t["place"] in ("suburb", "village") else 2})
    for name, lat, lon, tier in ORTE_EXTRA:
        x, z = f.world(lon, lat)
        if name not in seen and inside(x, z):
            districts.append({"name": name, "x": round(float(x), 1), "z": round(float(z), 1), "tier": tier})
    byname = {}
    for g, t, _ in osm.geoms(lambda t: t.get("name") and t.get("highway") in MAIN_HW | MINOR_HW):
        if isinstance(g, LineString) and t.get("tunnel") in (None, "no"):
            byname.setdefault(t["name"], ([], set()))[0].append(g)
            byname[t["name"]][1].add(t["highway"])
    streets = []
    for name, (gs, kinds) in byname.items():
        merged = linemerge(gs)
        parts = merged.geoms if isinstance(merged, MultiLineString) else [merged]
        tier = 1 if name in TIER1 or kinds & MAIN_HW else 2
        for p in parts:
            if p.length < 40:
                continue
            s = p.simplify(3.0)
            pts = [[round(x, 1), round(z, 1)] for x, z in s.coords if inside(x, z)]
            if len(pts) >= 2:
                streets.append({"name": name, "tier": tier, "pts": pts})
    places = [{"name": HERO_NAME.get(h["key"], h["name"]), "kind": "wahrzeichen", "x": h["x"], "z": h["z"]} for h in heroes]
    for ln in lines_:
        name = ln.get("n", "")
        if ln["k"] in (2, 3, 4) and ("brücke" in name.lower() or ln["k"] == 2) and name and not any(p["name"] == name for p in places):
            mid = LineString(ln["p"]).interpolate(0.5, normalized=True)
            places.append({"name": name, "kind": "bruecke", "x": round(mid.x, 1), "z": round(mid.y, 1)})
    rivers = []
    if inn_line is not None:
        rivers.append({"name": "Inn", "pts": [[round(p.x, 1), round(p.y, 1)] for p in (inn_line.interpolate(d) for d in np.arange(0, inn_line.length, 150.0)) if inside(p.x, p.y)]})
    meta = {"x0": f.x0, "z0": f.z0, "size": f.size, "img": "map_base.webp", "px": MAP_PX}
    out.write_text(json.dumps({**meta, "districts": districts, "streets": streets, "places": places, "rivers": rivers}, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    return len(districts), len(streets), len(places)
