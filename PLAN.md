# Welt – Plan (Stand 03.12.2026)

Arbeitstitel „Welt“. Ich-Perspektive, offene Welt, sammeln, craften, bauen, kämpfen, mit Freunden.
Richtung Valheim/Enshrouded, läuft im Browser (WebGPU), gebaut in Rust auf der Campus-Engine.

---

## 0. Lehren aus Campus

| Was beim Campus-Start schlecht war | Was hier anders läuft |
|---|---|
| Flachwelt ohne Strukturen | Gelände aus mehreren Schichten (Berge, Täler, Flüsse) plus von Hand gebaute Orte, die nach Regeln verteilt werden |
| Blumen waren ganze Blöcke | Pflanzen, Bäume und Steine sind nie Blöcke, sondern Modelle oder Grashalm-Geometrie |
| Grafik kam zuletzt | Der Look wird in Phase 2 an einem kleinen Tal festgelegt, bevor die Welt groß wird |
| Texturen flimmerten (keine Mipmaps) | Mipmaps und Kantenglättung von Anfang an |

**Vier Regeln für jede Phase:**
1. **Erst ein Tal in Endqualität, dann die große Welt.** Kein „wir machen es später schön“.
2. **Jede Phase endet mit einer Abnahme:** feste Screenshots und ein Messflug (Bilder/s). Du entscheidest, ob es weitergeht.
3. **Du bekommst keine Screenshots mit Platzhalter-Würfeln** als Fortschritt.
4. **Das Leistungsbudget gilt ab Tag 1.** Wird ein Messflug langsamer als vorher, ist die Phase nicht fertig.

---

## 1. Zielbild

- Offene Welt mit **4 × 4 km** zum Start (später erweiterbar, ohne die Welt neu anzufangen).
- **Biome mit Fortschritt** (Valheim-Prinzip): Je weiter weg vom Start, desto schwerer. Jedes Biom hat einen Boss, der das nächste freischaltet.
- **Bauen** mit Bauteilen (Wand, Boden, Dach, Treppe, Fenster), **Gelände formen** durch weiches Graben und Aufschütten.
- **Bis zu ~10 Freunde pro Welt**, im Browser über einen Link, ohne Installation.
- **60 Bilder/s bei 1080p auf Mittelklasse-PCs**, auf deinem PC deutlich mehr.

---

## 2. Look

**Richtung: stilisierter Realismus wie Valheim, Stimmung kalt, düster, unangenehm** (User 03.12.2026: kein Hellgrün-Fröhlich; Winter matschig, schmutzig, bedrohlich statt Postkarte). Entsättigte kühle Farben, nasses dunkles Gras, schwerer Nebel, grauer Himmel; Wärme nur vom Feuer. Einfache Formen, aber starkes Licht, Nebel, Wind. Weder fotorealistisch noch Block-Look.

| Element | Quelle | Lizenz |
|---|---|---|
| Bäume, Büsche, Steine, Blumen, Gras | Quaternius **Stylized Nature MegaKit** (116 Modelle, glTF) | CC0 |
| Bodentexturen (Gras, Erde, Fels, Sand, Schnee) | **ambientCG**, verkleinert und farblich angeglichen | CC0 |
| Figuren und Animationen | Quaternius-Figuren + **Universal Animation Library 1 und 2** (Laufen, Nahkampf, Sammeln, gleiches Skelett) | CC0 |
| Gebäude-Bauteile | eigene Modelle per Blender-Skript, ergänzt um KayKit/Quaternius-Teile | CC0 |
| Himmel | berechnet (Atmosphäre, Sonne, Mond, Wolken) | eigener Code |

**Damit der Mix nicht wie Flickwerk aussieht:** Alle Modelle und Texturen laufen durch einen gemeinsamen Farb-Pass (eine Palette je Biom, einheitliche Rauheit).

**Entscheidung in Phase 2 (Look-Probe):** Dasselbe Tal in zwei Varianten, du wählst per Screenshot.
- A: durchgehend stilisiert, der Boden in der Machart des MegaKit
- B: realistischere Bodentexturen von ambientCG, Pflanzen aus dem MegaKit

---

## 3. Karte und Welt

### 3.1 Technischer Aufbau

Heute (Campus): Säulen aus 16×16×64 Blöcken, höchstens 1024 Blöcke Weltbreite, Höhe nur 64, die ganze Welt beim Start im Speicher.

Neu:
- **Würfel-Abschnitte (Chunks) mit 32×32×32 Blöcken**, beliebig gestapelt. Damit gibt es keine Höhengrenze: Berge bis ~250 m, Höhlen darunter.
- **Gelände speichert pro Zelle Material + Dichte.** Daraus entsteht eine glatte Oberfläche (Surface Nets) statt Treppenstufen. Graben und Aufschütten verändern die Dichte, so entstehen weiche Mulden und Hügel wie in Enshrouded.
- **Gebautes bleibt auf dem Raster, sieht aber aus wie Modelle** (Wand, Balken, Dach). Das gibt es in Campus schon als Teilblöcke (shape.rs) und wird ausgebaut.
- **Eckpunkte relativ zum Chunk** statt zur Welt. Das hebt die 1024-Block-Grenze auf.
- **Der Server erzeugt Chunks erst bei Bedarf** aus dem Startwert (Seed) und speichert nur, was Spieler verändert haben.
- **Fernsicht ohne Netzlast:** Der Browser rechnet die entfernte Landschaft selbst aus dem Seed, in groben Stufen bis 2–3 km. Der gleiche Generator liegt im gemeinsamen Crate. Nur der Nahbereich (~200 m) kommt mit allen Änderungen vom Server.

### 3.2 Gelände-Generator (deterministisch aus dem Seed)

1. **Kontinent:** wo Land ist und wo Meer, mit Küstenlinien.
2. **Höhe:** Hügel plus Bergkämme, dazu eine Erosions-Glättung, damit Täler entstehen.
3. **Flüsse:** fließen von den Bergen zum Meer (einmal für die ganze Karte auf grobem Raster vorberechnet), Seen in Senken.
4. **Biome** aus Höhe, Feuchte, Temperatur und Entfernung vom Start.
5. **Oberfläche** nach Hangneigung (steil = Fels), Höhe (Schnee) und Biom.
6. **Höhlen:** wenige, große Höhlensysteme mit Erzadern, kein Löcher-Käse.

Biome: zuerst **Wiese** (Start), dann **Mischwald** und **Gebirge**. Später Sumpf, Heide und Küste/Meer.

### 3.3 Orte und Vegetation (gegen die leere Welt)

- **Verteilung nach Regeln** statt reinem Zufall: Mindestabstände zwischen Orten, Ruinen auf Hügeln, Brücken über Flüsse, Gehöfte an flachen Ufern.
- **Ortsarten:** Steinkreis, Ruine, Wachturm, verlassenes Gehöft, Brücke, Lagerplatz, Höhleneingang, Dungeon (Katakomben-Generator aus Campus), Boss-Altar je Biom, Händlerlager.
- **Verwitterung:** Bauten bekommen fehlende Steine, Moos und Ranken, damit sie nicht frisch aus dem Baukasten wirken.
- **Dichte-Ziel:** Von jedem Punkt aus ist in ~150 m etwas Interessantes zu sehen.
- **Vegetation in Gruppen:** Wald mit Lichtungen, Büsche am Waldrand, Blumen in Flecken, Schilf am Wasser, Geröll an Hängen.

---

## 4. Grafik

**Aus Campus übernommen:** HDR, Bloom, Tonemapping, Nebel, Wasserspiegelung, 32 Punktlichter, Qualitätsstufen, WebGPU mit Rückfall auf WebGL 2.

**Neu oder umgebaut:**
1. **Boden-Shader:** Texturen von drei Seiten projiziert (Triplanar), damit Hänge nicht verzerren. Weiche Übergänge zwischen Materialien, alle Bodentexturen in einem Texture-Array, Mipmaps und anisotrope Filterung.
2. **Schatten in 3–4 Kaskaden** statt einer Karte, damit sie auch in der Ferne da und scharf sind.
3. **Licht:** Atmosphären-Himmel, Luftperspektive (die Ferne wird bläulich), Höhennebel, Sonnenstrahlen. Tag/Nacht mit eigener Farbstimmung je Biom, flackernde Fackeln und Lagerfeuer.
4. **Umgebungsverdeckung (GTAO)** auf den höheren Stufen.
5. **Vegetation:** Gras als GPU-Büschel bis ~60 m. Ein gemeinsames Windfeld bewegt Gras, Büsche und Baumkronen. Bäume in 3 Detailstufen, in der Ferne als Bild-Karte (Impostor).
6. **Wasser:** Flüsse mit Fließrichtung, Seen, Meer mit Wellen und Uferschaum.
7. **Figuren:** glTF-Modelle mit Skelett-Animation auf der GPU. In der Ich-Perspektive siehst du Arme und Werkzeug, die nicht in Wände ragen.
8. **Partikel und Wetter:** Staub, Funken, fallende Blätter, Regen, Schnee.
9. **Kantenglättung (TAA)** gegen flimmernde Vegetation.

---

## 5. Leistung

**Ziel:** 60 Bilder/s bei 1080p auf Mittelklasse (GTX 1660, RX 6600, Laptop-RTX 3050), mindestens 30 auf der Stufe Eco für schwache Laptops.
**Budget pro Bild (16,6 ms):** Hauptthread im Browser höchstens 6 ms, Grafikkarte höchstens 12 ms.

1. **Erst messen:** Eine Leistungsanzeige zeigt die Zeit pro Render-Durchgang (Zeitmessung auf der GPU). Dazu kommt ein **fester Messflug** (60 s Kamerafahrt). Die Werte jeder Phase stehen in STATE.md.
2. **Meshing in Hintergrund-Threads (Web Worker)** statt im Hauptthread wie heute, damit es beim Laufen nicht ruckelt.
3. **Wenige Zeichenaufrufe:** Chunks teilen sich große Puffer, gezeichnet wird indirekt über WebGPU.
4. **Nur zeichnen, was sichtbar ist:** Sichtkegel (gibt es), später Verdeckung (Hi-Z), Reichweite je Objektart.
5. **Detailstufen (LOD) für alles:** Gelände in Ringen, Bäume in 3 Stufen plus Bild-Karte, Gras wird nach hinten dünner, kleine Objekte nur in den nahen Schattenkaskaden.
6. **Kompakter Speicher:** Chunks mit Palette und Lauflänge, ganz leere oder ganz volle Chunks als 1 Byte.
7. **GPU-komprimierte Texturen (BC7 auf PCs),** Erstladen unter 60 MB, danach aus dem Cache.
8. **Netz:** nur Änderungen und nur Dinge in Reichweite, 20 Takte/s (heute 10) mit Vorhersage im Browser.
9. **Server:** Chunks auf mehreren Threads erzeugen, nur Geändertes speichern. Ziel: 10 Spieler auf 2 Kernen.
10. **Qualitätsstufen ausbauen:** Sichtweite, Grasdichte, Schatten, Kaskaden, AO, Render-Auflösung.

---

## 6. Spielablauf (Details in Phase 5)

**Ziel (vom User am 03.12.2026 gewählt): Nebel und Herdfeuer.** Die Welt ist von grauem Nebel verschluckt. Die Spieler starten an einem fast erloschenen Herdfeuer auf der letzten hellen Lichtung. In jedem Biom bewacht ein Wächter einen Funken. Bringt man ihn zurück, weicht der Nebel in der nächsten Region, neue Biome werden begehbar, Händler und Handwerker ziehen in die Siedlung, neue Werkstätten und Materialien werden frei. Der Nebel ersetzt unsichtbare Wände (ohne passende Laterne schadet er) und spart Zeichenweite. Endziel: letzter Wächter, ganze Karte frei; danach schwere Dungeons, seltene Ausrüstung, große Bauprojekte.

**Kreislauf:** erkunden → sammeln (Holz, Stein, Erz, Pflanzen) → Werkbank/Schmiede → bessere Werkzeuge und Rüstung → Basis bauen → Biom-Boss → nächstes Biom.

- **Übernehmen aus Campus:** Inventar, Gegenstände, Gegner-KI, Kampfwerte, Dungeon-Generator, Chat, Emotes, Wetter.
- **Raus:** SkyBlock, Hub, Wirtschaft/Bank/Börse, Minions, Lern-Duell, Lernhelfer-Anbindung.

---

## 7. Phasen

| Phase | Inhalt | Abnahme (was du bekommst) | Umfang |
|---|---|---|---|
| **1 Fundament** | Campus-Teile raus, Crates umbenennen. 32³-Chunks mit Dichte, Erzeugen bei Bedarf, nur Änderungen speichern, Meshing im Worker. Leistungsanzeige und Messflug. | Unsichtbare Arbeit: Du läufst ruckelfrei durch eine glatte Hügel-Testlandschaft, die Messwerte stehen fest. Noch keine Grafik-Abnahme. | 2–3 Sitzungen |
| **2 Das erste Tal** | 1 km² Wiese und Wald in Endqualität: Fluss, Hügel, Felsen, Bäume, Büsche, Blumen, Gras mit Wind, Triplanar-Boden, Kaskadenschatten, Himmel, Nebel, Tag/Nacht, 2–3 Orte (Ruine, Steinkreis, Brücke). Look-Probe A/B. | 6 feste Screenshots (Morgen, Mittag, Abend, Nacht am Lagerfeuer, im Wald, am Fluss), die wie ein echtes Spiel aussehen. 60 Bilder/s auf Stufe Hoch für Mittelklasse. | 3–5 Sitzungen |
| **3 Offene Welt** | 4×4 km, alle Generator-Schichten, 3 Biome, Flüsse, Seen und Meer, Fernsicht, Verteilung der Orte, Karte (M) und Kompass. | Vom Berg aus 2 km weit sehen, überall Orte. Messflug über die ganze Karte ohne Hänger. | 3–4 Sitzungen |
| **4 Sammeln, Craften, Bauen** | Bäume fällen (der Baum kippt), Stein und Erz abbauen (weiches Graben), Werkbank, Bauteile mit Einrasten. | Eine Hütte aus selbst gesammeltem Holz in 15 Minuten Spielzeit. | 3–4 Sitzungen |
| **5 Kämpfen und Grind** | Nahkampf aus der Ich-Perspektive (Schlag, Blocken, Ausweichen, Ausdauer), Gegner je Biom mit Animationen, erster Boss, Werkzeug-Stufen. | Ein Abend mit der vollen Schleife: sammeln → ausrüsten → Boss. | 3–5 Sitzungen |
| **6 Mit Freunden** | Konten (Name und Passwort oder Einladungslink), Welten anlegen, Server für Freunde, Test mit 4+ Spielern gleichzeitig. | Du und ein Freund spielt gleichzeitig, ohne dass etwas auseinanderläuft. | 2–3 Sitzungen |

**Insgesamt grob 16–24 Sitzungen.** Jede Sitzung endet mit aktualisierter STATE.md, Messflug und einem Push ins private Repo. Screenshots für die Abnahme liegen in `abnahme/phaseN/`.

---

## 8. Entscheidungen von dir

1. **Weltgröße 4 × 4 km zum Start.** Okay so? Valheim ist deutlich größer, das geht später ohne Neustart.
2. **Bau-Raster:** 1 m mit halben Teilen (einfacher, meine Empfehlung) oder 0,5 m (feiner wie Enshrouded, mehr Speicher).
3. **Bis zu 10 Spieler pro Welt.** Reicht das?
4. **Look-Variante A oder B:** entscheidest du in Phase 2 anhand der Screenshots.
5. **Name des Spiels:** irgendwann; bis dahin heißt alles „welt“.

## 9. Risiken

- **Browser:** Firefox unter Linux und Android hat WebGPU noch nicht vollständig. Dort gibt es WebGL 2 mit weniger Effekten. Der Speicher pro Browser-Tab ist begrenzt, das Ziel ist unter 1,5 GB.
- **Gratis-Grafiken aus verschiedenen Quellen:** Ohne den Farb-Pass passen sie nicht zusammen. Darum ist der Farb-Pass fester Teil von Phase 2.
- **Ich kann nicht „hinschauen“ wie ein Grafiker,** sondern prüfe über Screenshots im Browser. Die Abnahme-Screenshots sind darum Pflicht und gehen an dich.
- **Umfang:** Das ist ein großes Projekt. Nach Phase 2 weißt du, ob dir der Look gefällt, bevor die meiste Arbeit drinsteckt.
