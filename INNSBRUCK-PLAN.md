# Umbau auf Innsbruck 1:1 – Analyse und Plan (Schritt 1, Stand 03.12.2026)

Ziel: Der prozedurale Tal-Generator wird durch echte Höhen- und Kartendaten von Innsbruck ersetzt (1 Einheit = 1 m). Stimmung, Grafik, Graben/Aufschütten, Pflanzen, Wasser, Lagerfeuer und Mehrspieler bleiben.

## 1. Was der Code heute macht

| Bereich | Datei | Heute |
|---|---|---|
| Gelände-Generator | `crates/shared/src/gen.rs` | Nur aus dem Seed:<br>• `shape()` (Höhe, Wasserstand, Abstand zum Fluss), `height()`, `forest()`, `top()` (Oberflächenmaterial)<br>• `vox()` legt das Material fest: steil = Fels, tief = Fels, hoch = Schnee<br>• `Heights` (Höhenraster je Spalte)<br>• `Valley` (Startort, Lager, Steinkreis, Ruine, Brücke) |
| Weltgröße | `crates/shared/src/vox.rs` | `WX = 128` Chunks = **4096 m** in x/z, `WY = 10` Chunks = **320 m Höhe**, Ursprung in der Ecke (nur positive Koordinaten) |
| Höhengrenze im Code | client `lib.rs` (Begrenzung beim Laufen/Fliegen, Schleifen `0..WY` an zwei Stellen), server `game.rs` (Positionsbegrenzung), `gen.rs` (`layers()`, Startort-Suche um die Kartenmitte) | Alles hängt an `WX`/`WY`, keine verstreuten Zahlen |
| Chunks in der Höhe | `Heights::layers()` + `mesh.rs` | **Schon dünn besetzt:** Je Spalte werden nur die Chunk-Lagen rund um die Oberfläche erzeugt. Leere Luft-Chunks gibt es nicht. |
| Wasser | `mesh.rs::water()` | Wasserflächen je Spalte, **Wasserstand je Eckpunkt** aus `shape()`. Ein Gefälle geht also schon, es gibt keine feste globale Wasserebene. |
| Pflanzen | `crates/shared/src/flora.rs` | Verteilung je Spalte über Gitter, Wald aus `forest()` (Rauschen), Orte aus `Valley` |
| Startort | `game.rs`, `lib.rs` (Kamerapunkte für Bilder, Messflug um den Startort) | `Valley::new(seed)` |
| Sichtweite | client `lib.rs` | 8/12/16/20 Chunks (256–640 m) je Stufe. **Keine Fernsicht-Stufen (LOD) für Gelände.** |
| Nebel | client `lib.rs` | Höhennebel verankert an der Starthöhe − 12 m |
| Packer | `crates/pack` (Rust) | Modelle und Texturen. Gelände-Daten gibt es noch nicht. |

**Was im Auftrag vorausgesetzt wird, aber nicht existiert:** eine Höhlen-Schicht. Es gibt keine Höhlen, unter der Oberfläche ist nur Fels und Erde.

## 2. Wo der Auftrag nicht passt und was ich vorschlage

1. **4 × 4 km reicht nicht für Bergisel und Hungerburg zusammen.**
   - Vom Inn (Innbrücke) liegt der Bergisel ca. 2,2 km südlich und die Hungerburg ca. 1,9 km nördlich. Sillschlucht und Nordkette liegen noch weiter weg.
   - **Vorschlag: 6 × 6 km um den Inn** (192 Chunks je Richtung). Damit sind drin: Altstadt, Wilten, Bergisel, Anfang der Sillschlucht, Hungerburg und Nordkette-Hänge bis ca. 1.300–1.500 m.
   - Seegrube und Hafelekar kommen später mit einer Erweiterung nach Norden.
2. **Höhen-Nullpunkt 520 m statt 560 m.** Unter dem Inn (ca. 565 m) bleiben so ca. 45 m zum Graben und für spätere Höhlen. `WY` steigt auf 64 Chunks (2.048 m, reicht bis ca. 2.570 m Seehöhe, also auch für das Hafelekar). Das kostet nichts, weil Chunks in der Höhe schon dünn besetzt sind.
3. **Ursprung fest auf eine Landeskoordinate** (Inn-Mitte, EPSG:31254, auf 32 m gerundet) mit negativen Koordinaten. Die Grenzen kommen aus `world_meta.json`. So verschiebt eine spätere Erweiterung nichts an gespeicherten Änderungen.
4. **Flüsse:** Das Geländemodell misst beim Inn die Wasseroberfläche, nicht den Grund.
   - Die Pipeline gräbt die Flussbetten ein: Inn ca. 3 m, Sill ca. 1,5 m, Bäche ca. 0,6 m.
   - Sie speichert die Wasserhöhe getrennt in einem groben Raster (8 m), da Flüsse glatt sind.
   - Das bestehende Wasser (Strömung, Spiegelung, Schaum) nutzt diese Höhe statt des Rausch-Flusses. Der Inn ist ca. 100 m breit, die Fließrichtung kommt aus dem Gefälle.
5. **Stadt:** Keine Häuserblöcke. Die Stadt wird zur überwucherten Ruinen-Zone (Entscheidung c).
6. **Fernsicht 2–3 km braucht etwas Neues.**
   - Hinter dem Voxel-Radius kommt ein grobes Gelände-Gitter in Ringen, das direkt das Höhenraster als Textur liest (Clipmap, wenige Zeichenaufrufe).
   - Mit echten Höhendaten ist das einfacher als mit Rauschen. Das war ohnehin für Phase 3 geplant.
7. **Python für die einmalige Aufbereitung** (rasterio, pyproj, numpy, shapely). Die Umrechnung von OpenStreetMap-Koordinaten (WGS84) ins österreichische Landesnetz braucht eine Datum-Verschiebung, die pyproj zuverlässig kann. Das Spiel selbst bleibt reines Rust.

## 3. Datenformat und Speicher (bei 6 × 6 km)

| Datei | Inhalt | Größe roh |
|---|---|---|
| `terrain_height.bin` | u16 je 2 m (3072 × 3072), Spanne 520–2.570 m → ca. 3 cm Genauigkeit | 18,9 MB |
| `terrain_mask.bin` | u8 je 2 m: Bit 0 Wald, 1 Wasser/Ufer, 2 Weg/Straße, 3 Fels/Geröll, 4 Stadt/Ruine, 5–7 frei | 9,4 MB |
| `water.bin` | u16 Wasserhöhe je 8 m (768 × 768), 0 = kein Wasser | 1,2 MB |
| `world_meta.json` | Ursprung (Lat/Lon + EPSG:31254), Größe, Auflösung, Höhen-Spanne, Nullpunkt, Herdfeuer-Position, Quellen/Lizenzen | klein |
| `world_pois.json` | Brücken (Lage, Richtung, Länge), Wahrzeichen-Ruinen, Ruinen-Cluster aus Gebäude-Grundrissen, Wege-Punkte | ca. 1–3 MB |

- **Download im Browser:** ca. 30 MB roh, mit gzip-Übertragung grob die Hälfte. Zusammen mit den Modellen und Texturen bleibt das unter dem Ziel von 60 MB Erstladen.
- **Arbeitsspeicher:** ca. 30 MB je Kopie (Server, Browser-Hauptteil, jeder Worker), insgesamt unter 200 MB. Das passt weit unter das Ziel von 1,5 GB.
- **Bitgleichheit:** Server und Browser lesen dieselben Dateien. Die bilineare Interpolation läuft nur mit Grundrechenarten, also bitgleich in wasm und nativ. Ein Test vergleicht die Werte.
- **Mikro-Rauschen ±0,15 m** außerhalb von Wegen und Wasser, damit das 2-m-Raster nah nicht glatt wirkt.

## 4. Biome aus echten Daten (passt zu „Nebel und Herdfeuer“)

| Zone | Wo | Inhalt | Rolle im Spiel |
|---|---|---|---|
| Inn-Auen und verfallene Stadt | Tal, ca. 565–650 m | Inn, Sill, Matschufer, nasse Wiesen, Ruinen-Zone, dichter Talnebel | Start-Biom mit Herdfeuer |
| Dunkler Bergwald und Schlucht | ca. 650–1.550 m: Sillschlucht, Bergisel, Paschberg, Hungerburg-Hänge | Wald genau nach OSM-Waldflächen, Totholz, Felswände (Fels ab ca. 38° Neigung), Bäche | zweites Biom |
| Hochgebirge | über ca. 1.550 m, Nordkette | Geröll, dunkler Kalk, schmutziger Schnee, keine Bäume über der Baumgrenze | drittes Biom (erst mit Erweiterung ganz drin) |

Der Nebel kann so mit jedem Wächter eine Höhenzone freigeben. Das ist eine Idee für Phase 5, kein Teil dieses Umbaus.

## 5. Schritte

| Schritt | Inhalt | Ergebnis zum Prüfen |
|---|---|---|
| **0 Phase 2 sichern** | Commit + Push des jetzigen Stands, Messwerte nachholen, STATE.md | Phase 2 ist abgeschlossen und gesichert, bevor umgebaut wird |
| **1 Analyse** | dieses Dokument | erledigt |
| **2 Geo-Pipeline** | `tools/geo_pipeline/build_innsbruck.py` + README:<br>• Höhen über den tiris-Dienst oder aus einer GeoTIFF in `raw_data/`<br>• OSM über Overpass, zwischengespeichert<br>• Export der Dateien aus Abschnitt 3 | **Vorschau-PNG** (Höhen + Wald/Wasser/Wege/Stadt). Prüfung auf Nord/Süd- und Ost/West-Spiegelung. Kein Rust-Code vor deinem Ja. |
| **3 Gelände in der Engine** | • Geodaten-Modul in `welt-shared` ersetzt `shape/height/forest/top`<br>• Grenzen und Ursprung aus `world_meta.json`, `WY = 64`<br>• Server liest die Dateien, Browser und Worker laden sie<br>• Test für Bitgleichheit, Graben und Speichern | Du läufst durch das echte Innsbruck, Graben geht, Messflug um den neuen Startort |
| **4 Masken, Pflanzen, Wasser, Orte** | • Bodenmaterial aus Maske + Neigung + Höhe, dazu neu Pflaster/festgetretene Erde<br>• Bäume nur in Waldflächen, unter der Baumgrenze, nicht steil, nicht auf Wegen/Wasser<br>• Inn/Sill aus `water.bin`<br>• Brücken an echten Stellen, Ruinen, Herdfeuer | Screenshots: Inn mit Brücke, Altstadt-Ruinen, Sillschlucht, Bergwald, Blick von der Hungerburg |
| **5 Fernsicht, Nebel, Abnahme** | • Clipmap-Fernsicht bis ca. 3 km<br>• Höhennebel an absolute Talhöhe statt Starthöhe<br>• Schatten prüfen<br>• Messflug (Hauptthread, GPU, Speicher), STATE.md/BESCHREIBUNG.md/PLAN.md nachziehen | Nordkette und Bergisel als dunkle Masse im Nebel, 60 Bilder/s auf Hoch |

**PLAN.md:** Phase 3 „Offene Welt“ wird durch diesen Umbau ersetzt. Die Phasen 4–6 (Craften/Bauen, Kampf, Freunde) bleiben.

## 6. Entscheidungen (Vorschlag gilt, wenn du nichts änderst)

| | Frage | Vorschlag |
|---|---|---|
| a | Kartenausschnitt | 6 × 6 km um den Inn, später nach Norden erweitern |
| b | Höhen-Daten | Land-Tirol-Dienst (tiris) mit 2 m je Punkt aus dem 1-m-Laserscan. Rückfall: DGM 5 m von data.gv.at. |
| c | Stadt | echte Straßen als Wege, Gebäude-Grundrisse als niedrige verfallene Mauern/Fundamente (nur in der Nähe gezeichnet), Wahrzeichen als größere Ruinen, Natur wächst zurück. Keine ganzen Häuser. |
| d | Höhen-Nullpunkt | 520 m Seehöhe |
| e | Lizenzen | Geländemodell Land Tirol (CC BY 4.0) und OpenStreetMap (ODbL) brauchen eine Namensnennung im Spiel (Credits). Für ein privates Spiel unproblematisch. |

## 7. Downloads, die dein Ja brauchen

| Was | Quelle | Größe ca. |
|---|---|---|
| Python-Pakete rasterio, pyproj, numpy, shapely | pip (PyPI) | 80 MB |
| Höhenmodell-Ausschnitt 6 × 6 km | Land Tirol, tiris-WCS (gis.tirol.gv.at) | 20–75 MB |
| OSM-Daten für den Ausschnitt | Overpass API (nur die Box-Koordinaten werden gesendet) | 20–60 MB |
| 1 Pflaster-Textur (für Wege und Altstadt) | ambientCG, CC0, 1K-JPG | 5 MB |

Alles landet in `raw_data/` bzw. `assets-roh/`. Beides kommt in `.gitignore`, nichts davon ins Repo.
