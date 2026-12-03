# „Welt“ – Projektbeschreibung (Stand 03.12.2026)

Diese Beschreibung ist für eine KI gedacht, die ohne Vorwissen in das Projekt einsteigt. Was **gebaut** ist und was erst **geplant** ist, steht jeweils ausdrücklich dabei.

## 1. Kurzfassung

„Welt“ (Arbeitstitel, Name noch offen) ist ein **Survival-Crafting-Spiel in der Ich-Perspektive mit offener Welt**, in der Richtung von *Valheim* und *Enshrouded*.

- Man erkundet, sammelt Rohstoffe, craftet bessere Werkzeuge und Rüstung, baut eine Basis, formt das Gelände und besiegt Bosse, um neue Gebiete freizuschalten.
- Bis zu ~10 Freunde spielen zusammen in einer Welt.
- Das Spiel läuft **im Browser ohne Installation** (WebGPU, Rückfall auf WebGL 2), geschrieben in **Rust → WebAssembly**, mit eigenem Server.
- Das Spiel soll **öffentlich erscheinen, möglicherweise kommerziell**. Das Repo ist bis dahin privat.
- Darum gilt strenge Lizenz-Hygiene: nur Quellen, die kommerziell genutzt werden dürfen (CC0, CC BY, ODbL mit Namensnennung). Keine NC-Lizenzen, keine Google-Daten. Alle Quellen stehen in `LICENSES.md`, die Namensnennung ist im Spiel sichtbar.

## 2. Szenario und Ziel: „Nebel und Herdfeuer“

- **Ausgangslage:** Die Welt ist von grauem, feindseligem Nebel verschluckt. Die Spieler starten an einem fast erloschenen Herdfeuer auf der letzten hellen Lichtung.
- **Wächter und Funken:** In jedem Biom bewacht ein Wächter (der Boss des Bioms) einen Funken. Bringt man den Funken zum Herdfeuer zurück, geschieht dreierlei:
  - der Nebel weicht in der nächsten Region, und neue Biome werden begehbar,
  - Händler und Handwerker ziehen in die Siedlung am Herdfeuer,
  - neue Werkstätten und Materialien werden freigeschaltet.
- **Der Nebel als Grenze:** Er ersetzt unsichtbare Wände. Ohne passende Laterne schadet er dem Spieler. Technisch begrenzt er nebenbei die Sichtweite.
- **Endziel:** den letzten Wächter besiegen, sodass die ganze Karte frei ist.
- **Danach:** schwere Dungeons, seltene Ausrüstung, große Bauprojekte.

**Spielkreislauf:** erkunden → sammeln (Holz, Stein, Erz, Pflanzen) → Werkbank/Schmiede → bessere Werkzeuge und Rüstung → Basis bauen → Biom-Boss → nächstes Biom.

**Fortschritt nach Valheim-Prinzip:** Je weiter vom Start entfernt, desto schwerer.

## 3. Stimmung und Look (verbindlich)

**Gewünscht:** dramatisch, kalt, düster, unangenehm. Konkret:

- entsättigte, kühle Farben,
- dunkles, nasses Gras, Matsch, schwerer Nebel, grauer Himmel,
- **Wärme kommt nur vom Feuer**, das Herdfeuer ist der einzige Trost,
- Winter **matschig, schmutzig und bedrohlich**, kein heller, sauberer Postkarten-Winter.

**Ausdrücklich nicht gewünscht:**

- Hellgrün-Fröhliches,
- bunte Comic-Stilisierung,
- Block-Look wie Minecraft,
- Fotorealismus.

**Stil:** stilisierter Realismus wie Valheim. Die Formen sind einfach, die Wirkung kommt von Licht, Nebel und Wind.

**Grafik-Quellen (alle kommerziell nutzbar, Liste in `LICENSES.md`):**

| Was | Quelle |
|---|---|
| Bäume, Büsche, Steine, Blumen, Gras | Quaternius „Stylized Nature MegaKit“ (glTF). Wird beim Packen abgedunkelt und entsättigt, z. B. rosa Laub zu welkem Oliv, Totholz zu kaltem Grau. |
| Bodentexturen | ambientCG (Gras, Erde, Fels, Matsch, Schnee, Waldboden) |
| Figuren und Animationen (geplant) | Quaternius-Figuren + Universal Animation Library |
| Himmel | selbst berechnet |

**Einheitlicher Farb-Pass:** Alle Quellen laufen durch denselben Farb-Pass, damit der Mix nicht wie Flickwerk wirkt.

**Look-Probe:** Die Variante wird per Screenshot gewählt, die Entscheidung ist noch offen.

- **A:** durchgehend stilisierter Boden
- **B:** realistischere Bodentexturen, Pflanzen aus dem MegaKit

## 4. Welt

### Gelände

- **Voxel-Gelände mit Dichtewerten** (32³-Chunks, beliebig gestapelt). Daraus entsteht eine **glatte Oberfläche** (Surface Nets), keine Treppenstufen.
- **Gelände formen:** Graben und Aufschütten erzeugen weiche Mulden und Hügel (wie Enshrouded).
- **Höhe:** Berge bis ~250 m, darunter Höhlen.
- **Deterministischer Generator:** Die Welt entsteht vollständig aus einem Startwert (Seed). Der Server speichert nur, was Spieler verändert haben. Der Browser kann entfernte Landschaft selbst aus dem Seed berechnen.

### Geplanter Endausbau

- **Größe:** 4 × 4 km zum Start, später erweiterbar ohne Neustart.
- **Generator-Schichten:** Kontinent/Meer, Höhe mit Erosion, Flüsse von den Bergen zum Meer, Seen, Biome, Oberfläche nach Hangneigung und Höhe, wenige große Höhlensysteme mit Erzadern.
- **Biome:** zuerst Wiese (Start), Mischwald und Gebirge; später Sumpf, Heide, Küste/Meer.
- **Orte nach Regeln verteilt:** Steinkreis, Ruine, Wachturm, verlassenes Gehöft, Brücke, Lagerplatz, Höhleneingang, Dungeon (Katakomben), Boss-Altar je Biom, Händlerlager.
  - Bauten wirken verwittert: fehlende Steine, Moos, Ranken.
  - Ziel: Von jedem Punkt aus ist in ~150 m etwas Interessantes zu sehen.
- **Vegetation in Gruppen:** Wald mit Lichtungen, Büsche am Waldrand, Blumen in Flecken, Schilf am Wasser, Geröll an Hängen.

## 5. Spielsysteme (überwiegend geplant)

- **Sammeln:**
  - Bäume fällen, wobei der Baum kippt,
  - Stein und Erz durch weiches Graben abbauen.
- **Craften:** Werkbank und Schmiede, Werkzeug-Stufen.
- **Bauen:** Bauteile mit Einrasten (Wand, Boden, Dach, Treppe, Fenster).
  - Sie liegen auf einem Raster, sehen aber wie Modelle aus.
  - Rastergröße offen: 1 m mit halben Teilen oder 0,5 m.
- **Kampf:**
  - Nahkampf in der Ich-Perspektive: Schlag, Blocken, Ausweichen, Ausdauer,
  - Gegner je Biom mit Animationen, ein Boss je Biom.
- **Mehrspieler:**
  - bis ~10 Spieler pro Welt, Beitritt per Link,
  - Konten mit Name und Passwort oder Einladungslink.
- **Aus dem Vorgängerprojekt übernehmbar** (eine Browser-Voxel-Engine „Campus“, von der „Welt“ abgezweigt ist): Inventar, Gegenstände, Gegner-KI, Kampfwerte, Dungeon-Generator, Chat, Emotes, Wetter.
- **Bewusst nicht im Spiel:** SkyBlock, Hub-Welt, Wirtschaft/Bank/Börse, Minions, Lern-Funktionen.

## 6. Technik

**Rust-Workspace mit diesen Teilen:**

| Teil | Aufgabe |
|---|---|
| `welt-shared` | Voxel-Daten, Gelände-Generator (bitgleich in wasm und nativ), Meshing, Pflanzen-Verteilung, Netzprotokoll |
| `welt-server` | axum/tokio, SQLite. Hält nur veränderte Chunks, 20 Takte/s, verteilt Spielerpositionen und Änderungen. |
| `welt-client` | WebAssembly, wgpu (WebGPU, Rückfall WebGL 2) |
| `welt-worker` | Web Worker: meshen und Pflanzen verteilen im Hintergrund |
| `welt-pack` | Werkzeug, das glTF-Modelle und Texturen offline in kompakte Pakete für den Browser umwandelt (Modelle mit 3 Detailstufen, Textur-Arrays) |

**Grafik-Funktionen (gebaut):**

- HDR, Bloom, Tonemapping, kalte Farbkorrektur, Vignette,
- Boden-Texturen von drei Seiten projiziert (Triplanar) mit weichen Übergängen nach Höhenkarte,
- 2 Schattenkaskaden,
- Höhennebel, berechneter Himmel mit Wolken, Sternen und Sternschnuppen, Tag/Nacht (ein Tag dauert 20 Minuten),
- Wind auf Gras, Büschen und Laub,
- Fluss-Wasser mit Strömung, Spiegelung und Schaum,
- Lagerfeuer mit flackerndem Licht und Funken,
- Qualitätsstufen Eco, Hoch, Ultra, Extrem.

**Leistungsziel:**

- **60 Bilder/s bei 1080p auf Mittelklasse-PCs** (GTX 1660, RX 6600, Laptop-RTX 3050), mindestens 30 auf Eco.
- **Budget pro Bild:** Hauptthread ≤ 6 ms, Grafikkarte ≤ 12 ms.
- **Messung:** Ein fester 60-s-Messflug misst jede Phase. Wird es langsamer als vorher, ist die Phase nicht fertig.

## 7. Arbeitsweise und Phasen

**Regeln:**

- erst ein kleines Tal in Endqualität, dann die große Welt,
- jede Phase endet mit festen Screenshots und einem Messflug als Abnahme,
- keine Platzhalter-Würfel als Fortschritt,
- das Leistungsbudget gilt ab Tag 1.

| Phase | Inhalt | Stand |
|---|---|---|
| 1 Fundament | Voxel-Chunks mit Dichte, Erzeugen bei Bedarf, Meshing im Worker, Laufen/Fliegen/Graben, Leistungsanzeige, Messflug | **fertig** |
| 2 Das erste Tal | 1 km² Wiese und Wald in Endqualität, Look-Probe A/B | **fast fertig** (Details unten) |
| 3 Offene Welt | 4 × 4 km, alle Generator-Schichten, 3 Biome, Seen/Meer, Fernsicht 2 km, Orte, Karte und Kompass | geplant |
| 4 Sammeln, Craften, Bauen | Fällen, Abbauen, Werkbank, Bauteile | geplant |
| 5 Kämpfen und Grind | Nahkampf, Gegner, erster Boss, Werkzeug-Stufen | geplant |
| 6 Mit Freunden | Konten, Welten anlegen, Test mit 4+ Spielern | geplant |

**Phase 2, was gebaut ist:**

- **Das Tal:** ein Tal um den Startort mit Fluss (eingeschnittenes Flussbett, Matschufer), Hügeln, Felsen und Wald. Der Wald besteht aus Laubbäumen, Kiefern, knorrigen und toten Bäumen, dazu Büsche, Farne, Blumen, Gras, Pilze und Kiesel. Schneeflecken sind matschig.
- **Drei Orte:** eine Ruine (gemauerte Quader, Türlücke, Trümmer), ein Steinkreis (11 Menhire, 2 umgestürzt, Altar) und eine Holzbrücke über den Fluss.
- **Das Lager:** ein Lagerplatz mit Feuer und Sitzbalken.
- **Leistung:** Stufe Hoch braucht ~5 ms Grafikkarte pro Bild auf einer RTX 3070. Das reicht für 60 Bilder/s auf Mittelklasse.

**Phase 2, was noch offen ist:**

- Entscheidung Look A/B,
- STATE.md nachtragen,
- Commit und Push.

**Bewusste Vereinfachungen bis Phase 3:**

- Ferne Bäume sind ausgedünnte Modelle statt Bild-Karten (Impostor).
- Pflanzen werden noch nicht nach Sichtkegel aussortiert.

## 8. Offene Entscheidungen

1. Ist die Weltgröße 4 × 4 km zum Start in Ordnung?
2. Bau-Raster: 1 m oder 0,5 m?
3. Reichen bis zu 10 Spieler pro Welt?
4. Look-Variante A oder B?
5. Name des Spiels?

Nicht festgelegt sind außerdem Gegnerarten, Boss-Namen, Rezepte, Materialstufen und die Geschichte über die Grundidee hinaus. Wer dazu Vorschläge macht, sollte sie als Vorschläge kennzeichnen.

## 9. Hinweise für eine KI, die daran mitarbeitet

- **Stimmung:** Die kalte, düstere Stimmung ist eine feste Vorgabe. Keine fröhlicheren, bunteren Varianten vorschlagen.
- **Lizenzen:** nur kommerziell nutzbare Quellen (CC0, CC BY, ODbL), jede neue Quelle sofort in `LICENSES.md` und, falls nötig, in die Namensnennung im Spiel. Keine NC-Lizenzen, keine Google-Daten.
- **Leistung:** Jede Idee braucht einen Blick aufs Leistungsbudget. Browser-Speicher unter 1,5 GB pro Tab.
- **Gelände:** Es ist glatt (Dichte-Voxel), nicht blockig. Pflanzen, Bäume und Steine sind Modelle, nie Blöcke.
- **Spielziel:** „Nebel und Herdfeuer“ ist das Ziel des Spiels. Neue Systeme sollten sich daran anbinden (Nebel als Grenze, Funken als Fortschritt, Siedlung am Herdfeuer).
