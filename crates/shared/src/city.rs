//! Innsbruck-Stadt aus terrain.bin (Block 6): Gebäude-Grundrisse (Ruinen), Linien (Innmauer, Viadukte, Standseilbahn, Brücken), Wahrzeichen.
//! Ein: Bytes, die welt-pack (crates/pack/src/stadt.rs) schreibt. Aus: `City` mit Spalten-Index (Gebäude nach Schwerpunkt, Linien in
//! Stücken ≤ PIECE m) und begehbaren Brückenfahrbahnen `deck(x, z)` (Teil des Generators: nur Grundrechenarten und sqrt, bitgleich).
//! Format (LE): u32 nb; je Gebäude u8 Zone (0 außen, 1 Kern, 2 Mariahilf, 3 Altstadt), u8 Geschosse, u16 n, n × (u16 qx, u16 qz);
//!   u32 nl; je Linie u8 Art (LINE_*), u8 Breite·4, u16 n, n × (u16 qx, u16 qz, u16 qy); u32 nh; je Wahrzeichen u8 Schlüssel (HERO_KEYS),
//!   f32 x, z, Drehung, Länge, Breite, Boden-y, u16 n, n × (u16 qx, u16 qz). qx = (x − x0)·Q, qy = Welt-y·QY. Leistung: `deck` über 16-m-Zellen.
use std::collections::HashMap;

pub const Q: f32 = 10.0;
pub const QY: f32 = 32.0;
pub const HERO_KEYS: [&str; 6] = ["triumphpforte", "annasaeule", "stadtturm", "goldenes_dachl", "dom", "bergisel"];
pub const INNMAUER: u8 = 0;
pub const VIADUKT: u8 = 1;
pub const SEILBAHN: u8 = 2;
pub const STRASSE: u8 = 3;
pub const FUSS: u8 = 4;
/// Länge der Linienstücke (m) und Zellgröße des Fahrbahn-Index.
const PIECE: f32 = 16.0;
const CELL: f32 = 16.0;
/// Dicke der begehbaren Fahrbahn (m).
pub const DECK_T: f32 = 1.4;

pub struct Building {
    pub zone: u8,
    pub levels: u8,
    pub pts: Vec<[f32; 2]>,
}

pub struct Line {
    pub kind: u8,
    pub w: f32,
    /// x, Welt-y (Fahrbahn; Innmauer 0), z
    pub pts: Vec<[f32; 3]>,
}

pub struct Hero {
    pub key: u8,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub len: f32,
    pub wid: f32,
    pub y: f32,
    pub outline: Vec<[f32; 2]>,
}

/// Stück einer Linie: Linie, Anfang, Ende (x, y, z).
pub struct Piece {
    pub line: u32,
    pub a: [f32; 3],
    pub b: [f32; 3],
}

#[derive(Default)]
pub struct City {
    pub buildings: Vec<Building>,
    pub lines: Vec<Line>,
    pub heroes: Vec<Hero>,
    pub pieces: Vec<Piece>,
    /// Chunk-Spalte → (Gebäude, Linienstücke), die dort gebaut werden
    by_col: HashMap<[i32; 2], (Vec<u32>, Vec<u32>)>,
    /// 16-m-Zelle → begehbare Linienstücke (Straßen-, Fußbrücken, Standseilbahn)
    decks: HashMap<[i32; 2], Vec<u32>>,
}

pub fn walkable(kind: u8) -> bool {
    matches!(kind, SEILBAHN | STRASSE | FUSS)
}

pub fn parse(b: &[u8], x0: f32, z0: f32) -> Result<City, String> {
    let mut o = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let s = b.get(o..o + n).ok_or("Stadt-Block zu kurz")?;
        o += n;
        Ok(s)
    };
    macro_rules! rd {
        (u8) => {
            take(1)?[0]
        };
        (u16) => {
            u16::from_le_bytes(take(2)?.try_into().unwrap())
        };
        (u32) => {
            u32::from_le_bytes(take(4)?.try_into().unwrap())
        };
        (f32) => {
            f32::from_le_bytes(take(4)?.try_into().unwrap())
        };
    }
    let mut c = City::default();
    for _ in 0..rd!(u32) {
        let (zone, levels, n) = (rd!(u8), rd!(u8), rd!(u16));
        let mut pts = Vec::with_capacity(n as usize);
        for _ in 0..n {
            pts.push([x0 + rd!(u16) as f32 / Q, z0 + rd!(u16) as f32 / Q]);
        }
        c.buildings.push(Building { zone, levels, pts });
    }
    for _ in 0..rd!(u32) {
        let (kind, w, n) = (rd!(u8), rd!(u8) as f32 / 4.0, rd!(u16));
        let mut pts = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let (x, z, y) = (rd!(u16), rd!(u16), rd!(u16));
            pts.push([x0 + x as f32 / Q, y as f32 / QY, z0 + z as f32 / Q]);
        }
        c.lines.push(Line { kind, w, pts });
    }
    for _ in 0..rd!(u32) {
        let key = rd!(u8);
        let v = [rd!(f32), rd!(f32), rd!(f32), rd!(f32), rd!(f32), rd!(f32)];
        let mut outline = Vec::new();
        for _ in 0..rd!(u16) {
            outline.push([x0 + rd!(u16) as f32 / Q, z0 + rd!(u16) as f32 / Q]);
        }
        c.heroes.push(Hero { key, x: v[0], z: v[1], yaw: v[2], len: v[3], wid: v[4], y: v[5], outline });
    }
    c.index();
    Ok(c)
}

fn col_of(x: f32, z: f32) -> [i32; 2] {
    let cs = crate::vox::CS as f32;
    [(x / cs).floor() as i32, (z / cs).floor() as i32]
}

impl City {
    fn index(&mut self) {
        for (i, b) in self.buildings.iter().enumerate() {
            let n = b.pts.len() as f32;
            let (sx, sz) = b.pts.iter().fold((0.0, 0.0), |(a, c), p| (a + p[0], c + p[1]));
            self.by_col.entry(col_of(sx / n, sz / n)).or_default().0.push(i as u32);
        }
        for (li, l) in self.lines.iter().enumerate() {
            for w in l.pts.windows(2) {
                let (a, b) = (w[0], w[1]);
                let len = ((b[0] - a[0]) * (b[0] - a[0]) + (b[2] - a[2]) * (b[2] - a[2])).sqrt();
                let k = (len / PIECE).ceil().max(1.0) as usize;
                for s in 0..k {
                    let (t0, t1) = (s as f32 / k as f32, (s + 1) as f32 / k as f32);
                    let at = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
                    let p = Piece { line: li as u32, a: at(t0), b: at(t1) };
                    let pi = self.pieces.len() as u32;
                    self.by_col.entry(col_of((p.a[0] + p.b[0]) * 0.5, (p.a[2] + p.b[2]) * 0.5)).or_default().1.push(pi);
                    if walkable(l.kind) {
                        let r = l.w * 0.5 + 1.0;
                        let (x0, x1) = (p.a[0].min(p.b[0]) - r, p.a[0].max(p.b[0]) + r);
                        let (z0, z1) = (p.a[2].min(p.b[2]) - r, p.a[2].max(p.b[2]) + r);
                        for cz in (z0 / CELL).floor() as i32..=(z1 / CELL).floor() as i32 {
                            for cx in (x0 / CELL).floor() as i32..=(x1 / CELL).floor() as i32 {
                                self.decks.entry([cx, cz]).or_default().push(pi);
                            }
                        }
                    }
                    self.pieces.push(p);
                }
            }
        }
    }

    /// Gebäude und Linienstücke, die in Chunk-Spalte `c` gebaut werden.
    pub fn in_col(&self, c: [i32; 2]) -> (&[u32], &[u32]) {
        self.by_col.get(&c).map_or((&[], &[]), |(b, p)| (b.as_slice(), p.as_slice()))
    }

    /// Begehbare Fahrbahn über (x, z): (Oberkante Welt-y, Abstand zum seitlichen Rand in m). Höchste gewinnt.
    pub fn deck(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let list = self.decks.get(&[(x / CELL).floor() as i32, (z / CELL).floor() as i32])?;
        let mut best: Option<(f32, f32)> = None;
        for &pi in list {
            let p = &self.pieces[pi as usize];
            let hw = self.lines[p.line as usize].w * 0.5;
            let (dx, dz) = (p.b[0] - p.a[0], p.b[2] - p.a[2]);
            let dd = dx * dx + dz * dz;
            let t = if dd > 0.0 { (((x - p.a[0]) * dx + (z - p.a[2]) * dz) / dd).clamp(0.0, 1.0) } else { 0.0 };
            let (ex, ez) = (x - p.a[0] - dx * t, z - p.a[2] - dz * t);
            let d2 = ex * ex + ez * ez;
            if d2 < hw * hw {
                let top = p.a[1] + (p.b[1] - p.a[1]) * t;
                if best.is_none_or(|b| top > b.0) {
                    best = Some((top, hw - d2.sqrt()));
                }
            }
        }
        best
    }
}
