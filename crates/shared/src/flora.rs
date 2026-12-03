//! Pflanzen, Steine und die Orte des ersten Tals: Modell-Liste (Reihenfolge = web/assets/modelle.bin, gebaut von crates/pack)
//! und Verteilung je Spalte aus dem Seed. Alles bitgleich nachrechenbar, damit es später auch der Server kennt (Fällen, Sammeln).
use crate::gen::{self, rnd, smooth, Heights, Valley};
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

/// Seed-Daten, die je Welt nur einmal gerechnet werden: das Tal und seine Orte.
pub struct Flora {
    pub seed: u32,
    pub valley: Valley,
    places: Vec<Plant>,
}

const TAU: f32 = 6.283_185;

impl Flora {
    pub fn new(seed: u32) -> Flora {
        let valley = Valley::new(seed);
        let places = places(seed, &valley);
        Flora { seed, valley, places }
    }

    /// Frei halten: Lagerfeuer, Steinkreis, Ruine und der Weg über die Brücke.
    fn clearing(&self, x: f32, z: f32) -> bool {
        let v = &self.valley;
        let d2 = |p: [f32; 3]| (p[0] - x) * (p[0] - x) + (p[2] - z) * (p[2] - z);
        if d2(v.camp) < 64.0 || d2(v.spawn) < 36.0 || d2(v.circle) < 15.0 * 15.0 || d2(v.ruin) < 13.0 * 13.0 {
            return true;
        }
        let [dx, dz, half] = v.bridge_dir;
        let (rx, rz) = (x - v.bridge[0], z - v.bridge[2]);
        let along = rx * dx + rz * dz;
        let across = rx * dz - rz * dx;
        along.abs() < half + 6.0 && across.abs() < 3.5
    }

    /// Alle Pflanzen und Ortsteile mit Fußpunkt in Spalte (cx, cz). `hs` wie bei `Mesher::column` (Ecke − 2, n = 36).
    pub fn column(&self, cx: i32, cz: i32, hs: &Heights, out: &mut Vec<Plant>) {
        let seed = self.seed;
        let (x0, z0) = ((cx * CS) as f32, (cz * CS) as f32);
        let scatter = |n: i32, salt: u32, out: &mut Vec<Plant>, f: &dyn Fn(f32, f32, f32, u8, f32, [f32; 4]) -> Option<(u16, f32, [f32; 3])>| {
            let g = CS as f32 / n as f32;
            for j in 0..n {
                for i in 0..n {
                    let (ix, iz) = (cx * n + i, cz * n + j);
                    let r = [0u32, 1, 2, 3].map(|k| rnd(ix, iz, seed ^ salt.wrapping_mul(0x9E37) ^ (k << 24)));
                    let (x, z) = (x0 + (i as f32 + r[0]) * g, z0 + (j as f32 + r[1]) * g);
                    if self.clearing(x, z) {
                        continue;
                    }
                    let (xi, zi) = (x.floor() as i32, z.floor() as i32);
                    let h = hs.lerp(x, z);
                    let slope = hs.slope(xi, zi);
                    if let Some((m, sink, s)) = f(x, z, h, hs.top_at(xi, zi), slope, r) {
                        out.push(Plant { p: [x, h - sink, z], yaw: r[2] * TAU, s, m, tint: (r[3] * 255.0) as u8 });
                    }
                }
            }
        };
        let uni = |m: u16, k: f32| {
            let s = MODELS[m as usize].s * k;
            [s, s, s]
        };
        // Bäume, 4-m-Raster: dichter Wald, dazwischen einzelne; tote am Waldrand, Kiefern oben und in Kiefernflecken
        scatter(8, 1, out, &|x, z, h, top, slope, r| {
            if slope > 0.8 || top == mat::SAND || h > gen::SNOW_Y - 40.0 {
                return None;
            }
            let f = gen::forest(seed, x, z);
            let p = smooth(0.47, 0.6, f) * 0.62 + 0.015;
            if r[3] > p {
                return None;
            }
            let r4 = rnd((x * 7.0) as i32, (z * 7.0) as i32, seed ^ 0x7EE);
            let v = (r4 * 5.0) as u16 % 5;
            let pine = h > 380.0 || gen::fbm(x / 350.0, z / 350.0, seed ^ 0xB00B, 2) > 0.55;
            let m = if r4 > 0.985 {
                KNORRIG + v
            } else if r[2] < 0.04 + (0.56 - f).max(0.0) * 0.15 {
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
        // Büsche, am Waldrand am dichtesten
        scatter(8, 2, out, &|x, z, _, top, slope, r| {
            let f = gen::forest(seed, x, z);
            let p = 0.04 + 0.2 * (1.0 - ((f - 0.52) * 9.0).abs()).max(0.0);
            (slope < 0.7 && top != mat::SAND && r[3] < p).then(|| {
                let m = BUSCH + (r[2] > 0.92) as u16;
                (m, 0.1, uni(m, 0.7 + 0.6 * r[0]))
            })
        });
        // Felsen, 8-m-Raster, an Hängen häufiger, flach gedrückt oder hochkant
        scatter(4, 3, out, &|_, _, _, _, slope, r| {
            (r[3] < 0.05 + (slope * 0.25).min(0.3) && slope < 1.6).then(|| {
                let k = 0.5 + 1.1 * r[0] * r[0];
                (FELS + (r[2] * 3.0) as u16 % 3, 0.35 * k + slope * 0.6, [k * (0.8 + 0.4 * r[1]), k * (0.6 + 0.6 * r[1]), k])
            })
        });
        // Kiesel, am Fluss viele
        scatter(10, 4, out, &|_, _, _, top, slope, r| {
            let p = if top == mat::SAND { 0.4 } else { 0.03 };
            (r[3] < p && slope < 0.8).then(|| {
                let m = KIESEL + (r[2] * 5.0) as u16 % 5;
                (m, 0.03, uni(m, 0.6 + 1.2 * r[0]))
            })
        });
        // Kleines, 2-m-Raster: Farn, Pilze und Kraut im Wald, selten Blumenflecken auf der Wiese, Schilfkraut am Ufer
        scatter(16, 5, out, &|x, z, _, top, slope, r| {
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
        // Gras, gut 1,3-m-Raster, auf der Wiese dicht
        scatter(24, 6, out, &|_, _, _, top, slope, r| {
            let p = match top {
                mat::GRASS if slope < 0.6 => 0.8,
                mat::MOSS => 0.12,
                mat::SAND => 0.1,
                _ => 0.0,
            };
            (r[3] < p).then(|| {
                let m = GRAS + [0u16, 0, 1, 2, 2, 3][(r[2] * 6.0) as usize % 6];
                (m, 0.05, uni(m, 0.7 + 0.6 * r[0]))
            })
        });
        let (x1, z1) = (x0 + CS as f32, z0 + CS as f32);
        out.extend(self.places.iter().filter(|p| p.p[0] >= x0 && p.p[0] < x1 && p.p[2] >= z0 && p.p[2] < z1));
    }
}

/// Lagerfeuer, Steinkreis, Ruine und Brücke aus Felsen, Kieseln und Quadern.
fn places(seed: u32, v: &Valley) -> Vec<Plant> {
    let mut o = Vec::new();
    let r = |i: i32, k: u32| rnd(i, k as i32, seed ^ 0x51ACE);
    let mut put = |m: u16, x: f32, z: f32, dy: f32, yaw: f32, s: [f32; 3]| {
        o.push(Plant { p: [x, gen::height(seed, x, z) + dy, z], yaw, s, m, tint: 128 });
    };
    // Lagerfeuer: Steinring, Scheite, zwei Sitzstämme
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
    // Steinkreis: elf Menhire, zwei umgestürzt, Altar in der Mitte
    let [sx, _, sz] = v.circle;
    for i in 0..11 {
        let a = i as f32 * TAU / 11.0 + r(i, 2) * 0.15;
        let (x, z) = (sx + 7.5 * a.cos(), sz + 7.5 * a.sin());
        if i == 3 || i == 8 {
            put(FELS + (i % 3) as u16, x + 1.2 * a.cos(), z + 1.2 * a.sin(), -0.4, a, [1.6, 0.45, 0.55]);
        } else {
            put(FELS + (i % 3) as u16, x, z, -0.5, a + 1.5708, [0.5, 1.6 + 0.9 * r(i, 3), 0.42]);
        }
    }
    put(STEIN, sx, sz, -0.3, r(0, 4) * TAU, [1.8, 0.9, 1.1]);
    // Ruine: 11 × 7 m, Mauern aus Quadern unterschiedlicher Höhe, Tür, Lücken, Eckturm, Pflaster, Trümmer
    let [ux, _, uz] = v.ruin;
    let yaw = r(0, 5) * TAU;
    let (c, s) = (yaw.cos(), yaw.sin());
    let world = |lx: f32, lz: f32| (ux + lx * c + lz * s, uz - lx * s + lz * c);
    let mut seg = 0;
    for (ax, az, bx, bz) in [(-5.5f32, -3.5f32, 5.5f32, -3.5f32), (5.5, -3.5, 5.5, 3.5), (5.5, 3.5, -5.5, 3.5), (-5.5, 3.5, -5.5, -3.5)] {
        let len = ((bx - ax).powi(2) + (bz - az).powi(2)).sqrt();
        let n = (len / 1.25) as i32;
        let wy = yaw + if (bx - ax).abs() > 0.1 { 1.5708 } else { 0.0 };
        for k in 0..n {
            seg += 1;
            let t = (k as f32 + 0.5) / n as f32;
            let (lx, lz) = (ax + (bx - ax) * t, az + (bz - az) * t);
            let q = r(seg, 6);
            if (seg == 3 || seg == 4) || q < 0.12 {
                continue; // Tür und eingestürzte Stellen
            }
            let corner = k == 0 || k == n - 1;
            let hgt = if corner { 3.2 + q } else { 0.6 + 2.6 * q * q };
            let (x, z) = world(lx, lz);
            // gemauert: Lagen à 0,5 m, jede Lage leicht versetzt und verdreht, oben ausgebrochen
            let rows = (hgt / 0.5) as i32 + 1;
            for row in 0..rows {
                let j = |k: u32| r(seg * 31 + row, k) - 0.5;
                let shrink = if row == rows - 1 { 0.6 + 0.4 * r(seg * 31 + row, 15) } else { 1.0 };
                let (ox, oz) = (j(16) * 0.12, j(17) * 0.12);
                put(STEIN, x + ox, z + oz, -0.45 + row as f32 * 0.5, wy + j(18) * 0.12, [0.8 + j(19) * 0.1, 0.52, 1.25 * shrink]);
            }
        }
    }
    for i in 0..6 {
        let (x, z) = world(-4.0 + i as f32 * 1.6, (r(i, 8) - 0.5) * 4.0);
        put(PFAD, x, z, -0.05, r(i, 9) * TAU, [1.4, 1.0, 1.4]);
    }
    for i in 0..7 {
        let (x, z) = world((r(i, 10) - 0.5) * 18.0, (r(i, 11) - 0.5) * 14.0);
        put(STEIN, x, z, -0.25, r(i, 12) * TAU, [0.7, 0.5, 1.1]);
    }
    // Brücke: Bohlen quer, zwei Längsbalken, Pfosten ins Wasser, Geländer
    let [bx, wl, bz] = v.bridge;
    let [dx, dz, half] = v.bridge_dir;
    let by = dx.atan2(dz);
    let deck = wl + 1.7;
    let mut bo = |m: u16, along: f32, across: f32, y: f32, s: [f32; 3]| {
        o.push(Plant { p: [bx + dx * along + dz * across, y, bz + dz * along - dx * across], yaw: by, s, m, tint: 128 });
    };
    let mut a = -half;
    let mut i = 0;
    while a <= half {
        i += 1;
        bo(HOLZ, a, (r(i, 13) - 0.5) * 0.1, deck, [2.5 + r(i, 14) * 0.2, 0.1, 0.38]);
        a += 0.45;
    }
    for side in [-1.0f32, 1.0] {
        bo(HOLZ, 0.0, side * 1.0, deck - 0.3, [0.25, 0.3, half * 2.0 + 0.6]);
        bo(HOLZ, 0.0, side * 1.25, deck + 1.0, [0.12, 0.12, half * 2.0]);
        let mut p = -half;
        while p <= half + 0.01 {
            bo(HOLZ, p, side * 1.25, deck - 0.3, [0.16, 1.4, 0.16]);
            p += half / 3.0;
        }
        for p in [-half * 0.5, half * 0.5] {
            bo(HOLZ, p, side * 1.0, wl - 2.5, [0.32, deck - wl + 2.2, 0.32]);
        }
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
        assert!(n[0] > 50 && n[3] > 1000 && n[6] >= 6, "{n:?}");
    }
}
