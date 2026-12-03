# Geo-Pipeline Innsbruck

Baut einmal offline das echte Gelände für Welt. Das Spiel fragt die Quellen nie live ab.

## Ablauf

```powershell
python -m venv .venv-geo
.venv-geo\Scripts\pip install rasterio pyproj numpy scipy shapely requests
.venv-geo\Scripts\python tools\geo_pipeline\build_innsbruck.py
cargo run -p welt-pack --release -- --nur-gelaende
```

1. `build_innsbruck.py` lädt und zwischenspeichert (in `raw_data/`, nicht im Repo):
   - Land Tirol DGM 50 cm über WCS, auf 2 m gerechnet, 4 Kacheln je 1536²;
   - OSM über Overpass, mit Spiegel-Servern, Wiederholungen und Zeitlimits.

   Ein zweiter Lauf nutzt den Zwischenspeicher und braucht kein Netz.
2. Das Skript schreibt nach `raw_data/geo/`:
   - `terrain_height.bin`, `terrain_mask.bin`, `water.bin`;
   - `world_meta.json` und `world_pois.json`;
   - `preview_innsbruck.png`, eine Kopie liegt in `abnahme/innsbruck/`.

   Schlägt eine Plausibilitätsprüfung fehl, endet das Skript mit Code 2.
3. `welt-pack --nur-gelaende` packt alles in `web/assets/terrain.bin` (Format „WT01“, siehe `crates/shared/src/geo.rs`) und kopiert die beiden JSON-Dateien dorthin.

## Koordinaten

- Gauß-Krüger EPSG:31254. Der Bezugspunkt ist die Innbrücke (47.2686 N, 11.3933 E), auf 32 m gerundet.
- Die Welt ist ein Rahmen von 16 384 m. Welt (0, 0) ist seine Nordwest-Ecke: `E = frame_gk[0] + x`, `N = frame_gk[1] − z`.
- Daten liegen in x, z von 5120 bis 11 264 (6144 m, 3072² Punkte).
- Welt-y 0 entspricht 520 m ü. A. Höhen sind u16, Welt-y = v · 2048 / 65535.

## Maske (terrain_mask.bin, 1 Byte je 2-m-Punkt)

| Bit | Wert | Bedeutung |
|---|---|---|
| 0 | 1 | Wald |
| 1 | 2 | Wasser/Flussbett |
| 2 | 4 | Weg/Straße |
| 3 | 8 | Fels/Geröll |
| 4 | 16 | Stadt/Ruinen-Zone |
| 5 | 32 | Gebäude-Grundriss |
| 6 | 64 | Brücke |
| 7 | 128 | frei |

## Bekannte Eigenheiten der Daten

- Der Inn-Weg 244601007 ist in OSM als `tunnel=culvert` markiert. Flüsse gelten darum nie als Tunnel.
- Overpass muss `out body geom` liefern, weil `out tags geom` Relationen ohne Mitglieder liefert und dann Wälder fehlen.
- Der Bezugspunkt liegt in der Altstadt, etwa 100 m südlich des Inns, nicht im Wasser.

## Lizenzen

Die Quellen und Lizenzbedingungen stehen in `LICENSES.md`.
