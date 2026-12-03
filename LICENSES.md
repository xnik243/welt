# Lizenzen und Quellen

Das Spiel soll öffentlich und möglicherweise kommerziell erscheinen. Darum kommen nur Quellen hinein, die kommerziell genutzt werden dürfen. Jede neue Quelle wird hier eingetragen, bevor sie ins Spiel kommt.

**Verboten:** Lizenzen mit „NC“ (nicht kommerziell), Google-Daten (Maps, Earth, Street View) und Quellen ohne klare Lizenz.

## Im Spiel enthalten

| Was | Quelle | Lizenz | Namensnennung |
|---|---|---|---|
| Bäume, Büsche, Steine, Blumen, Gras, Pilze (`web/assets/modelle.bin`, `pflanzen_*`) | Quaternius, „Stylized Nature MegaKit“ (Standard), quaternius.com | CC0 1.0 | nicht nötig, steht trotzdem im Spiel |
| Bodentexturen Grass004, Ground037, Ground054, Ground094C, Rock051, Snow012 (`web/assets/boden_*`) | ambientCG, ambientcg.com | CC0 1.0 | nicht nötig, steht trotzdem im Spiel |
| Himmel, Wasser, Feuer, Shader | eigener Code | – | – |

Alle Grafiken wurden verändert: verkleinert, zu Textur-Arrays gepackt und für die kalte Stimmung umgefärbt (`crates/pack`).

## Programm-Abhängigkeiten

Die Rust-Crates (wgpu, glam, axum, tokio, rusqlite, image, gltf, meshopt u. a.) stehen unter MIT, Apache-2.0 oder ähnlich freizügigen Lizenzen. Vor einer Veröffentlichung muss eine vollständige Liste erzeugt und ins Spiel bzw. die Download-Seite gelegt werden, z. B. mit `cargo about`.

Die Python-Werkzeuge für die Datenaufbereitung (rasterio, pyproj, numpy, scipy, shapely) laufen nur offline und werden nicht mit dem Spiel ausgeliefert.
