"""Grobes Höhenmodell für die Fernsicht (Teil von build_innsbruck.py).

Ein: Rahmen `f` (16 384 m Weltrahmen um Innsbruck). Aus: raw_data/geo/far_height.bin (FAR_N² u16 LE wie die Höhe, Zeilen Nord → Süd,
Punkt (i, j) bei Welt x = (i + 0,5) · FAR_RES, z = (j + 0,5) · FAR_RES). Damit sieht man aus dem Tal die echte Nordkette (über 2300 m),
auch jenseits des 6-km-Datenkastens. Quelle: Land Tirol, DGM 5 m (CC BY 4.0), einmal geladen und in raw_data/ zwischengespeichert.
Tuning: FAR_N (Auflösung). Leistung: eine WCS-Anfrage (~0,3 MB).
"""
import numpy as np
import rasterio
from scipy import ndimage

FAR_N = 256
COVERAGE = "Gelaendemodell_5m_M28"


def far_dgm(f, raw, fetch, log, wcs, frame_m, y0, y_span):
    res = frame_m / FAR_N
    path = raw / f"dgm_fern_{FAR_N}.tif"
    if not path.exists():
        box = (f.fe, f.fn - frame_m, f.fe + frame_m, f.fn)
        p = dict(SERVICE="WCS", VERSION="1.0.0", REQUEST="GetCoverage", COVERAGE=COVERAGE, CRS="EPSG:31254", RESPONSE_CRS="EPSG:31254",
                 BBOX=",".join(f"{v:.1f}" for v in box), WIDTH=FAR_N, HEIGHT=FAR_N, FORMAT="GeoTIFF", INTERPOLATION="bilinear")
        log(f"Fernsicht: lade DGM {FAR_N}² ({res:.0f} m) für den ganzen Weltrahmen")
        r = fetch(wcs, params=p, timeout=240, ok=lambda r: r.content[:2] in (b"II", b"MM"))
        if r is None:
            log("Fernsicht: WCS nicht erreichbar, Fernsicht nur über dem Datenkasten")
            return None
        path.write_bytes(r.content)
    with rasterio.open(path) as src:
        a = src.read(1).astype(np.float32)
        if src.nodata is not None:
            a[a == src.nodata] = np.nan
    a[(a < 100) | (a > 5000)] = np.nan
    bad = np.isnan(a)
    if bad.all():
        return None
    if bad.any():
        idx = ndimage.distance_transform_edt(bad, return_distances=False, return_indices=True)
        a = a[tuple(idx)]
    log(f"Fernsicht: {a.shape[0]}² Punkte, {np.nanmin(a):.0f}..{np.nanmax(a):.0f} m ü. A.")
    v = np.round(np.clip((a - y0) / y_span, 0, 1) * 65535).astype("<u2")
    return v, res
