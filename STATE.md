# Welt – Stand (Arbeitstitel)

Eigenes Spiel, abgezweigt von Campus am 03.12.2026 (Kopie von `Z:\workflow\campus`, danach getrennt).
Campus wird von hier aus NIE geändert, nichts geht auf den Lernhelfer-Server. Repo privat; das Spiel soll öffentlich (ggf. kommerziell) erscheinen → nur kommerziell nutzbare Quellen, alles in `LICENSES.md`.
Ziel: Ich-Perspektive, offene Welt, bauen, grinden, mit Freunden (Richtung Valheim/Enshrouded), auf Leistung ausgelegt.

## Lokal starten (PC: Ryzen 7 5800X3D, 32 GB, RTX 3070)
- Bauen: `./build.sh` (Git Bash) = Server (release) + Browser-Teile (wasm) nach `web/pkg`.
- Starten: `target/release/welt-server.exe` → http://127.0.0.1:8095/ (Vorschau: launch.json „welt“). Umgebung: `WELT_PORT`, `WELT_DB` (welt.db), `WELT_WEB` (web).
- Adresse: `?stufe=0..3` (Eco, Hoch, Ultra = Vorgabe, Extrem), `?messflug` (60-s-Messung, Ergebnis in Bildmitte + Konsole), `?look=a` (stilisierter Boden statt Texturen), `?zeit=0..1` (Tagesphase: 0 Sonnenaufgang, 0.25 Mittag, 0.5 Abend, 0.7 Nacht), `?ort=feuer|fluss|wald|ruine|kreis` (Kamerapunkt für Bilder), `?ohne=pflanzen` (ohne Modelle/Texturen).
- Steuerung: Klicken, WASD, Shift rennen, Leertaste springen, F fliegen (Leertaste/C), links graben, rechts aufschütten, F3 Leistung.
- Keine Konten (Server hört nur auf 127.0.0.1); Anmeldung kommt in Phase 6.
- Messen ohne sichtbares Fenster: `werkzeug/messflug.sh [stufe[&param]]`, Bilder: `werkzeug/foto.sh "<query>" datei.jpg [warten ms]` (kopfloses Chrome), Server neu bauen + starten: `werkzeug/neu.sh`.
- Grafik-Pakete neu packen: `cargo run -p welt-pack --release` (Rohdaten in `assets-roh/`, nicht im Repo; `-- --nur-modelle` nur Modelle) → `web/assets/`.
- Tests: `cargo test` (shared + server) und `cargo test -p welt-client` (Physik, Uniform-Belegung).
- Shader prüfen: `cat common.wgsl scene.wgsl > x.wgsl && naga x.wgsl` (einzeln fehlen die gemeinsamen Teile).
- Windows: intelligente App-Steuerung ist aus (User, 03.12.2026), sonst blockiert sie Rusts Build-Skripte.
- Alte Campus-Unterlagen: `alt-campus/`; alter Code (Inventar, Mobs, Dungeons) in der Git-Geschichte vor Phase 1.

## Aufbau (Phase 1)
- `crates/shared`: `vox` (32³-Chunks, Dichte + Material, RLE, Kugel-Werkzeug), `gen` (Höhe aus Seed, bitgleich wasm/nativ), `mesh` (Surface Nets, Spalten-Auftrag für Worker), `proto` (Nachrichten).
- `crates/server`: hält nur geänderte Chunks (SQLite, alle 30 s + beim Beenden), 20-Hz-Takt, Startort mit Bergblick.
- `crates/worker`: Web Worker meshed ganze Spalten. `crates/client`: Streaming nach Nähe, Laufen/Fliegen, Graben, Renderer (wgpu, WebGPU/WebGL 2), Leistungsanzeige, Messflug.

## Aufbau (Phase 2)
- `shared/flora`: Pflanzen und Orte je Spalte (51 Modelle aus dem MegaKit, Raster mit Zufall, Lichtungen um Orte), `gen::Valley` (Startort, Lager, Steinkreis, Ruine, Brücke), Fluss aus Rauschen mit eingeschnittenem Bett.
- `crates/pack`: glTF → `modelle.bin` (3 Detailstufen, ausgedünnte Blattkarten, Stamm bleibt), Textur-Arrays (Boden: Farbe/Normal+Höhe; Pflanzen: deckend/maskiert), Farb-Pass für die kalte Stimmung.
- Grafik: Triplanar-Boden mit Höhen-Überblendung, 2 Schattenkaskaden (Pflanzen werfen nur bis 100/300 m Schatten), Höhennebel, Wolken, Sterne, Fluss-Wasser, Lagerfeuer (Billboard-Flammen + Funken), kalte Farbkorrektur.

## Aufbau (Innsbruck, Branch `feat/innsbruck-world`)
- `tools/geo_pipeline/build_innsbruck.py`: lädt offline Land-Tirol-DGM und OSM und baut daraus Höhen, Maske, Wasser, POIs und Prüfungen. `welt-pack --nur-gelaende` packt alles in `web/assets/terrain.bin`.
- `shared/geo`: lädt `terrain.bin` (Server, Hauptthread und jeder Worker je einmal). `gen::shape` liest echte Höhen statt Rauschen.
- Die Welt umfasst x, z von 5120 bis 11 264 (Chunks 160 bis 351) und y von 0 bis 2048 m (WY = 64). Welt-y 0 entspricht 520 m ü. A.
- Bitgleich-Abgleich: `Hello.geo` enthält die Prüfsumme `gen::fingerprint`. Der Browser meldet in der Konsole „Geodaten bitgleich mit dem Server“.
- Luftbilder: `?ort=x,z,Höhe,Ziel-x,Ziel-z`.
- Stand, Übergabe und offene Punkte stehen in `MORNING-REPORT.md`.

## Messwerte
Messflug = 60 s Acht (Radius 520 m) 30 m über Grund um den Startort, Kopfloses Chrome 1920×1080, WebGPU, RTX 3070.
Kopfloses Chrome begrenzt auf ~280 Bilder/s, daher zählen die ms-Werte.

| Datum | Stufe | Sicht | CPU/Bild | GPU/Bild | p99 | längstes Bild | Ruckler >33 ms | Chunks / Vierecke |
|---|---|---|---|---|---|---|---|---|
| 03.12.2026 Phase 1 | 2 Ultra | 512 m | 0,35 ms | 0,65 ms | 3,7 ms | 10,7 ms | 0 | 972 / 294k |
| 03.12.2026 Phase 1 | 0 Eco | 256 m | 0,15 ms | 0,24 ms | 3,7 ms | 7,2 ms | 0 | 261 / 85k |
| 03.12.2026 Phase 2 | 0 Eco | 256 m | 0,16 ms | 2,02 ms | 3,7 ms | 1164 ms (Start) | 4 (Start) | 326 / 109k |
| 03.12.2026 Phase 2 | 1 Hoch | 384 m | 0,41 ms | 5,10 ms | 10,8 ms | 14,3 ms | 0 | 634 / 206k |
| 03.12.2026 Phase 2 | 2 Ultra | 512 m | 0,72 ms | 9,12 ms | 17,8 ms | 21,6 ms | 0 | 1067 / 373k |
| 04.12.2026 Innsbruck | 0 Eco | 256 m | 0,23 ms | 0,53 ms | 3,7 ms | 10,7 ms | 0 | 246 / 84k |
| 04.12.2026 Innsbruck | 1 Hoch | 384 m | 0,51 ms | 0,98 ms | 3,7 ms | 14,2 ms | 0 | 513 / 182k |
| 04.12.2026 Innsbruck | 2 Ultra | 512 m | 0,69 ms | 1,50 ms | 3,7 ms | 7,2 ms | 0 | 925 / 312k |
| 04.12.2026 Innsbruck | 3 Extrem | 640 m | 0,84 ms | 2,02 ms | 3,7 ms | 17,8 ms | 0 | 1449 / 463k |

Phase 2: Pflanzen kosten den Großteil (Hoch: 5,5 Mio. Dreiecke im Bild, 2,5 Mio. in den Schatten). Die Eco-Ruckler kamen nur beim Kaltstart direkt nach dem Serverstart.

Innsbruck: Der Messflug kreist um den Hofgarten, also über der Stadt mit wenig Wald. Darum ist er viel billiger als die Waldwerte aus Phase 2. Ein Messflug über dem Wald der Nordkette kommt in Schritt 5.

Budget (PLAN.md): Hauptthread ≤ 6 ms, GPU ≤ 12 ms.

## Phasen (Details, Abnahmen, Regeln: PLAN.md)
- [x] 1 Fundament (03.12.2026; Bilder in `abnahme/phase1/`) · [x] 2 Das erste Tal (03.12.2026; Bilder in `abnahme/phase2/`, Look A/B noch offen: `7-fluss-look-a.jpg` gegen `6-fluss.jpg`) · [ ] 3 Offene Welt · [ ] 4 Sammeln/Craften/Bauen · [ ] 5 Kämpfen/Grind · [ ] 6 Mit Freunden
- Bewusst vereinfacht (mit `ponytail:` im Code): keine Gelände-LOD (Phase 3), ferne Bäume als ausgedünnte Modelle statt Impostor, Pflanzen ohne Sichtkegel-Auswahl, alle geänderten Chunks roh im Server-Speicher, keine Konten.
- Innsbruck-Umbau (`INNSBRUCK-PLAN.md`): Schritte 1–3 sind fertig (04.12.2026, Bilder in `abnahme/innsbruck/`). Schritte 4 (Wald, Wasser, Ruinen, POIs) und 5 (Fernsicht, Nebel, Messflug) sind offen, die Übergabe steht in `MORNING-REPORT.md`.
- Offene Entscheidungen des Users: PLAN.md Abschnitt 8.
