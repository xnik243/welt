# Lizenzen und Quellen

Das Spiel soll öffentlich und möglicherweise kommerziell erscheinen. Darum kommen nur Quellen hinein, die kommerziell genutzt werden dürfen. Jede neue Quelle wird hier eingetragen, bevor sie ins Spiel kommt.

**Verboten:** Lizenzen mit „NC“ (nicht kommerziell), Google-Daten (Maps, Earth, Street View) und Quellen ohne klare Lizenz.

## Im Spiel enthalten

| Was | Quelle | Lizenz | Namensnennung |
|---|---|---|---|
| Bäume, Büsche, Steine, Blumen, Gras, Pilze (`web/assets/modelle.bin`, `pflanzen_*`) | Quaternius, „Stylized Nature MegaKit“ (Standard), quaternius.com | CC0 1.0 | nicht nötig, steht trotzdem im Spiel |
| Bodentexturen Grass004, Ground037, Ground054, Ground094C, Rock051, Snow012 (`web/assets/boden_*`) | ambientCG, ambientcg.com | CC0 1.0 | nicht nötig, steht trotzdem im Spiel |
| Geländehöhen Innsbruck (`web/assets/terrain.bin`, Höhenteil) | Land Tirol, Digitales Geländemodell 50 cm (WCS `Gelaendemodell_50cm_M28`), data.tirol.gv.at | CC BY 4.0 | „Datenquelle: Land Tirol – data.tirol.gv.at“, im Spiel unten rechts und im F3-Fenster |
| Wald, Wasser, Wege, Fels, Stadt, Gebäude, Brücken (`terrain.bin` Maske und Wasserspiegel, `web/assets/world_pois.json`) | OpenStreetMap, Overpass API | ODbL 1.0 | „© OpenStreetMap contributors, ODbL (openstreetmap.org/copyright)“, im Spiel unten rechts und im F3-Fenster |
| Himmel, Wasser, Feuer, Shader | eigener Code | – | – |

Alle Grafiken wurden verändert: verkleinert, zu Textur-Arrays gepackt und für die kalte Stimmung umgefärbt (`crates/pack`).

## Geodaten: Bedingungen

- **Land Tirol (CC BY 4.0):** Namensnennung „Datenquelle: Land Tirol – data.tirol.gv.at“ plus Lizenz, und ein Hinweis, dass die Daten verändert wurden: auf 2 m umgerechnet, Flussbetten eingegraben, ins Spielformat gepackt. Weitere Einschränkungen dürfen nicht hinzukommen.
- **OpenStreetMap (ODbL 1.0):** Das Spielgelände ist ein „Produced Work“ und braucht nur die Namensnennung. Die daraus abgeleiteten Daten (Maske, Wasserspiegel, `world_pois.json`) sind eine „Derivative Database“: Wer das Spiel öffentlich verteilt, bietet sie unter ODbL an. Das Verfahren steht offen in `tools/geo_pipeline/build_innsbruck.py`, die Daten liegen in `web/assets` (`terrain.bin`, `world_pois.json`, `world_meta.json`).
- **Nie live:** Das Spiel fragt weder tiris noch Overpass ab. Beides passiert nur einmal offline in der Pipeline, ausgeliefert werden nur die gebackenen Dateien.
- **Nicht verwendet:** Google-Daten, Bing, Mapbox-Satellit, NC-lizenzierte Daten.

## Programm-Abhängigkeiten

Die Rust-Crates (wgpu, glam, axum, tokio, rusqlite, image, gltf, meshopt u. a.) stehen unter MIT, Apache-2.0 oder ähnlich freizügigen Lizenzen. Vor einer Veröffentlichung muss eine vollständige Liste erzeugt und ins Spiel bzw. die Download-Seite gelegt werden, z. B. mit `cargo about`.

Die Python-Werkzeuge für die Datenaufbereitung (rasterio, pyproj, numpy, scipy, shapely) laufen nur offline und werden nicht mit dem Spiel ausgeliefert.
