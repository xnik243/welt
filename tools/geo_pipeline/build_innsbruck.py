#!/usr/bin/env python3
"""Innsbruck: echte Höhen- und Kartendaten → Rohdateien für welt-pack (Anleitung: README.md).

Ablauf: Höhenmodell (Land Tirol, WCS) und OpenStreetMap (Overpass) laden und zwischenspeichern,
Maske rastern, Flussbetten eingraben, Wasserhöhe ableiten, Startpunkt wählen, prüfen, Vorschau zeichnen.
Das Spiel selbst fragt nie einen dieser Dienste ab, es liest nur die gebackenen Dateien.
"""
import argparse
import datetime
import hashlib
import json
import math
import sys
import time
from pathlib import Path

import numpy as np
import rasterio
import requests
from pyproj import Transformer
from rasterio.features import rasterize
from rasterio.transform import Affine
from scipy import ndimage
from shapely.geometry import LineString, MultiPolygon, Point, Polygon
from shapely.ops import polygonize, unary_union

ROOT = Path(__file__).resolve().parents[2]
RAW = ROOT / "raw_data"
OUT = RAW / "geo"

ORIGIN_LATLON = (47.2686, 11.3933)  # Inn bei der Innbrücke, wird auf 32 m gerundet
FRAME_M = 16384.0  # Weltrahmen (512 Chunks), Ursprung in der Mitte; spätere Erweiterungen verschieben nichts
RES = 2.0  # Meter je Höhenpunkt
Y0_M = 520.0  # Seehöhe von Welt-y 0
Y_SPAN = 2048.0  # u16 deckt Welt-y 0..2048 ab (ca. 3 cm Schritte)
WATER_RES = 8.0  # Meter je Wasserhöhen-Punkt

WCS = "https://gis.tirol.gv.at/arcgis/services/Service_Public/terrain/MapServer/WCSServer"
COVERAGE = "Gelaendemodell_50cm_M28"
OVERPASS = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
]
UA = {"User-Agent": "welt-geo-pipeline/1.0 (offline data preparation)"}

# Bits in terrain_mask.bin
WALD, WASSER, WEG, FELS, STADT, GEBAEUDE, BRUECKE = 1, 2, 4, 8, 16, 32, 64

ROAD_W = {  # volle Breite in m
    "motorway": 12, "trunk": 10, "primary": 9, "secondary": 8, "tertiary": 7, "unclassified": 5,
    "residential": 5, "living_street": 5, "pedestrian": 6, "service": 3.5, "track": 3,
    "footway": 2, "path": 1.6, "cycleway": 2, "bridleway": 2, "steps": 2,
}
WATER_W = {"river": 20, "canal": 4, "stream": 3, "ditch": 1.6, "drain": 1.6}


def log(*a):
    print(*a, flush=True)


def fetch(url, *, params=None, data=None, timeout=300, tries=4, ok=lambda r: True):
    """GET/POST mit Zeitlimit und Wiederholung (Backoff 10, 20, 40 s); Rückgabe Response oder None."""
    for k in range(tries):
        try:
            r = requests.post(url, data=data, headers=UA, timeout=timeout) if data else requests.get(url, params=params, headers=UA, timeout=timeout)
            if r.status_code == 200 and ok(r):
                return r
            log(f"  {url}: HTTP {r.status_code}, {len(r.content)} B, Versuch {k + 1}/{tries}")
        except requests.RequestException as e:
            log(f"  {url}: {type(e).__name__}, Versuch {k + 1}/{tries}")
        time.sleep(10 * 2**k)
    return None


class Frame:
    """Landeskoordinaten EPSG:31254 (E, N) ↔ Welt (x nach Osten, z nach Süden, y nach oben)."""

    def __init__(self, size_m):
        self.to_gk = Transformer.from_crs(4326, 31254, always_xy=True)
        self.to_ll = Transformer.from_crs(31254, 4326, always_xy=True)
        e, n = self.to_gk.transform(ORIGIN_LATLON[1], ORIGIN_LATLON[0])
        self.e0, self.n0 = round(e / 32) * 32, round(n / 32) * 32  # Welt-Mitte
        self.fe, self.fn = self.e0 - FRAME_M / 2, self.n0 + FRAME_M / 2  # Welt (0, 0) = Nordwest-Ecke des Rahmens
        self.size = size_m
        self.x0 = self.z0 = FRAME_M / 2 - size_m / 2  # Datenausschnitt in Welt-Metern
        self.n = int(size_m / RES)

    def world(self, lon, lat):
        e, n = self.to_gk.transform(np.asarray(lon), np.asarray(lat))
        return e - self.fe, self.fn - n

    def latlon(self, x, z):
        lon, lat = self.to_ll.transform(self.fe + x, self.fn - z)
        return lat, lon

    def cell(self, x, z):
        return (x - self.x0) / RES - 0.5, (z - self.z0) / RES - 0.5


# ---------- Höhenmodell ----------

def load_dgm(f, tiles=2):
    n, t = f.n, f.n // tiles
    h = np.full((n, n), np.nan, np.float32)
    for tj in range(tiles):
        for ti in range(tiles):
            path = RAW / f"dgm_{int(f.size)}_{ti}_{tj}.tif"
            e_min = f.e0 - f.size / 2 + ti * f.size / tiles
            n_max = f.n0 + f.size / 2 - tj * f.size / tiles
            box = (e_min, n_max - f.size / tiles, e_min + f.size / tiles, n_max)
            if not path.exists():
                log(f"Höhen: lade Kachel {ti},{tj} ({t}×{t} Punkte)")
                p = dict(SERVICE="WCS", VERSION="1.0.0", REQUEST="GetCoverage", COVERAGE=COVERAGE, CRS="EPSG:31254",
                         RESPONSE_CRS="EPSG:31254", BBOX=",".join(f"{v:.1f}" for v in box), WIDTH=t, HEIGHT=t,
                         FORMAT="GeoTIFF", INTERPOLATION="bilinear")
                r = fetch(WCS, params=p, timeout=240, ok=lambda r: r.content[:2] in (b"II", b"MM"))
                if r is None:
                    sys.exit("Höhenmodell nicht ladbar (WCS). Rückfall: DGM-GeoTIFF nach raw_data/ legen, siehe README.")
                path.write_bytes(r.content)
            with rasterio.open(path) as src:
                a = src.read(1).astype(np.float32)
                tr = src.transform
                if a.shape != (t, t) or abs(tr.a - RES) > 1e-3 or abs(tr.e + RES) > 1e-3 or abs(tr.c - box[0]) > 0.6 or abs(tr.f - box[3]) > 0.6:
                    sys.exit(f"Kachel {path.name}: unerwartete Lage {a.shape} {tr}")
                if src.nodata is not None:
                    a[a == src.nodata] = np.nan
            a[(a < 100) | (a > 5000)] = np.nan
            h[tj * t:(tj + 1) * t, ti * t:(ti + 1) * t] = a
    bad = np.isnan(h)
    if bad.any():
        log(f"Höhen: {bad.sum()} Lücken, fülle mit Nachbarwerten")
        idx = ndimage.distance_transform_edt(bad, return_distances=False, return_indices=True)
        h = h[tuple(idx)]
    return h, int(bad.sum())


# ---------- OpenStreetMap ----------

def load_osm(f):
    path = RAW / f"osm_innsbruck_{int(f.size)}.json"
    if path.exists():
        return json.loads(path.read_text(encoding="utf-8"))
    m = 300
    lat_a, lon_a = f.latlon(f.x0 - m, f.z0 + f.size + m)  # Südwest
    lat_b, lon_b = f.latlon(f.x0 + f.size + m, f.z0 - m)  # Nordost
    bb = f"{min(lat_a, lat_b):.5f},{min(lon_a, lon_b):.5f},{max(lat_a, lat_b):.5f},{max(lon_a, lon_b):.5f}"
    q = f"""[out:json][timeout:240][maxsize:536870912];
(
  way["natural"~"^(wood|water|scree|bare_rock|cliff|shingle)$"]({bb});
  relation["natural"~"^(wood|water|scree|bare_rock)$"]({bb});
  way["landuse"~"^(forest|residential|commercial|retail|industrial|construction|railway)$"]({bb});
  relation["landuse"~"^(forest|residential|commercial|retail|industrial)$"]({bb});
  way["waterway"~"^(river|stream|canal|ditch|drain|riverbank)$"]({bb});
  way["highway"]({bb});
  way["building"]({bb});
  relation["building"]({bb});
  nwr["historic"]({bb});
  nwr["tourism"="attraction"]({bb});
  nwr["amenity"="place_of_worship"]({bb});
  nwr["man_made"~"^(tower|bridge)$"]({bb});
);
out body geom;"""

    def good(r):
        try:
            j = r.json()
        except ValueError:
            return False
        return "remark" not in j and len(j.get("elements", [])) > 1000

    for url in OVERPASS:
        log(f"OSM: frage {url} ab (Box {bb})")
        r = fetch(url, data={"data": q}, timeout=330, tries=2, ok=good)
        if r is not None:
            path.write_bytes(r.content)
            return r.json()
    sys.exit("OpenStreetMap nicht ladbar (alle Overpass-Server). Später erneut starten, der Rest ist zwischengespeichert.")


class Osm:
    def __init__(self, f, data):
        self.f = f
        self.el = data["elements"]

    def pts(self, geom):
        lon = [g["lon"] for g in geom if g]
        lat = [g["lat"] for g in geom if g]
        x, z = self.f.world(lon, lat)
        return list(zip(np.round(x, 2), np.round(z, 2)))

    def geoms(self, want):
        """(Geometrie, Tags, Element) für alle Elemente, die want(tags) erfüllen; Flächen als Polygon, sonst Linie/Punkt."""
        for e in self.el:
            t = e.get("tags", {})
            if not want(t):
                continue
            if e["type"] == "node":
                yield Point(self.f.world(e["lon"], e["lat"])), t, e
            elif e["type"] == "way" and "geometry" in e:
                p = self.pts(e["geometry"])
                if len(p) < 2:
                    continue
                closed = len(p) >= 4 and p[0] == p[-1]
                area = closed and t.get("area") != "no" and not ("highway" in t and t.get("area") != "yes") and "waterway" not in t or t.get("waterway") == "riverbank"
                if area and closed:
                    g = Polygon(p)
                    yield (g if g.is_valid else g.buffer(0)), t, e
                else:
                    yield LineString(p), t, e
            elif e["type"] == "relation" and "members" in e:
                outer, inner = [], []
                for m in e["members"]:
                    if m.get("type") == "way" and "geometry" in m:
                        p = self.pts(m["geometry"])
                        if len(p) >= 2:
                            (inner if m.get("role") == "inner" else outer).append(LineString(p))
                if not outer:
                    continue
                o = unary_union(list(polygonize(unary_union(outer))))
                if inner:
                    o = o.difference(unary_union(list(polygonize(unary_union(inner)))))
                if not o.is_empty:
                    yield o, t, e


def is_tunnel(t):
    return t.get("tunnel") not in (None, "no") or t.get("location") == "underground" or t.get("layer", "0").lstrip("-").isdigit() and int(t.get("layer", "0")) < 0


def width(t, default):
    try:
        return max(0.8, float(t.get("width", "").replace("m", "").strip()))
    except ValueError:
        return default


def build_mask(f, osm):
    shapes = {b: [] for b in (WALD, WASSER, WEG, FELS, STADT, GEBAEUDE, BRUECKE)}
    rivers, bridges = {}, []
    for g, t, e in osm.geoms(lambda t: bool(t)):
        poly = isinstance(g, (Polygon, MultiPolygon))
        if t.get("landuse") == "forest" or t.get("natural") == "wood":
            if poly:
                shapes[WALD].append(g)
        if (t.get("natural") == "water" or t.get("waterway") == "riverbank") and poly:
            shapes[WASSER].append(g)
        w = t.get("waterway")
        # Flüsse nie als Tunnel werten: der Inn ist in OSM (Weg 244601007, Stand 12/2026) fälschlich als tunnel=culvert eingetragen
        if w in WATER_W and isinstance(g, LineString) and (w == "river" or not is_tunnel(t)):
            shapes[WASSER].append(g.buffer(width(t, WATER_W[w]) / 2, cap_style="flat"))
            if w == "river" and t.get("name") in ("Inn", "Sill"):
                rivers.setdefault(t["name"], []).append(g)
        hw = t.get("highway")
        if hw in ROAD_W and not is_tunnel(t):
            bw = width(t, ROAD_W[hw])
            if t.get("bridge") not in (None, "no"):
                if isinstance(g, LineString):
                    shapes[BRUECKE].append(g.buffer(bw / 2 + 0.5, cap_style="flat"))
                    bridges.append((g, t, bw))
            else:
                shapes[WEG].append(g if poly else g.buffer(bw / 2, cap_style="flat"))
        if t.get("natural") in ("scree", "bare_rock", "shingle") and poly:
            shapes[FELS].append(g)
        if t.get("natural") == "cliff" and isinstance(g, LineString):
            shapes[FELS].append(g.buffer(3))
        if t.get("landuse") in ("residential", "commercial", "retail", "industrial", "construction", "railway") and poly:
            shapes[STADT].append(g)
        if "building" in t and poly and not is_tunnel(t):
            shapes[GEBAEUDE].append(g)
            shapes[STADT].append(g.buffer(6))
    tr = Affine(RES, 0, f.x0, 0, RES, f.z0)
    m = np.zeros((f.n, f.n), np.uint8)
    for bit, gs in shapes.items():
        gs = [g for g in gs if not g.is_empty]
        if gs:
            m |= (rasterize(((g, 1) for g in gs), out_shape=m.shape, transform=tr, fill=0, dtype="uint8") * bit).astype(np.uint8)
        log(f"Maske: Bit {bit:3d}: {len(gs):6d} Formen, {np.count_nonzero(m & bit) * RES * RES / 1e6:6.2f} km²")
    # Weg, Gebäude, Wald nicht im Wasser
    w = (m & WASSER) > 0
    m[w] &= ~np.uint8(WEG | GEBAEUDE | WALD)
    return m, {k: unary_union(v) for k, v in rivers.items()}, bridges, shapes


# ---------- Flüsse: Wasserhöhe und Bett ----------

def rivers_and_beds(h, m):
    water = (m & WASSER) > 0
    d_in = ndimage.distance_transform_edt(water) * RES  # Abstand zum Ufer, innen
    wgt = water * (0.2 + np.clip(d_in / 4.0, 0, 1))
    s = 15.0 / RES
    num = ndimage.gaussian_filter((h * wgt).astype(np.float64), s)
    den = ndimage.gaussian_filter(wgt.astype(np.float64), s)
    wl = np.where(den > 1e-4, num / np.maximum(den, 1e-9), np.nan).astype(np.float32)
    wl = np.where(water, np.minimum(wl, h + 0.3), np.nan)  # Wasser nie höher als das Gelände dort (+ Toleranz)
    depth = np.minimum(3.0, 0.4 + 0.15 * d_in)
    carved = np.where(water, np.minimum(h, wl - depth), h).astype(np.float32)
    return carved, wl, d_in


def water_grid(f, wl):
    k = int(WATER_RES / RES)
    n = f.n // k
    blk = wl.reshape(n, k, n, k)
    has = ~np.isnan(blk)
    cnt = has.sum(axis=(1, 3))
    tot = np.where(has, blk, 0).sum(axis=(1, 3))
    g = np.where(cnt > 0, tot / np.maximum(cnt, 1), np.nan)
    # bis 3 Punkte (24 m) über das Ufer hinaus fortsetzen, damit Wasserflächen bis ans Ufer reichen
    miss = np.isnan(g)
    dist, idx = ndimage.distance_transform_edt(miss, return_indices=True)
    g = np.where(miss & (dist <= 3), g[tuple(idx)], g)
    return g.astype(np.float32)


# ---------- Startpunkt, Orte ----------

def slope_of(h):
    gz, gx = np.gradient(ndimage.uniform_filter(h, 3), RES)
    return np.hypot(gx, gz)


def pick_start(f, h, m):
    water = (m & WASSER) > 0
    d_w = ndimage.distance_transform_edt(~water) * RES
    sl = ndimage.maximum_filter(slope_of(h), size=int(12 / RES))
    blocked = ndimage.maximum_filter((m & (WEG | GEBAEUDE | BRUECKE | WASSER)) > 0, size=int(16 / RES))
    urban = ndimage.maximum_filter((m & STADT) > 0, size=int(30 / RES))
    forest = (m & WALD) > 0
    yy, xx = np.mgrid[0:f.n, 0:f.n]
    cx = (xx + 0.5) * RES + f.x0 - FRAME_M / 2
    cz = (yy + 0.5) * RES + f.z0 - FRAME_M / 2
    r = np.hypot(cx, cz)
    cost = np.abs(d_w - 80) / 80 + 2.0 * urban + 0.8 * forest + r / 2000 + sl * 20
    cost[(sl > 0.08) | blocked | (d_w < 35) | (d_w > 160) | (r > 2200)] = np.inf
    j, i = np.unravel_index(np.argmin(cost), cost.shape)
    if not np.isfinite(cost[j, i]):
        return None
    x, z = f.x0 + (i + 0.5) * RES, f.z0 + (j + 0.5) * RES
    return [round(float(x), 1), round(float(h[j, i] - Y0_M), 2), round(float(z), 1)], float(d_w[j, i]), float(sl[j, i]), bool(urban[j, i])


def sample(f, a, x, z, order=1):
    u, v = f.cell(np.asarray(x, np.float64), np.asarray(z, np.float64))
    return ndimage.map_coordinates(a, [np.atleast_1d(v), np.atleast_1d(u)], order=order, mode="nearest")


def pois(f, osm, h, bridges, shapes, start, rivers, wl_grid):
    def rnd(p):
        return [[round(float(x), 1), round(float(z), 1)] for x, z in p]

    def inside(g):
        b = g.bounds
        return b[2] > f.x0 and b[0] < f.x0 + f.size and b[3] > f.z0 and b[1] < f.z0 + f.size

    out = {"start": start, "bridges": [], "landmarks": [], "buildings": [], "rivers": []}
    for g, t, bw in bridges:
        if inside(g):
            out["bridges"].append({"name": t.get("name", ""), "highway": t.get("highway"), "width": bw, "pts": rnd(g.coords)})
    for g, t, e in osm.geoms(lambda t: "historic" in t or t.get("tourism") == "attraction" or t.get("amenity") == "place_of_worship" or t.get("man_made") == "tower"):
        if not inside(g) or not t.get("name") and "historic" not in t:
            continue
        c = g.representative_point() if not isinstance(g, Point) else g
        kind = t.get("historic") or t.get("tourism") or t.get("amenity") or t.get("man_made")
        outline = rnd(g.exterior.coords) if isinstance(g, Polygon) else None
        out["landmarks"].append({"name": t.get("name", ""), "kind": kind, "x": round(c.x, 1), "z": round(c.y, 1),
                                 "y": round(float(sample(f, h, c.x, c.y)[0]) - Y0_M, 1), "outline": outline})
    for g in shapes[GEBAEUDE]:
        for p in (g.geoms if isinstance(g, MultiPolygon) else [g]):
            if p.area < 30 or not inside(p):
                continue
            s = p.simplify(0.5)
            if isinstance(s, Polygon) and not s.is_empty:
                out["buildings"].append(rnd(s.exterior.coords)[:-1])
    for name, g in rivers.items():
        lines = g.geoms if hasattr(g, "geoms") else [g]
        for ln in lines:
            p = [ln.interpolate(d) for d in np.arange(0, ln.length, 25.0)]
            ok = [q for q in p if f.x0 < q.x < f.x0 + f.size and f.z0 < q.y < f.z0 + f.size]
            if len(ok) >= 2:
                out["rivers"].append({"name": name, "pts": rnd([(q.x, q.y) for q in ok])})
    return out


# ---------- Prüfungen ----------

KNOWN = [  # Name, Breite, Länge, erwartete Seehöhe, Toleranz, Auswertung im Umkreis (m)
    ("Inn bei der Innbrücke (tiefster Punkt im Umkreis 80 m)", 47.2686, 11.3933, 568, 15, "min", 80),
    ("Hungerburg (Punkt)", 47.2866, 11.3962, 860, 60, "punkt", 0),
    ("Bergisel-Gipfel (höchster Punkt im Umkreis 300 m)", 47.2489, 11.3998, 746, 40, "max", 300),
]


def checks(f, h_raw, h, m, wl, wl_grid, rivers, start, holes):
    res = []

    def ok(name, cond, detail):
        res.append({"name": name, "ok": bool(cond), "detail": detail})
        log(f"  [{'OK ' if cond else 'FEHLER'}] {name}: {detail}")

    ok("keine NaN/NoData", np.isfinite(h).all() and holes < h.size * 0.001, f"{holes} Lücken gefüllt, alle Werte endlich: {np.isfinite(h).all()}")
    lo, hi = float(h.min()), float(h.max())
    ok("Höhenbereich realistisch", 540 < lo < 600 and 900 < hi < 2600 and hi - Y0_M < Y_SPAN, f"min {lo:.1f} m, max {hi:.1f} m")
    for name, lat, lon, exp, tol, how, rad in KNOWN:
        x, z = f.world(lon, lat)
        if how == "punkt":
            v = float(sample(f, h_raw, x, z)[0])
        else:
            gx, gz = np.meshgrid(np.arange(-rad, rad + 1, RES), np.arange(-rad, rad + 1, RES))
            inn = gx * gx + gz * gz <= rad * rad
            vals = sample(f, h_raw, x + gx[inn], z + gz[inn])
            v = float(vals.min() if how == "min" else vals.max())
        ok(f"Lage {name}", abs(v - exp) <= tol, f"Welt ({x:.0f}, {z:.0f}): {v:.0f} m, erwartet {exp}±{tol}")
    band = f.n // 5
    north, south = float(h_raw[:band].mean()), float(h_raw[-band:].mean())
    ok("Nord oben (Nordkette höher als Süden)", north > south + 100, f"Nordrand Ø {north:.0f} m, Südrand Ø {south:.0f} m")
    for name, axis, sign, desc in (("Inn", 0, -1, "fällt nach Osten"), ("Sill", 1, 1, "fällt nach Norden")):
        g = rivers.get(name)
        if g is None:
            ok(f"Fluss {name} vorhanden", False, "nicht in OSM-Daten")
            continue
        lines = g.geoms if hasattr(g, "geoms") else [g]
        pts = [ln.interpolate(d) for ln in lines for d in np.arange(0, ln.length, 20.0)]
        pts = [p for p in pts if f.x0 + 50 < p.x < f.x0 + f.size - 50 and f.z0 + 50 < p.y < f.z0 + f.size - 50]
        xs, zs = np.array([p.x for p in pts]), np.array([p.y for p in pts])
        lvl = sample(f, np.nan_to_num(wl, nan=0.0), xs, zs, order=0)
        good = lvl > 100
        coord = (xs if axis == 0 else zs)[good]
        if good.sum() < 20:
            ok(f"Gefälle {name}", False, f"nur {good.sum()} Punkte mit Wasser")
            continue
        k = np.polyfit(coord, lvl[good], 1)[0]
        span = coord.max() - coord.min()
        ok(f"Gefälle {name} ({desc})", sign * k > 0 if axis == 1 else k < 0, f"{k * 1000:+.2f} m/km über {span:.0f} m, Wasser {lvl[good].max():.1f} → {lvl[good].min():.1f} m")
        dm = sample(f, h_raw, xs, zs)
        side = np.concatenate([sample(f, h_raw, xs + dx, zs + dz) for dx, dz in ((150, 0), (-150, 0), (0, 150), (0, -150))])
        gx, gz = np.meshgrid(np.arange(-24, 25, RES), np.arange(-24, 25, RES))
        near = np.array([sample(f, h_raw, x + gx.ravel(), z + gz.ravel()).min() for x, z in zip(xs[::5], zs[::5])])
        above = float(np.median(dm[::5] - near))
        ok(f"OSM-{name} liegt im Tal des Höhenmodells", np.median(side) - np.median(dm) > 1.0 and above < 1.5,
           f"Linie Median {np.median(dm):.1f} m, 150 m daneben {np.median(side):.1f} m, Linie über tiefstem Punkt im Umkreis 24 m: {above:.2f} m")
    if start is None:
        ok("Startpunkt", False, "kein trockener, flacher Platz gefunden")
    else:
        p, dw, sl, urb = start
        ok("Startpunkt trocken und flach", dw >= 35 and sl < 0.08, f"Welt {p}, Seehöhe {p[1] + Y0_M:.1f} m, {dw:.0f} m zum Wasser, Neigung {sl:.3f}, Stadtnähe {urb}")
    return res


# ---------- Vorschau ----------

def preview(f, h, m, start, path, small):
    gz, gx = np.gradient(h, RES)
    sh = np.clip(0.55 + 0.45 * (-gx * 0.7 + gz * 0.7) / np.sqrt(1 + gx * gx + gz * gz) * 3, 0, 1)
    rel = (h - h.min()) / max(1e-3, float(h.max() - h.min()))
    base = (sh * (0.55 + 0.45 * rel) * 235)[..., None].repeat(3, axis=2)
    img = base.astype(np.float32)
    for bit, col, a in ((STADT, (150, 70, 60), 0.25), (WALD, (30, 85, 40), 0.5), (FELS, (190, 170, 130), 0.45),
                        (WEG, (215, 215, 205), 0.65), (GEBAEUDE, (125, 40, 40), 0.7), (WASSER, (40, 95, 185), 0.85), (BRUECKE, (240, 200, 50), 1.0)):
        sel = (m & bit) > 0
        img[sel] = img[sel] * (1 - a) + np.array(col, np.float32) * a
    if start:
        i, j = int((start[0][0] - f.x0) / RES), int((start[0][2] - f.z0) / RES)
        img[max(0, j - 12):j + 12, max(0, i - 12):i + 12] = (255, 30, 30)
    # Nordpfeil oben in der Mitte (Bild: Norden oben, Osten rechts)
    c = f.n // 2
    for r in range(60):
        img[10 + r, c - r // 3:c + r // 3 + 1] = (255, 255, 255)
    img = img.clip(0, 255).astype(np.uint8)
    for p, a in ((path, img), (small, img.reshape(f.n // 2, 2, f.n // 2, 2, 3).mean(axis=(1, 3)).astype(np.uint8))):
        p.parent.mkdir(parents=True, exist_ok=True)
        with rasterio.open(p, "w", driver="PNG", width=a.shape[1], height=a.shape[0], count=3, dtype="uint8") as dst:
            dst.write(a.transpose(2, 0, 1))


# ---------- Hauptprogramm ----------

def enc(a, none_zero=False):
    v = np.round(np.clip((a - Y0_M) / Y_SPAN, 0, 1) * 65535)
    if none_zero:
        v = np.where(np.isnan(a), 0, np.maximum(v, 1))
    return v.astype("<u2")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--size-m", type=float, default=6144, help="Kantenlänge des Ausschnitts in m (Vielfaches von 128)")
    args = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    if args.size_m % 128:
        sys.exit("--size-m muss ein Vielfaches von 128 sein")
    f = Frame(args.size_m)
    lat0, lon0 = f.latlon(FRAME_M / 2, FRAME_M / 2)
    log(f"Ursprung EPSG:31254 E {f.e0:.0f} N {f.n0:.0f} ({lat0:.5f} N, {lon0:.5f} O), Ausschnitt {args.size_m:.0f} m, {f.n}² Punkte")
    RAW.mkdir(exist_ok=True)
    OUT.mkdir(exist_ok=True)

    h_raw, holes = load_dgm(f)
    osm = Osm(f, load_osm(f))
    log(f"OSM: {len(osm.el)} Elemente")
    m, rivers, bridges, shapes = build_mask(f, osm)
    h, wl, _ = rivers_and_beds(h_raw, m)
    wg = water_grid(f, wl)
    start = pick_start(f, h, m)

    log("Prüfungen:")
    res = checks(f, h_raw, h, m, wl, wg, rivers, start, holes)
    all_ok = all(r["ok"] for r in res)

    (OUT / "terrain_height.bin").write_bytes(enc(h).tobytes())
    (OUT / "terrain_mask.bin").write_bytes(m.tobytes())
    (OUT / "water.bin").write_bytes(enc(wg, none_zero=True).tobytes())
    p = pois(f, osm, h, bridges, shapes, start[0] if start else None, rivers, wg)
    (OUT / "world_pois.json").write_text(json.dumps(p, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    # Schritt 4/5: Stadt (Ruinen, Bauwerke, Strömung), Karte, Fernsicht – Module neben dieser Datei
    import fern
    import karte
    import stadt
    extra = stadt.load_extra(f, RAW, fetch, log, OVERPASS)
    heroes, lines_, inn_line = stadt.export(f, osm, extra, h_raw, h, wl, wg, WATER_RES, bridges, shapes, rivers, OUT, log)
    karte.base(f, h, m, osm, extra, RES, OUT / "map_base.webp")
    log("Karte: %d Orte, %d Straßenzüge, %d Wahrzeichen/Brücken" % karte.labels(f, osm, extra, heroes, lines_, inn_line, OUT / "map_labels.json"))
    far = fern.far_dgm(f, RAW, fetch, log, WCS, FRAME_M, Y0_M, Y_SPAN)
    if far is not None:
        (OUT / "far_height.bin").write_bytes(far[0].tobytes())
    meta = {
        "name": "Innsbruck", "crs": "EPSG:31254", "origin_latlon": ORIGIN_LATLON, "origin_gk": [f.e0, f.n0],
        "world_to_gk": "E = frame_gk[0] + x, N = frame_gk[1] - z (x nach Osten, z nach Süden, y nach oben)",
        "frame_gk": [f.fe, f.fn], "frame_m": FRAME_M, "data_x0": f.x0, "data_z0": f.z0, "size_m": f.size, "res_m": RES, "grid": f.n,
        "sample_at": "Punkt (i, j) liegt bei x = data_x0 + (i + 0.5) * res_m, z = data_z0 + (j + 0.5) * res_m; Reihen von Nord nach Süd",
        "y0_m": Y0_M, "y_span_m": Y_SPAN, "height_encoding": "u16 LE, Welt-y = v / 65535 * y_span_m",
        "water_res_m": WATER_RES, "water_grid": f.n // int(WATER_RES / RES), "water_encoding": "u16 LE wie Höhe, 0 = kein Wasser",
        "mask_bits": {"0": "Wald", "1": "Wasser/Flussbett", "2": "Weg/Straße", "3": "Fels/Geröll", "4": "Stadt/Ruinen-Zone", "5": "Gebäude-Grundriss", "6": "Brücke", "7": "frei"},
        "start": start[0] if start else None,
        "flow_encoding": "i8 × 2 je Wasserpunkt (x, z), m/s × 50, Teiche 0",
        "far_grid": fern.FAR_N if far is not None else 0, "far_res_m": far[1] if far is not None else 0.0,
        "far_sample_at": "Punkt (i, j) bei Welt x = (i + 0.5) * far_res_m, z = (j + 0.5) * far_res_m (ganzer Weltrahmen)",
        "sources": [
            {"what": "Höhen", "from": f"Land Tirol, WCS {COVERAGE}", "license": "CC BY 4.0", "credit": "Datenquelle: Land Tirol – data.tirol.gv.at"},
            {"what": "Karten", "from": "OpenStreetMap über Overpass", "license": "ODbL 1.0", "credit": "© OpenStreetMap contributors"},
            {"what": "Fernsicht", "from": f"Land Tirol, WCS {fern.COVERAGE}", "license": "CC BY 4.0", "credit": "Datenquelle: Land Tirol – data.tirol.gv.at"},
        ],
        "checks": res, "generated": datetime.datetime.now().isoformat(timespec="seconds"),
        "sha256": {n: hashlib.sha256((OUT / n).read_bytes()).hexdigest() for n in ("terrain_height.bin", "terrain_mask.bin", "water.bin", "world_pois.json", "flow.bin", "stadt.json") + (("far_height.bin",) if far is not None else ())},
    }
    (OUT / "world_meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=1), encoding="utf-8")
    preview(f, h, m, start, OUT / "preview_innsbruck.png", ROOT / "abnahme" / "innsbruck" / "preview_innsbruck.png")
    log(f"Fertig: {OUT}, Brücken {len(p['bridges'])}, Wahrzeichen {len(p['landmarks'])}, Gebäude {len(p['buildings'])}")
    log("ALLE PRÜFUNGEN GRÜN" if all_ok else "PRÜFUNGEN MIT FEHLERN, siehe oben")
    sys.exit(0 if all_ok else 2)


if __name__ == "__main__":
    main()
