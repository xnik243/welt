//! Zentrale Stellschrauben für Darstellung, LOD und Sichtkegel je Qualitätsstufe (0 Eco, 1 Hoch, 2 Ultra, 3 Extrem).
//! Ein: Stufe. Aus: `RenderLodConfig` je Stufe und globale Konstanten (Kamera, Sichtkegel-Rand, Schatten, Nebel).
//! Tuning: NUR hier ändern (Sichtweiten, Impostor-Schwelle, Fernsicht, Nebelkurve); alle Module lesen von hier.
//! Leistung: reine Konstanten. Faustregel: Sichtweite (`radius`) kostet CPU (Meshing) und GPU, `imp_dist` GPU (Dreiecke), `far_dist` fast nichts.

/// Einstellungen einer Qualitätsstufe.
pub struct RenderLodConfig {
    /// Sichtweite der Voxel-Chunks in Chunks (32 m).
    pub radius: i32,
    /// Faktor auf die Sichtweite von Kleinzeug (Gras, Kraut, Kiesel).
    pub small_q: f32,
    /// Ab hier (m) zeichnen Bäume als Impostor statt als Modell; Überblendbreite (m) zu beiden Seiten.
    pub imp_dist: f32,
    pub imp_fade: f32,
    /// Fernsicht-Gelände bis (m); dahinter nur Nebel und Himmel.
    pub far_dist: f32,
    /// Ruinen mit Fensteröffnungen und Kronen bis (m), dahinter eine Platte je Wand.
    pub ruin_near: f32,
}

pub const TIERS: [RenderLodConfig; 4] = [
    RenderLodConfig { radius: 8, small_q: 0.5, imp_dist: 90.0, imp_fade: 12.0, far_dist: 3000.0, ruin_near: 90.0 },
    RenderLodConfig { radius: 12, small_q: 0.75, imp_dist: 140.0, imp_fade: 16.0, far_dist: 5000.0, ruin_near: 130.0 },
    RenderLodConfig { radius: 16, small_q: 1.0, imp_dist: 190.0, imp_fade: 20.0, far_dist: 7000.0, ruin_near: 170.0 },
    RenderLodConfig { radius: 20, small_q: 1.3, imp_dist: 240.0, imp_fade: 24.0, far_dist: 9000.0, ruin_near: 220.0 },
];

pub fn tier(t: u8) -> &'static RenderLodConfig {
    &TIERS[t.min(3) as usize]
}

/// Senkrechter Bildwinkel (Grad) und Nahebene (m) der Kamera.
pub const FOV_Y_DEG: f32 = 70.0;
pub const NEAR: f32 = 0.12;

/// Sichtkegel-Rand (Radiant): so weit darf der Blick wandern, bevor die Pflanzenliste neu gebaut werden muss.
pub const CULL_MARGIN: f32 = 0.30;
/// Spalten näher als das (m) kommen immer in die Liste: Schattenwerfer hinter und neben der Kamera.
pub const CULL_ALWAYS: f32 = 100.0;
/// Pflanzenliste neu bauen ab dieser Bewegung (m).
pub const REBUILD_MOVE: f32 = 6.0;
/// Aufschlag auf die Spalten-Hüllkörper: Überhang (Kronen, Gebäude über die Spalte hinaus) und Höhe (Bäume, Türme).
pub const COL_PAD_XZ: f32 = 32.0;
pub const COL_PAD_Y: f32 = 70.0;

/// Halbe Breite der Schatten-Kaskaden in m (nah, fern); Schatten bleiben auf Nah- und Mittelbereich.
pub const SHADOW_R: [f32; 2] = [40.0, 220.0];
/// Pflanzen werfen nur bis hierher Schatten (nahe, ferne Kaskade); Rand für 6 m Bewegung und lange Abendschatten.
pub const SH_BAND: [f32; 2] = [100.0, 300.0];
/// Kollision mit Stadt-Quadern: Liste der Quader im Umkreis (m), neu ab Bewegung (m).
pub const BOX_NEAR: f32 = 14.0;
pub const BOX_MOVE: f32 = 4.0;
/// Kleinzeug (Gras, Kraut) höchstens so weit (m), mal `small_q`.
pub const SMALL_MAX: f32 = 55.0 * 1.3;

/// Benannte Orte für `?ort=` und die Abnahme-Bilder: x, z, Höhe über Boden, Ziel-x, Ziel-z (Welt-Meter, Werte aus der Geo-Pipeline).
pub const ORTE: &[(&str, [f32; 5])] = &[
    ("innbruecke", [8075.0, 8235.0, 3.0, 7985.0, 8150.0]),
    ("altstadt", [8205.0, 8275.0, 1.7, 8202.0, 8198.0]),
    ("mts", [8333.0, 8895.0, 2.5, 8200.0, 5600.0]),
    ("bergisel", [8640.0, 10330.0, 75.0, 8725.0, 10598.0]),
    ("hungerburg", [8480.0, 6390.0, 3.0, 8250.0, 8300.0]),
    ("nordkette", [8457.0, 7990.0, 2.0, 8350.0, 5400.0]),
    ("sillschlucht", [8890.0, 9900.0, 25.0, 8890.0, 10250.0]),
    ("ueberblick", [8900.0, 9300.0, 350.0, 8200.0, 7600.0]),
];

/// Karte (Taste M): Rechtsklick oder Ortsliste versetzt den Spieler dorthin.
pub const ALLOW_MAP_TELEPORT: bool = true;

/// Höhennebel: Talboden (Welt-y, Inn ~570 m ü. A.), Abnahme je m Höhe, Dichte je m am Talboden (Tag, Zuschlag morgens, Zuschlag nachts).
/// Kalibriert für die Fernsicht: 300 m im Tal ~40 % Nebel, 1,5 km fast zu, Nordkette-Gipfel aus 4 km noch als Umriss.
pub const FOG_BASE_Y: f32 = 50.0;
pub const FOG_K: f32 = 1.0 / 140.0;
pub const FOG_DAY: f32 = 0.0018;
pub const FOG_MORNING: f32 = 0.004;
pub const FOG_NIGHT: f32 = 0.0015;
