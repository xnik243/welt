# Morgenbericht – Innsbruck-Umbau, Nacht 03./04.12.2026

Branch `feat/innsbruck-world`. Wie vereinbart bin ich nur bis einschließlich Schritt 3 gegangen und habe danach hart gestoppt. Schritt 4 und 5 sind nicht angefangen.

## Kurzfassung

- **Schritt 1 erledigt:** Phase 2 ist sauber committet (auf `main`, gepusht). `LICENSES.md` ist angelegt, `BESCHREIBUNG.md` nennt jetzt die öffentliche, möglicherweise kommerzielle Veröffentlichung.
- **Schritt 2 erledigt:** Die Geo-Pipeline lädt das Land-Tirol-DGM und OSM einmal offline. Alle Plausibilitätsprüfungen sind grün. `welt-pack` packt das Ergebnis in `web/assets/terrain.bin` (7,7 MB).
- **Schritt 3 erledigt:** Die Rust-Engine läuft auf echtem Innsbrucker Gelände.
  - Server, Browser und Worker laden dieselbe Datei.
  - Der Browser prüft beim Verbinden, ob sein Gelände bitgleich mit dem des Servers ist. Ergebnis im kopflosen Chrome: „Geodaten bitgleich mit dem Server (0d733de1b02f0689)“.
  - `cargo test` ist grün (12 Tests), der native und der WASM-Build sind grün.
- **Quellenangaben im Spiel:** Sie stehen immer unten rechts und zusätzlich im F3-Fenster. Das Spiel fragt tiris und Overpass nie live ab.

## Commits

| Commit | Branch | Inhalt |
|---|---|---|
| `c2babc2` | main | Phase 2: erstes Tal, Lizenzen (LICENSES.md, BESCHREIBUNG.md, INNSBRUCK-PLAN.md, Leistungs- und Look-Fixes) |
| `6f9b3ab` | feat/innsbruck-world | Schritt 2: Geo-Pipeline Innsbruck, terrain.bin, Quellenangaben |
| `040bd38` | feat/innsbruck-world | Schritt 3: echtes Gelände in der Engine, Bitgleich-Abgleich |
| (dieser Bericht) | feat/innsbruck-world | MORNING-REPORT.md, STATE.md |

## Vorschau und Bilder

- `abnahme/innsbruck/preview_innsbruck.png` ist die Draufsicht aus der Pipeline: Schummerung mit Wald, Wasser, Wegen, Gebäuden, Brücken, Nordpfeil und rotem Startpunkt.
  - Norden ist oben, Hungerburg und Nordkette liegen nördlich des Inns, Bergisel und Sillschlucht im Süden.
  - Der Inn fließt von West nach Ost, die Sill kommt von Süden durch die Schlucht und mündet im Osten in den Inn.
  - Ich habe das Bild selbst angesehen.
- `abnahme/innsbruck/1-start.jpg`: Der Startpunkt ist eine Wiese im Hofgarten (573,7 m ü. A.), mit Lagerfeuer und Bäumen.
- `abnahme/innsbruck/2-sillschlucht.jpg`: Luftbild von Süden auf den Bergisel. Rechts liegt die Sillschlucht mit Felswänden und Wald, so wie das DGM sie zeigt.
- `abnahme/innsbruck/3-hofgarten-teich.jpg`: Die Ansicht „fluss“ findet jetzt den Hofgarten-Teich. Er ist das nächste Wasser am Start, darüber steht die erzeugte Holzbrücke.

## Prüfungen der Pipeline (alle grün)

- Keine Lücken (NaN/NoData).
- Höhen von 560,1 bis 1744,2 m ü. A.
- Bekannte Punkte:
  - Inn an der Innbrücke 573 m;
  - Hungerburg 871 m;
  - Bergisel-Kuppe 746 m (Maximum im Umkreis von 300 m).
- Der Norden ist höher als der Süden: Nordband Ø 1011 m, Südband Ø 744 m.
- Gefälle der Flüsse:
  - Der Inn fällt nach Osten, −2,13 m/km auf 6,0 km.
  - Die Sill fällt nach Norden, +10,64 m/km in z auf 4,1 km. Sie fließt also von Süden nach Norden.
- Die OSM-Flusslinien liegen in den Tälern des DGM.
- Der Startpunkt ist trocken und flach: Neigung 0,009, 80 m vom Wasser.

Rust-Test `geo::innsbruck_plausibel`:
- Der Startpunkt liegt auf der richtigen Höhe.
- Der Inn nahe dem Bezugspunkt liegt zwischen 565 und 580 m ü. A.
- Der Norden ist mehr als 200 m höher als der Süden.

## Messwerte (Messflug 60 s, kopfloses Chrome 1920×1080, RTX 3070)

| Stufe | Sicht | CPU/Bild | GPU/Bild | p99 | längstes Bild | Ruckler |
|---|---|---|---|---|---|---|
| 0 Eco | 256 m | 0,23 ms | 0,53 ms | 3,7 ms | 10,7 ms | 0 |
| 1 Hoch | 384 m | 0,51 ms | 0,98 ms | 3,7 ms | 14,2 ms | 0 |
| 2 Ultra | 512 m | 0,69 ms | 1,50 ms | 3,7 ms | 7,2 ms | 0 |
| 3 Extrem | 640 m | 0,84 ms | 2,02 ms | 3,7 ms | 17,8 ms | 0 |

- Alle Stufen liegen weit im Budget: Hauptthread ≤ 6 ms, GPU ≤ 12 ms.
- **Vorsicht:** Der Messflug kreist um den Startort, also über der Stadt mit wenig Wald. Über dichtem Wald waren es in Phase 2 auf Hoch 5,1 ms GPU. Ein ehrlicher Messflug über dem Nordkettenwald gehört zu Schritt 5.
- Speicher, geschätzt und nicht gemessen:
  - Die Geodaten brauchen entpackt etwa 30 MB je Kopie: Höhen 18,9 MB, Maske 9,4 MB, Wasser 1,2 MB.
  - Hauptthread und bis zu 6 Worker kommen zusammen auf etwa 210 MB.
  - Das liegt unter 1,5 GB.

## Starten und durch Innsbruck laufen

```powershell
cd Z:\welt; & "C:\Program Files\Git\bin\sh.exe" werkzeug/neu.sh
```

Danach http://127.0.0.1:8095/ öffnen. `neu.sh` baut alles und startet den Server im Hintergrund.

- Der Start ist im Hofgarten. Klicken, dann WASD laufen, F fliegen (Leertaste/C für hoch/runter), Shift rennen (fliegend 70 m/s), F3 für Werte und Quellen.
- Ziele, in Welt-Koordinaten x/z. Welt-y + 520 ergibt Meter über Adria.
  - Altstadt/Innbrücke um 8200/8195, der Inn liegt etwa 100 m nördlich davon.
  - Bergisel um 8665/10370 (Kuppe in der Nähe), die Sillschlucht östlich davon.
  - Hungerburg um 8480/6390.
  - Der Hang der Nordkette liegt am Nordrand, z um 5200–5600.
- Luftbild per Adresse: `http://127.0.0.1:8095/?ort=8622,11000,120,8600,9900` steht für x, z, Höhe über Grund, Ziel-x, Ziel-z.
- Die Welt endet an den Rändern der Daten, x und z von 5120 bis 11 264. Dort hält der Spieler an.
- Den alten Spielstand habe ich nach `welt-phase2-bak.db` verschoben, weil der Generator sich geändert hat. Die Server-Datenbank beginnt leer.

## Offene Probleme (mit Diagnose)

1. **Ferne Berge sind nicht sichtbar.** Die Sicht reicht höchstens 640 m, und der Nebel ist dicht. Darum sieht man die Nordkette aus der Stadt nicht. Lösung: Clipmap-Fernsicht in Schritt 5.
2. **Der Nebel hängt an der Starthöhe** (Hofgarten, Welt-y ≈ 54). Auf der Nordkette (Welt-y bis 1225) passt er nicht. Lösung: Nebel-Tuning in Schritt 5, z. B. relativ zur Kamera und zum Tal.
3. **Die Flora rechnet noch nach Phase-2-Logik.**
   - Bäume kommen jetzt aus der OSM-Waldmaske (`gen::forest` = Waldanteil 0..1).
   - Sie meiden aber noch keine Straßen oder Häuser innerhalb von Waldflächen.
   - Gras, Blumen und Büsche wachsen überall, wo der Boden GRASS oder MOSS ist, auch in der Stadt.
   - Gehört zu Schritt 4.
4. **Stadt- und Gebäude-Bits sind noch ungenutzt.** Ruinen, Mauern und Straßenbelag fehlen. Wege sind vorerst Matsch (`mat::DIRT`), Fels und Geröll aus OSM werden ROCK.
5. **Die Orte des Tals sind nur Heuristik.** Lagerfeuer, Steinkreis, Ruine und Holzbrücke stehen per Ringsuche rund um den Hofgarten und meiden Wege, Häuser und Wasser. Die Brücke landet über dem Hofgarten-Teich. In Schritt 4 sollten echte POIs aus `world_pois.json` sie ersetzen.
6. **Das Wasser ist der alte Fluss-Shader.** Spiegel und Bett sind echt, aber ohne Fließrichtung, und Teiche sehen aus wie Flüsse. Gehört zu Schritt 4.
7. **Der Seed malt zufällige Schneeflecken**, auch auf Stadtwiesen. Das passt zum Matsch-Winter, ist aber nicht an echte Daten gebunden.
8. **Die Datenmenge.** `terrain.bin` ist 7,7 MB groß, davon Höhen 6,9 MB. Jeder Worker entpackt ihn selbst (etwa 30 MB RAM je Kopie). Er kommt dank `?v=` immutable aus dem Browser-Cache.
   - Später möglich: Höhen mit 2D-Vorhersage packen oder SharedArrayBuffer nutzen (braucht COOP/COEP-Header).
9. **Facetten.** Die Höhen sind bilinear aus dem 2-m-Raster, dazu kommt ±0,15 m Rauschen. Aus der Nähe sieht man an steilen Kanten leichte Facetten.
10. **Messflug-Route.** Der Flug kreist um den Startort, also über der Stadt. Er ist deshalb nicht repräsentativ (siehe Messwerte).

## Übergabe für Schritt 4 und 5

### Dateien

| Datei | Rolle |
|---|---|
| `tools/geo_pipeline/build_innsbruck.py` | Pipeline (Downloads mit Cache in `raw_data/`, Maske, Flussbetten, Wasser, POIs, Prüfungen, Vorschau) |
| `tools/geo_pipeline/README.md` | Ablauf, Koordinaten, Masken-Bits, Eigenheiten der Daten |
| `raw_data/geo/*` | Ausgaben der Pipeline (nicht im Repo, `.gitignore`) |
| `crates/pack/src/main.rs` → `terrain()` | `--nur-gelaende`: raw_data/geo → `web/assets/terrain.bin` + `world_meta.json` + `world_pois.json` |
| `crates/shared/src/geo.rs` | Laden und Abfragen der Geodaten (siehe API), Format WT01 im Kopfkommentar |
| `crates/shared/src/gen.rs` | `shape`, `forest`, `top`, `vox` (Schneegrenze), `Valley`, `fingerprint` |
| `crates/shared/src/vox.rs` | `WY`, `in_world`, `col_in_world` |
| `crates/shared/src/flora.rs` | Pflanzen je Spalte (Baumgrenze, Kiefern-Höhe) |
| `crates/shared/src/mesh.rs` → `water()` | Wasserflächen aus `shape` (Spiegel `wl`, Nähe `t < 1.15`) |
| `crates/client/src/lib.rs` | `geo_init` (wasm), Bitgleich-Abgleich bei `Hello`, `clamp_world`, `?ort=`-Luftbild |
| `crates/worker/src/lib.rs`, `web/worker.js`, `web/main.js` | `geo_init`, bevor gearbeitet wird; `terrain.bin?v=__V__` |
| `crates/server/src/lib.rs` | lädt `{WELT_WEB}/assets/terrain.bin` vor dem Spiel, sonst Fehler mit Hinweis |
| `web/assets/world_pois.json` | `start`, `bridges` (194: name, highway, width, pts), `landmarks` (538: name, kind, x, z, y, outline), `buildings` (13 827 Umrisse, je Liste von [x, z]), `rivers` (6: name, pts) |

### Struktur und API der Geodaten (`welt_shared::geo`)

Das ist die „GeoTerrainData“ aus dem Auftrag, im Code heißt sie `geo::Geo`.

```rust
geo::init(bytes: &[u8]) -> Result<(), String>  // einmal je Prozess/Worker; zweiter Aufruf ändert nichts
geo::get() -> &'static Geo                      // panic mit Hinweis, wenn nicht geladen
geo::loaded() -> bool
geo::load_file(path) / geo::test_init()         // nur nativ; test_init liest web/assets/terrain.bin
geo::parse(bytes) -> Result<Geo, String>

pub struct Geo {
    pub gk: [f64; 2],      // EPSG:31254 der Welt-Ecke (0,0): E = gk[0] + x, N = gk[1] − z
    pub x0, z0, size: f32, // Datenkasten 5120, 5120, 6144
    pub res: f32,          // 2 m (Höhe, Maske)
    pub y0_m: f32,         // 520: Welt-y 0 = 520 m ü. A.
    pub y_span: f32,       // 2048: u16 → Welt-y = v · y_span / 65535
    pub wres: f32,         // 8 m (Wasser)
    pub start: [f32; 3],   // Startort aus der Pipeline
    pub n, wn: usize,      // 3072, 768
}
geo.height(x, z) -> f32               // Welt-y, bilinear
geo.mask_at(x, z) -> u8               // Bits des nächsten Punkts
geo.mask_frac(x, z, bits) -> f32      // 0..1, bilinear (weiche Ränder)
geo.water(x, z) -> Option<f32>        // Wasserspiegel Welt-y; None = kein Wasser in der Nähe
geo.bounds() -> [x0, z0, x1, z1]      // Meter
geo.ck() -> [cx0, cz0, cx1, cz1]      // Chunk-Spalten [160, 160, 352, 352), Rand ausschließlich
geo::{WALD, WASSER, WEG, FELS, STADT, GEBAEUDE, BRUECKE}  // Bits

gen::shape(seed, x, z) -> (h, wl, t)  // h = geo-Höhe + Rauschen; wl = Wasserspiegel oder −100; t: 0 im Bett, bis 2 am Ufer, 9 fern
gen::fingerprint(seed) -> u64         // FNV-1a über shape an 4096 Stellen; Hello.geo
```

Format `terrain.bin` („WT01“, little endian):
- Kopf, 80 Bytes:
  - Magic;
  - `f64 gk[2]`;
  - `f32 x0, z0, size, res, y0_m, y_span, wres, start[3]`;
  - `u32 n, wn, len_h, len_m, len_w`.
- Danach drei rohe Deflate-Blöcke (miniz_oxide):
  - Höhen u16 n², je Zeile als Differenz zum linken Nachbarn;
  - Maske u8 n²;
  - Wasser u16 wn², je Zeile als Differenz.

Rasterpunkt (i, j) liegt bei x = x0 + (i + 0,5) · res, z = z0 + (j + 0,5) · res. Die Zeilen laufen von Nord nach Süd, x zeigt nach Osten, z nach Süden.

### Bit-Layout `terrain_mask.bin` (1 Byte je 2-m-Punkt, 3072 × 3072, Zeilen Nord → Süd)

| Bit | Wert | Konstante | Bedeutung | Quelle (OSM) |
|---|---|---|---|---|
| 0 | 1 | `WALD` | Wald | landuse=forest, natural=wood |
| 1 | 2 | `WASSER` | Wasser/Flussbett | Wasserflächen, waterway mit Breite; Flüsse nie als Tunnel |
| 2 | 4 | `WEG` | Weg/Straße | highway, gepuffert nach Typ |
| 3 | 8 | `FELS` | Fels/Geröll | natural=bare_rock/scree/shingle, cliff +3 m |
| 4 | 16 | `STADT` | Stadt/Ruinen-Zone | landuse=residential/commercial/retail/industrial/construction/railway + Gebäude +6 m |
| 5 | 32 | `GEBAEUDE` | Gebäude-Grundriss | building=* |
| 6 | 64 | `BRUECKE` | Brücke | highway mit bridge=yes |
| 7 | 128 | – | frei | – |

Die Bits überlagern sich, z. B. Wald und Weg auf Forstwegen, Brücke und Wasser. Flächen: Wald 15,08 km², Wasser 0,80, Wege 3,16, Fels 0,14, Stadt 13,76, Gebäude 4,15, Brücken 0,08.

Wasserraster `water.bin`: 768², u16 wie die Höhe, 0 bedeutet kein Wasser. Der Spiegel reicht 3 Zellen (24 m) über das Ufer hinaus, damit die Wasserfläche sauber im Ufer endet.

### Geänderte Höhen-Konstanten

| Vorher (Rausch-Welt) | Jetzt (Innsbruck) | Wo |
|---|---|---|
| `WX = 128` (4096 m) | entfernt, Welt-x/z aus `geo.ck()` = Chunks 160..352 (5120..11 264 m) | `vox.rs` |
| `WY = 10` (320 m) | `WY = 64` (2048 m, Welt-y 0 = 520 m ü. A.) | `vox.rs` |
| Schnee ab `215 − slope·30` | `SNOW_Y = 1030` (1550 m ü. A.) `− slope·30` | `gen.rs` |
| Baumgrenze `h > 205` | `h > SNOW_Y − 40` (1510 m ü. A.) | `flora.rs` |
| Kiefern ab `h > 115` | `h > 380` (900 m ü. A.) | `flora.rs` |
| Höhen 28..270 | etwa 40..1225 (560..1744 m ü. A.) | Test `bitgleich_und_im_rahmen` |
| `RIVER_K`, `ridged`, `find_spawn`, Fluss aus Rauschen | entfernt; `RIVER_W = 8` nur noch kleinste halbe Brückenlänge | `gen.rs` |
| Spawn per Kostenfunktion | `geo.start` + 1 m | `gen::Valley::new` |

### Stolperfallen

- **Bitgleichheit:**
  - Alles, was Server und Browser gleich sehen müssen, nur mit f32-Grundrechenarten und `floor`/`sqrt` rechnen, ohne `sin`/`cos`/`powf`.
  - `Valley` nutzt Trigonometrie. Das ist in Ordnung, solange der Server daraus nur `spawn` liest, und `spawn` kommt ohne Trigonometrie aus `geo.start`.
  - Neue Generator-Daten gehören in `gen::fingerprint`, damit der Abgleich sie mitprüft.
- **Laden vor Benutzen:** `geo::get()` ruft panic, wenn nicht geladen. Neue Worker oder Tests müssen vorher `geo_init` bzw. `geo::test_init()` aufrufen. Auch `vox::in_world` braucht die Geodaten.
- **OSM-Eigenheiten:**
  - Der Inn-Weg 244601007 ist als `tunnel=culvert` getaggt, darum gelten Flüsse in der Pipeline nie als Tunnel.
  - Overpass braucht `out body geom`, weil sonst Mitglieder von Relationen und damit Waldflächen fehlen.
- **Bezugspunkt:** (47.2686 N, 11.3933 E), auf 32 m gerundet, liegt in der Altstadt etwa 100 m südlich des Inns, nicht im Wasser.
- **POIs am Rand:** Gebäude-Umrisse in `world_pois.json` können über den Datenkasten hinausragen (erstes Gebäude beginnt bei x = 4862). Vor dem Bauen auf `geo.bounds()` zuschneiden.
- **Brücken:**
  - Die Höhe auf Brücken ist die des DGM, also meist Flussbett oder Straße darunter.
  - Begehbare Brücken in Schritt 4 brauchen eigene Geometrie aus `bridges[].pts` und `width`.
  - Das Bit `BRUECKE` hält dort nur das Rauschen flach.
- **`t` hat neue Bedeutung:** 0 im Bett, 0..2 am Ufer, 9 fern vom Wasser, früher Halbbreiten zur Flussmitte. Schwellen in `mesh::water` (1.15), `top` (1.25), `Valley` (1.4, 4.0) und in der Flora (`> 3.0`) prüfen, wenn das Wasser in Schritt 4 neu kommt.
- **Daten neu bauen:**
  1. `.venv-geo\Scripts\python tools\geo_pipeline\build_innsbruck.py` (mit Cache in `raw_data/` ohne Netz).
  2. `cargo run -p welt-pack --release -- --nur-gelaende`.
  3. Server neu starten.
  4. `welt.db` löschen oder sichern, wenn sich Höhen ändern, weil gespeicherte Chunks sonst nicht mehr passen.
- **Browser-Cache:** Dateien mit `?v=` sind immutable gecacht. Nach Änderungen an JS oder Daten den Server neu starten, dann ändert sich die Version.
- **Protokoll:** Der Server lädt die Geodaten aus `WELT_WEB` (Standard `web`). `Hello` hat jetzt das Feld `geo`, alte Clients passen nicht mehr.
- **Nur Offline-Daten:** Nie eine Live-Abfrage zu tiris oder Overpass in Client oder Server einbauen. Lizenzhinweise in `LICENSES.md` pflegen. Wer das Spiel verteilt, bietet die ODbL-abgeleiteten Daten unter ODbL an.
