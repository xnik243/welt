//! Pflanzen und Steine je Spalte, gekoppelt an die Karte (Wald-, Weg-, Gebäude-, Wasser-, Fels-Bits aus `geo`).
//! Ein: Seed, Spalte, Höhenraster. Aus: `Plant`-Instanzen (32 B, Reihenfolge der Modelle = web/assets/modelle.bin aus crates/pack).
//! Stellschrauben: Raster und Wahrscheinlichkeiten in `Flora::column`, `FREI` (Bits ohne Bewuchs), Baumgrenze `gen::SNOW_Y − 40`.
//! Leistung: läuft im Worker je Spalte (~1 ms); bitgleich nachrechenbar, damit es später auch der Server kennt (Fällen, Sammeln).
use crate::gen::{self, rnd, smooth, Heights, Valley};
use crate::geo::{self, BRUECKE, GEBAEUDE, STADT, WASSER, WEG};
use crate::vox::{mat, CS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    Baum,
    Busch,
    Klein,
    Gras,
    Stein,
    Kiesel,
    /// Quader (Ruine, Brücke, Feuerholz), Textur nach Weltmaß statt UV
    Bau,
}

pub struct Model {
    /// Dateiname in assets-roh/megakit/glTF ohne Endung; „@…“ = vom Packer erzeugter Quader
    pub name: &'static str,
    pub art: Art,
    /// Grundgröße (Faktor auf das Modell)
    pub s: f32,
}

const fn m(name: &'static str, art: Art, s: f32) -> Model {
    Model { name, art, s }
}

use Art::*;
pub const MODELS: [Model; 51] = [
    m("CommonTree_1", Baum, 1.5), m("CommonTree_2", Baum, 1.5), m("CommonTree_3", Baum, 1.3), m("CommonTree_4", Baum, 1.3), m("CommonTree_5", Baum, 1.5),
    m("Pine_1", Baum, 1.8), m("Pine_2", Baum, 1.8), m("Pine_3", Baum, 1.8), m("Pine_4", Baum, 1.5), m("Pine_5", Baum, 1.6),
    m("TwistedTree_1", Baum, 0.9), m("TwistedTree_2", Baum, 0.8), m("TwistedTree_3", Baum, 0.9), m("TwistedTree_4", Baum, 0.8), m("TwistedTree_5", Baum, 0.9),
    m("DeadTree_1", Baum, 1.0), m("DeadTree_2", Baum, 0.9), m("DeadTree_3", Baum, 0.85), m("DeadTree_4", Baum, 0.85), m("DeadTree_5", Baum, 0.75),
    m("Bush_Common", Busch, 0.9), m("Bush_Common_Flowers", Busch, 0.9),
    m("Fern_1", Klein, 0.28),
    m("Flower_3_Group", Klein, 0.3), m("Flower_3_Single", Klein, 0.3), m("Flower_4_Group", Klein, 0.3), m("Flower_4_Single", Klein, 0.3),
    m("Grass_Common_Short", Gras, 0.45), m("Grass_Common_Tall", Gras, 0.45), m("Grass_Wispy_Short", Gras, 0.5), m("Grass_Wispy_Tall", Gras, 0.5),
    m("Clover_1", Klein, 0.35), m("Clover_2", Klein, 0.35),
    m("Mushroom_Common", Klein, 0.6), m("Mushroom_Laetiporus", Klein, 0.5),
    m("Rock_Medium_1", Stein, 1.0), m("Rock_Medium_2", Stein, 1.0), m("Rock_Medium_3", Stein, 1.0),
    m("Pebble_Round_1", Kiesel, 1.5), m("Pebble_Round_2", Kiesel, 1.5), m("Pebble_Round_3", Kiesel, 1.5), m("Pebble_Round_4", Kiesel, 1.5), m("Pebble_Round_5", Kiesel, 1.5),
    m("Plant_1", Klein, 0.5), m("Plant_1_Big", Klein, 0.35), m("Plant_7", Klein, 0.6), m("Plant_7_Big", Klein, 0.6),
    m("RockPath_Square_Wide", Kiesel, 1.0), m("RockPath_Round_Wide", Kiesel, 1.0),
    m("@stein", Bau, 1.0), m("@holz", Bau, 1.0),
];
pub const LAUB: u16 = 0;
pub const KIEFER: u16 = 5;
pub const KNORRIG: u16 = 10;
pub const TOT: u16 = 15;
pub const BUSCH: u16 = 20;
pub const FARN: u16 = 22;
pub const BLUME: u16 = 23;
pub const GRAS: u16 = 27;
pub const KLEE: u16 = 31;
pub const PILZ: u16 = 33;
pub const FELS: u16 = 35;
pub const KIESEL: u16 = 38;
pub const PFLANZE: u16 = 43;
pub const PFAD: u16 = 47;
pub const STEIN: u16 = 49;
pub const HOLZ: u16 = 50;

/// Eine Instanz: Fußpunkt, Drehung um y, Größe je Achse, Modell, Farbvariation. 32 Bytes in `encode`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    pub p: [f32; 3],
    pub yaw: f32,
    pub s: [f32; 3],
    pub m: u16,
    pub tint: u8,
}

pub const PLANT_BYTES: usize = 32;

pub fn encode(ps: &[Plant], out: &mut Vec<u8>) {
    for p in ps {
        for v in p.p.iter().chain([p.yaw].iter()).chain(p.s.iter()) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&p.m.to_le_bytes());
        out.extend_from_slice(&[p.tint, 0]);
    }
}

/// Masken-Bits, auf denen nichts wächst: Straßen und Wege bleiben frei, Gebäude-Grundrisse gehören den Ruinen, Wasser dem Fluss.
const FREI: u8 = WEG | GEBAEUDE | WASSER | BRUECKE;

/// Seed-Daten, die je Welt nur einmal gerechnet werden: die Start-Lichtung mit dem Herdfeuer.
pub struct Flora {
    pub seed: u32,
    pub valley: Valley,
    places: Vec<Plant>,
}

const TAU: f32 = 6.283_185;

impl Flora {
    pub fn new(seed: u32) -> Flora {
        let valley = Valley::new(seed);
        let places = camp(seed, &valley);
        Flora { seed, valley, places }
    }

    /// Frei halten: Herdfeuer und Startplatz.
    fn clearing(&self, x: f32, z: f32) -> bool {
        let v = &self.valley;
        let d2 = |p: [f32; 3]| (p[0] - x) * (p[0] - x) + (p[2] - z) * (p[2] - z);
        d2(v.camp) < 64.0 || d2(v.spawn) < 36.0
    }

    /// Alle Pflanzen und Ortsteile mit Fußpunkt in Spalte (cx, cz). `hs` wie bei `Mesher::column` (Ecke − 2, n = 36).
    /// Alles nach der Karte: Bäume nur im Wald (in der Stadt vereinzelt, eher tot), nichts auf Wegen, Brücken, Grundrissen und im Wasser.
    pub fn column(&self, cx: i32, cz: i32, hs: &Heights, out: &mut Vec<Plant>) {
        let seed = self.seed;
        let g = geo::get();
        let (x0, z0) = ((cx * CS) as f32, (cz * CS) as f32);
        #[allow(clippy::type_complexity)]
        let scatter = |n: i32, salt: u32, out: &mut Vec<Plant>, f: &dyn Fn(f32, f32, f32, u8, f32, u8, [f32; 4]) -> Option<(u16, f32, [f32; 3])>| {
            let gs = CS as f32 / n as f32;
            for j in 0..n {
                for i in 0..n {
                    let (ix, iz) = (cx * n + i, cz * n + j);
                    let r = [0u32, 1, 2, 3].map(|k| rnd(ix, iz, seed ^ salt.wrapping_mul(0x9E37) ^ (k << 24)));
                    let (x, z) = (x0 + (i as f32 + r[0]) * gs, z0 + (j as f32 + r[1]) * gs);
                    let m = g.mask_at(x, z);
                    if m & FREI != 0 || self.clearing(x, z) {
                        continue;
                    }
                    let (xi, zi) = (x.floor() as i32, z.floor() as i32);
                    let h = hs.lerp(x, z);
                    let slope = hs.slope(xi, zi);
                    if let Some((m, sink, s)) = f(x, z, h, hs.top_at(xi, zi), slope, m, r) {
                        out.push(Plant { p: [x, h - sink, z], yaw: r[2] * TAU, s, m, tint: (r[3] * 255.0) as u8 });
                    }
                }
            }
        };
        let uni = |m: u16, k: f32| {
            let s = MODELS[m as usize].s * k;
            [s, s, s]
        };
        let stadt = |m: u8| m & STADT != 0;
        // Bäume, 4-m-Raster: dichter Wald (Waldmaske), dazwischen einzelne; in der Stadt selten und meist tot oder knorrig.
        // Nicht auf Fels, nicht steiler als normal.y 0,78, unter der Baumgrenze, mit 2 m Abstand zu Wegen und Mauern.
        scatter(8, 1, out, &|x, z, h, top, slope, m, r| {
            if slope > 0.8 || top == mat::SAND || h > gen::SNOW_Y - 40.0 || m & geo::FELS != 0 {
                return None;
            }
            let f = gen::forest(seed, x, z);
            let p = smooth(0.47, 0.6, f) * 0.62 + if stadt(m) { 0.006 } else { 0.015 };
            if r[3] > p || g.mask_frac(x, z, WEG | GEBAEUDE | BRUECKE) > 0.0 {
                return None;
            }
            let r4 = rnd((x * 7.0) as i32, (z * 7.0) as i32, seed ^ 0x7EE);
            let v = (r4 * 5.0) as u16 % 5;
            let pine = h > 380.0 || gen::fbm(x / 350.0, z / 350.0, seed ^ 0xB00B, 2) > 0.55;
            let m = if r4 > 0.985 || (stadt(m) && f < 0.3 && r4 > 0.6) {
                KNORRIG + v
            } else if r[2] < 0.04 + (0.56 - f).max(0.0) * 0.15 + if stadt(m) { 0.35 } else { 0.0 } {
                TOT + v
            } else if pine {
                KIEFER + v
            } else {
                LAUB + v
            };
            let k = 0.75 + 0.5 * r[0];
            let s = MODELS[m as usize].s * k;
            Some((m, 0.2 + slope * 0.8, [s, s * (0.9 + 0.2 * r[1]), s]))
        });
        // Büsche, am Waldrand am dichtesten; zwischen den Ruinen wuchert es
        scatter(8, 2, out, &|x, z, _, top, slope, m, r| {
            let f = gen::forest(seed, x, z);
            let p = 0.04 + 0.2 * (1.0 - ((f - 0.52) * 9.0).abs()).max(0.0) + if stadt(m) { 0.05 } else { 0.0 };
            (slope < 0.7 && top != mat::SAND && r[3] < p).then(|| {
                let m = BUSCH + (r[2] > 0.92) as u16;
                (m, 0.1, uni(m, 0.7 + 0.6 * r[0]))
            })
        });
        // Felsen, 8-m-Raster, an Hängen häufiger, flach gedrückt oder hochkant; in der Stadt nur Trümmerbrocken
        scatter(4, 3, out, &|_, _, _, _, slope, m, r| {
            let p = (0.05 + (slope * 0.25).min(0.3)) * if stadt(m) { 0.3 } else { 1.0 };
            (r[3] < p && slope < 1.6).then(|| {
                let k = 0.5 + 1.1 * r[0] * r[0];
                (FELS + (r[2] * 3.0) as u16 % 3, 0.35 * k + slope * 0.6, [k * (0.8 + 0.4 * r[1]), k * (0.6 + 0.6 * r[1]), k])
            })
        });
        // Kiesel, am Fluss viele
        scatter(10, 4, out, &|_, _, _, top, slope, _, r| {
            let p = if top == mat::SAND { 0.4 } else { 0.03 };
            (r[3] < p && slope < 0.8).then(|| {
                let m = KIESEL + (r[2] * 5.0) as u16 % 5;
                (m, 0.03, uni(m, 0.6 + 1.2 * r[0]))
            })
        });
        // Kleines, 2-m-Raster: Farn, Pilze und Kraut im Wald, selten Blumenflecken auf der Wiese, Schilfkraut am Ufer
        scatter(16, 5, out, &|x, z, _, top, slope, _, r| {
            if slope > 0.7 {
                return None;
            }
            let m = match top {
                mat::MOSS if r[3] < 0.22 => FARN,
                mat::MOSS if r[3] < 0.26 => PILZ + (r[2] > 0.7) as u16,
                mat::MOSS if r[3] < 0.32 => PFLANZE + (r[2] > 0.6) as u16,
                mat::MOSS if r[3] < 0.36 => KLEE + (r[2] > 0.5) as u16,
                mat::GRASS if gen::fbm(x / 50.0, z / 50.0, seed ^ 0xF10, 2) > 0.68 && r[3] < 0.18 => BLUME + (r[2] * 4.0) as u16 % 4,
                mat::GRASS if r[3] < 0.05 => PFLANZE + 2 + (r[2] > 0.5) as u16,
                mat::GRASS if r[3] < 0.09 => KLEE + (r[2] > 0.5) as u16,
                mat::SAND if r[3] < 0.08 => PFLANZE,
                _ => return None,
            };
            Some((m, 0.03, uni(m, 0.7 + 0.6 * r[0])))
        });
        // Gras, gut 1,3-m-Raster, auf der Wiese dicht, in der Stadt fleckig
        scatter(24, 6, out, &|_, _, _, top, slope, m, r| {
            let p = match top {
                mat::GRASS if slope < 0.6 => 0.8,
                mat::MOSS => 0.12,
                mat::SAND => 0.1,
                _ => 0.0,
            } * if stadt(m) { 0.55 } else { 1.0 };
            (r[3] < p).then(|| {
                let m = GRAS + [0u16, 0, 1, 2, 2, 3][(r[2] * 6.0) as usize % 6];
                (m, 0.05, uni(m, 0.7 + 0.6 * r[0]))
            })
        });
        let (x1, z1) = (x0 + CS as f32, z0 + CS as f32);
        out.extend(self.places.iter().filter(|p| p.p[0] >= x0 && p.p[0] < x1 && p.p[2] >= z0 && p.p[2] < z1));
    }
}

/// Herdfeuer: Steinring, Scheite, zwei Sitzstämme.
fn camp(seed: u32, v: &Valley) -> Vec<Plant> {
    let mut o = Vec::new();
    let r = |i: i32, k: u32| rnd(i, k as i32, seed ^ 0x51ACE);
    let mut put = |m: u16, x: f32, z: f32, dy: f32, yaw: f32, s: [f32; 3]| {
        o.push(Plant { p: [x, gen::height(seed, x, z) + dy, z], yaw, s, m, tint: 128 });
    };
    let [cx, _, cz] = v.camp;
    for i in 0..9 {
        let a = i as f32 * TAU / 9.0;
        put(KIESEL + (i % 5) as u16, cx + 0.62 * a.cos(), cz + 0.62 * a.sin(), -0.04, a, [0.95, 1.6, 0.95]);
    }
    for i in 0..4 {
        let a = i as f32 * 1.7 + 0.3;
        put(HOLZ, cx + 0.12 * a.cos(), cz + 0.12 * a.sin(), 0.0, a, [0.12, 0.12, 0.8]);
    }
    for (i, a) in [0.6f32, 2.4].into_iter().enumerate() {
        put(HOLZ, cx + 2.6 * a.cos(), cz + 2.6 * a.sin(), -0.1, a + 1.5708 + r(i as i32, 1) * 0.3, [0.45, 0.42, 2.4]);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verteilung_gleich_und_sinnvoll() {
        crate::geo::test_init();
        let f = Flora::new(20261203);
        let k = [(f.valley.spawn[0] as i32).div_euclid(CS), (f.valley.spawn[2] as i32).div_euclid(CS)];
        let mut n = [0usize; 7];
        let mut a = Vec::new();
        for dz in -4..=4 {
            for dx in -4..=4 {
                let (cx, cz) = (k[0] + dx, k[1] + dz);
                let hs = Heights::new(f.seed, cx * CS - 2, cz * CS - 2, CS + 4);
                let mut v = Vec::new();
                f.column(cx, cz, &hs, &mut v);
                for p in &v {
                    n[MODELS[p.m as usize].art as usize] += 1;
                    assert!(p.p.iter().all(|x| x.is_finite()));
                }
                a.extend(v);
            }
        }
        let mut b = Vec::new();
        let hs = Heights::new(f.seed, k[0] * CS - 2, k[1] * CS - 2, CS + 4);
        f.column(k[0], k[1], &hs, &mut b);
        assert!(a.iter().filter(|p| (p.p[0] as i32).div_euclid(CS) == k[0] && (p.p[2] as i32).div_euclid(CS) == k[1]).eq(b.iter()));
        eprintln!("Baum Busch Klein Gras Stein Kiesel Bau auf 288×288 m: {n:?}, Tal: {:?}", f.valley);
        assert!(n[0] > 20 && n[3] > 1000 && n[6] >= 6, "{n:?}");
        // nichts auf Wegen, Brücken, Grundrissen oder im Wasser
        let g = geo::get();
        assert!(a.iter().filter(|p| p.tint != 128).all(|p| g.mask_at(p.p[0], p.p[2]) & FREI == 0));
    }
}
