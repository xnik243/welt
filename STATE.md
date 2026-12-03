# Welt – Stand (Arbeitstitel)

Eigenes Spiel, abgezweigt von Campus am 03.12.2026 (Kopie von `Z:\workflow\campus`, danach getrennt).
Campus wird von hier aus NIE geändert, nichts geht auf den Lernhelfer-Server. Privates Repo, nicht veröffentlichen.
Ziel: Ich-Perspektive, offene Welt, bauen, grinden, mit Freunden (Richtung Valheim/Enshrouded), auf Leistung ausgelegt.

## Lokal starten (PC: Ryzen 7 5800X3D, 32 GB, RTX 3070)
- Bauen: `./build.sh` (Git Bash) = Server (release) + Browser-Teile (wasm) nach `web/pkg`.
- Starten: `target/release/welt-server.exe` → http://127.0.0.1:8095/ (Vorschau: launch.json „welt“). Umgebung: `WELT_PORT`, `WELT_DB` (welt.db), `WELT_WEB` (web).
- Adresse: `?stufe=0..3` (Eco, Hoch, Ultra = Vorgabe, Extrem), `?messflug` (60-s-Messung, Ergebnis in Bildmitte + Konsole).
- Steuerung: Klicken, WASD, Shift rennen, Leertaste springen, F fliegen (Leertaste/C), links graben, rechts aufschütten, F3 Leistung.
- Keine Konten (Server hört nur auf 127.0.0.1); Anmeldung kommt in Phase 6.
- Messen ohne sichtbares Fenster: `werkzeug/messflug.sh [stufe]`, Bilder: `werkzeug/bild.mjs` (kopfloses Chrome).
- Tests: `cargo test` (shared + server) und `cargo test -p welt-client` (Physik, Uniform-Belegung).
- Shader prüfen: `cat common.wgsl scene.wgsl > x.wgsl && naga x.wgsl` (einzeln fehlen die gemeinsamen Teile).
- Windows: intelligente App-Steuerung ist aus (User, 03.12.2026), sonst blockiert sie Rusts Build-Skripte.
- Alte Campus-Unterlagen: `alt-campus/`; alter Code (Inventar, Mobs, Dungeons) in der Git-Geschichte vor Phase 1.

## Aufbau (Phase 1)
- `crates/shared`: `vox` (32³-Chunks, Dichte + Material, RLE, Kugel-Werkzeug), `gen` (Höhe aus Seed, bitgleich wasm/nativ), `mesh` (Surface Nets, Spalten-Auftrag für Worker), `proto` (Nachrichten).
- `crates/server`: hält nur geänderte Chunks (SQLite, alle 30 s + beim Beenden), 20-Hz-Takt, Startort mit Bergblick.
- `crates/worker`: Web Worker meshed ganze Spalten. `crates/client`: Streaming nach Nähe, Laufen/Fliegen, Graben, Renderer (wgpu, WebGPU/WebGL 2), Leistungsanzeige, Messflug.

## Messwerte
Messflug = 60 s Acht (Radius 520 m) 30 m über Grund um den Startort, Kopfloses Chrome 1920×1080, WebGPU, RTX 3070.
Kopfloses Chrome begrenzt auf ~280 Bilder/s, daher zählen die ms-Werte.

| Datum | Stufe | Sicht | CPU/Bild | GPU/Bild | p99 | längstes Bild | Ruckler >33 ms | Chunks / Vierecke |
|---|---|---|---|---|---|---|---|---|
| 03.12.2026 Phase 1 | 2 Ultra | 512 m | 0,35 ms | 0,65 ms | 3,7 ms | 10,7 ms | 0 | 972 / 294k |
| 03.12.2026 Phase 1 | 0 Eco | 256 m | 0,15 ms | 0,24 ms | 3,7 ms | 7,2 ms | 0 | 261 / 85k |

Budget (PLAN.md): Hauptthread ≤ 6 ms, GPU ≤ 12 ms.

## Phasen (Details, Abnahmen, Regeln: PLAN.md)
- [x] 1 Fundament (03.12.2026; Bilder in `abnahme/phase1/`) · [ ] 2 Das erste Tal (Look-Probe) · [ ] 3 Offene Welt · [ ] 4 Sammeln/Craften/Bauen · [ ] 5 Kämpfen/Grind · [ ] 6 Mit Freunden
- Bewusst vereinfacht (mit `ponytail:` im Code): Gelände nur Farbe + Rauschen (Texturen Phase 2), keine LOD (Phase 3), alle geänderten Chunks roh im Server-Speicher, keine Konten.
- Offene Entscheidungen des Users: PLAN.md Abschnitt 8.
