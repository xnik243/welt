# Welt – Stand (Arbeitstitel)

Eigenes Spiel, abgezweigt von Campus am 03.12.2026 (Kopie von `Z:\workflow\campus`, danach getrennt).
Campus wird von hier aus NIE geändert, nichts geht auf den Lernhelfer-Server. Privates Repo, nicht veröffentlichen.
Ziel: Ich-Perspektive, offene Welt, bauen, grinden, mit Freunden (Richtung Valheim/Enshrouded), auf Leistung ausgelegt.

## Lokal starten (PC: Ryzen 7 5800X3D, 32 GB, RTX 3070)
- Browser-Teil: `cargo build --release -p campus-client --target wasm32-unknown-unknown`, dann
  `wasm-bindgen --target web --no-typescript --out-dir web/pkg target/wasm32-unknown-unknown/release/campus_client.wasm`
- Server: `cargo run --release -p campus-server` → http://127.0.0.1:8095/campus/ (Vorschau: launch.json „welt“ in Z:\workflow\.claude)
- Windows: intelligente App-Steuerung ist aus (User, 03.12.2026), sonst blockiert sie Rusts Build-Skripte.
- Testmodus: `CAMPUS_LH=lokal` (Vorgabe) = keine Anmeldung, Name aus Cookie `lh` (nur Buchstaben/Ziffern), sonst „Spieler“.
- Shader prüfen: `naga crates/client/src/shaders/scene.wgsl` (naga-cli).
- Alte Campus-Unterlagen: `alt-campus/` (Verträge, Spec, alter Stand).

## Stufen
- [ ] 1 Kern: große Welt mit Nachladen, Gelände-Generator (Biome, Berge), SkyBlock/Hub/Lern-Duell raus, echte Konten, Freunde per Link
- [ ] 2 Look: glattes Gelände, Modelle (CC0), Licht Richtung Valheim
- [ ] 3 Grind: Rohstoffe, Crafting-Stufen, Gegner, Bosse
