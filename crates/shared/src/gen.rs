//! Gelände: echte Höhen aus den Geodaten (geo), dazu feines Rauschen aus dem Seed. Nur +, *, floor und sqrt: Browser (wasm) und Server rechnen bitgleich.
//! Höhe je Spalte, daraus Dichte und Material je Zelle.
use crate::geo::{self, BRUECKE, FELS, GEBAEUDE, WALD, WASSER, WEG};
use crate::vox::{mat, Key, Vox, CS, SLOPE, SURF, VOL, WY};

pub(crate) fn hash(x: i32, z: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

#[inline]
pub(crate) fn rnd(x: i32, z: i32, s: u32) -> f32 {
    (hash(x, z, s) & 0xFFFF) as f32 / 65535.0
}

/// Wertrauschen 0..1, weich interpoliert.
fn noise(x: f32, z: f32, s: u32) -> f32 {
    let (xi, zi) = (x.floor(), z.floor());
    let (fx, fz) = (x - xi, z - zi);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (xi, zi) = (xi as i32, zi as i32);
    let (a, b, c, d) = (rnd(xi, zi, s), rnd(xi + 1, zi, s), rnd(xi, zi + 1, s), rnd(xi + 1, zi + 1, s));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

/// Fraktales Rauschen 0..1; jede Oktave gedreht und verdoppelt, damit keine Rasterachsen sichtbar werden.
pub(crate) fn fbm(mut x: f32, mut z: f32, s: u32, oct: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    for o in 0..oct {
        sum += noise(x, z, s.wrapping_add(o.wrapping_mul(7919))) * amp;
        norm += amp;
        amp *= 0.5;
        (x, z) = (x * 1.6 - z * 1.2, x * 1.2 + z * 1.6);
    }
    sum / norm
}

pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Kleinste halbe Brückenlänge in Metern.
pub const RIVER_W: f32 = 8.0;
/// Schneegrenze in Welt-Metern (Welt-y 0 = 520 m ü. A., also 1550 m ü. A.).
pub const SNOW_Y: f32 = 1030.0;

/// Gelände an einer Stelle: (Höhe, Wasserspiegel, Nähe zum Wasser: 0 im Flussbett, 2 am Ufer, 9 fern vom Fluss).
/// Höhe aus dem Geländemodell (Flussbetten schon eingegraben), dazu ±0,15 m Rauschen außer auf Wegen, Brücken und im Wasser.
pub fn shape(seed: u32, x: f32, z: f32) -> (f32, f32, f32) {
    let g = geo::get();
    let flat = g.mask_frac(x, z, WEG | WASSER | BRUECKE);
    let h = g.height(x, z) + (noise(x / 3.0, z / 3.0, seed ^ 0x3131) - 0.5) * 0.3 * (1.0 - flat);
    match g.water(x, z) {
        Some(wl) => (h, wl, (1.0 - g.mask_frac(x, z, WASSER)) * 2.0),
        None => (h, -100.0, 9.0),
    }
}

/// Geländehöhe in Welt-Metern (Innsbruck: etwa 40..1225).
pub fn height(seed: u32, x: f32, z: f32) -> f32 {
    shape(seed, x, z).0
}

/// Walddichte 0..1 aus den Waldflächen der Karte (ab etwa 0,55 Wald).
pub fn forest(_seed: u32, x: f32, z: f32) -> f32 {
    geo::get().mask_frac(x, z, WALD)
}

/// Oberstes Material bei flachem Boden: Matsch am Fluss, Fels auf Geröll, Matsch auf Wegen, liegengebliebene Schneeflecken, Waldboden im Wald, sonst Gras.
fn top(seed: u32, x: f32, z: f32, t: f32) -> u8 {
    let m = geo::get().mask_at(x, z);
    if t < 1.25 {
        mat::SAND
    } else if m & FELS != 0 {
        mat::ROCK
    } else if m & (WEG | BRUECKE) != 0 {
        mat::DIRT
    } else if fbm(x / 70.0, z / 70.0, seed ^ 0x5A0, 3) > 0.64 {
        mat::SNOW
    } else if forest(seed, x, z) > 0.55 {
        mat::MOSS
    } else {
        mat::GRASS
    }
}

/// Dichte an einer Probe ohne Änderungen (gleiche Formel wie `vox`).
pub fn density(seed: u32, x: i32, y: i32, z: i32) -> u8 {
    (128.0 + (height(seed, x as f32, z as f32) - y as f32) * SLOPE).clamp(0.0, 255.0) as u8
}

/// Dichte und Material einer Zelle aus Spaltenhöhe, Steigung und oberstem Material der Spalte.
#[inline]
pub fn vox(h: f32, slope: f32, y: i32, top: u8) -> Vox {
    let depth = h - y as f32;
    let d = (128.0 + depth * SLOPE).clamp(0.0, 255.0) as u8;
    if d < SURF {
        return Vox { d, m: mat::AIR };
    }
    let m = if slope > 1.0 || depth > 4.0 + (1.0 - slope) * 2.0 {
        mat::ROCK
    } else if h > SNOW_Y - slope * 30.0 {
        mat::SNOW
    } else if depth < 1.2 && slope < 0.6 {
        top
    } else {
        mat::DIRT
    };
    Vox { d, m }
}

/// Höhenraster x0..x0+n, z0..z0+n (Weltkoordinaten), zeilenweise nach z.
pub struct Heights {
    pub x0: i32,
    pub z0: i32,
    pub n: i32,
    pub h: Vec<f32>,
    pub top: Vec<u8>,
}

impl Heights {
    pub fn new(seed: u32, x0: i32, z0: i32, n: i32) -> Heights {
        let (mut h, mut tp) = (Vec::with_capacity((n * n) as usize), Vec::with_capacity((n * n) as usize));
        for i in 0..n * n {
            let (x, z) = ((x0 + i % n) as f32, (z0 + i / n) as f32);
            let s = shape(seed, x, z);
            h.push(s.0);
            tp.push(top(seed, x, z, s.2));
        }
        Heights { x0, z0, n, h, top: tp }
    }
    #[inline]
    pub fn at(&self, x: i32, z: i32) -> f32 {
        self.h[((z - self.z0) * self.n + (x - self.x0)) as usize]
    }
    #[inline]
    pub fn top_at(&self, x: i32, z: i32) -> u8 {
        self.top[((z - self.z0) * self.n + (x - self.x0)) as usize]
    }
    /// Höhe zwischen den Rasterpunkten (bilinear); braucht x+1 und z+1 im Raster.
    pub fn lerp(&self, x: f32, z: f32) -> f32 {
        let (xi, zi) = (x.floor() as i32, z.floor() as i32);
        let (fx, fz) = (x - xi as f32, z - zi as f32);
        let (a, b, c, d) = (self.at(xi, zi), self.at(xi + 1, zi), self.at(xi, zi + 1), self.at(xi + 1, zi + 1));
        a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
    }
    /// Höhenunterschied je Meter; braucht x±1 und z±1 im Raster.
    #[inline]
    pub fn slope(&self, x: i32, z: i32) -> f32 {
        let gx = (self.at(x + 1, z) - self.at(x - 1, z)) * 0.5;
        let gz = (self.at(x, z + 1) - self.at(x, z - 1)) * 0.5;
        (gx * gx + gz * gz).sqrt()
    }
    /// Chunk-Lagen (cy), in denen die Oberfläche liegen kann.
    pub fn layers(&self) -> (i32, i32) {
        let (lo, hi) = self.h.iter().fold((f32::MAX, f32::MIN), |(a, b), &h| (a.min(h), b.max(h)));
        (((lo - 2.0) / CS as f32).floor().max(0.0) as i32, (((hi + 2.0) / CS as f32).floor() as i32).min(WY - 1))
    }
}

/// Ein ganzer Chunk ohne Änderungen (Server: bevor das erste Mal darin gegraben wird).
pub fn chunk(seed: u32, k: Key) -> Vec<Vox> {
    let o = [k[0] * CS, k[1] * CS, k[2] * CS];
    let hs = Heights::new(seed, o[0] - 1, o[2] - 1, CS + 2);
    let mut v = Vec::with_capacity(VOL);
    for y in 0..CS {
        for z in 0..CS {
            for x in 0..CS {
                let (wx, wz) = (o[0] + x, o[2] + z);
                v.push(vox(hs.at(wx, wz), hs.slope(wx, wz), o[1] + y, hs.top_at(wx, wz)));
            }
        }
    }
    v
}

/// Proben-Feld 34³ für das Gitter eines Chunks: Weltzellen ab Chunk-Ecke − 1. `hs` deckt x/z ab Ecke − 2 mit n = 36 ab.
pub fn padded(k: Key, hs: &Heights, out: &mut Vec<Vox>) {
    const P: i32 = crate::mesh::P as i32;
    out.clear();
    let o = [k[0] * CS - 1, k[1] * CS - 1, k[2] * CS - 1];
    for y in 0..P {
        for z in 0..P {
            for x in 0..P {
                let (wx, wz) = (o[0] + x, o[2] + z);
                out.push(vox(hs.at(wx, wz), hs.slope(wx, wz), o[1] + y, hs.top_at(wx, wz)));
            }
        }
    }
}

/// Geänderten Chunk `k` (Daten `data`) über ein Proben-Feld von `padded(base_key)` legen.
pub fn overlay(f: &mut [Vox], base: Key, k: Key, data: &[Vox]) {
    const P: i32 = crate::mesh::P as i32;
    let o = [base[0] * CS - 1, base[1] * CS - 1, base[2] * CS - 1];
    let r = |a: usize| ((k[a] * CS).max(o[a]), (k[a] * CS + CS).min(o[a] + P));
    let (rx, ry, rz) = (r(0), r(1), r(2));
    for y in ry.0..ry.1 {
        for z in rz.0..rz.1 {
            for x in rx.0..rx.1 {
                f[(((y - o[1]) * P + z - o[2]) * P + x - o[0]) as usize] = data[crate::vox::idx(x - k[0] * CS, y - k[1] * CS, z - k[2] * CS)];
            }
        }
    }
}

/// Das erste Tal rund um den Startort: Lagerfeuer, Brücke über den Fluss, Steinkreis, Ruine.
#[derive(Clone, Copy, Debug)]
pub struct Valley {
    pub spawn: [f32; 3],
    pub camp: [f32; 3],
    pub circle: [f32; 3],
    pub ruin: [f32; 3],
    /// Brückenmitte (x, Spiegel, z) und Richtung über den Fluss (x, z) samt halber Länge.
    pub bridge: [f32; 3],
    pub bridge_dir: [f32; 3],
}

fn slope2(seed: u32, x: f32, z: f32) -> f32 {
    let h = height(seed, x, z);
    (height(seed, x + 2.0, z) - h).abs() + (height(seed, x, z + 2.0) - h).abs()
}

/// Bester Punkt auf Ringen um `c` (Radius `r0..r1`) nach `cost` (kleiner = besser).
fn ring_best(c: [f32; 3], r0: f32, r1: f32, cost: impl Fn(f32, f32) -> f32) -> [f32; 2] {
    let mut best = (f32::MAX, [c[0], c[2]]);
    let mut r = r0;
    while r <= r1 {
        for a in 0..48 {
            let w = a as f32 * 0.1309;
            let (x, z) = (c[0] + r * w.cos(), c[2] + r * w.sin());
            let k = cost(x, z);
            if k < best.0 {
                best = (k, [x, z]);
            }
        }
        r += 6.0;
    }
    best.1
}

impl Valley {
    /// Startort aus der Pipeline (Wiese im Hofgarten); die Orte des Tals ringsum, nicht auf Wegen, Häusern oder im Wasser.
    pub fn new(seed: u32) -> Valley {
        let g = geo::get();
        let s = g.start;
        let spawn = [s[0], height(seed, s[0], s[2]) + 1.0, s[2]];
        let bad = |x: f32, z: f32| if g.mask_at(x, z) & (WEG | GEBAEUDE | WASSER | BRUECKE) != 0 { 999.0 } else { 0.0 };
        let at = |p: [f32; 2]| [p[0], height(seed, p[0], p[1]), p[1]];
        let camp = at(ring_best(spawn, 6.0, 12.0, |x, z| slope2(seed, x, z) + bad(x, z)));
        let circle = at(ring_best(spawn, 80.0, 260.0, |x, z| slope2(seed, x, z) * 25.0 - height(seed, x, z) + bad(x, z)));
        let ruin = at(ring_best(spawn, 90.0, 280.0, |x, z| slope2(seed, x, z) * 30.0 + (forest(seed, x, z) - 0.57).abs() * 80.0 + if shape(seed, x, z).2 < 4.0 { 99.0 } else { 0.0 } + bad(x, z)));
        // Brücke: nächstes Wasser, dann die kürzeste Querung unter 16 Richtungen, Mitte zwischen die Ufer
        let b0 = ring_best(spawn, 20.0, 400.0, |x, z| shape(seed, x, z).2 * 40.0 + ((x - spawn[0]).powi(2) + (z - spawn[2]).powi(2)).sqrt() * 0.05);
        let wet = |x: f32, z: f32| shape(seed, x, z).2 < 1.4;
        let mut best = (f32::MAX, b0, [1.0f32, 0.0]);
        for a in 0..16 {
            let w = a as f32 * 0.19635;
            let (dx, dz) = (w.cos(), w.sin());
            let reach = |sg: f32| {
                let mut r = 0.0;
                while r < 140.0 && wet(b0[0] + dx * r * sg, b0[1] + dz * r * sg) {
                    r += 1.0;
                }
                r
            };
            let (p, q) = (reach(1.0), reach(-1.0));
            if p + q < best.0 {
                best = (p + q, [b0[0] + dx * (p - q) * 0.5, b0[1] + dz * (p - q) * 0.5], [dx, dz]);
            }
        }
        let (b, [dx, dz]) = (best.1, best.2);
        let half = (best.0 * 0.5).clamp(RIVER_W, 70.0);
        let wl = shape(seed, b[0], b[1]).1;
        Valley { spawn, camp, circle, ruin, bridge: [b[0], wl, b[1]], bridge_dir: [dx, dz, half + 1.5] }
    }
}

/// Prüfsumme über das Gelände (FNV-1a über `shape` an 4096 Stellen): Server und Browser vergleichen sie beim Verbinden.
pub fn fingerprint(seed: u32) -> u64 {
    let g = geo::get();
    let mut f = 0xcbf2_9ce4_8422_2325u64;
    for i in 0..4096 {
        let (x, z) = (g.x0 + rnd(i, 1, 0xF1A6) * g.size, g.z0 + rnd(i, 2, 0xF1A6) * g.size);
        let (h, wl, t) = shape(seed, x, z);
        for b in [h, wl, t].into_iter().flat_map(|v| v.to_bits().to_le_bytes()) {
            f = (f ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitgleich_und_im_rahmen() {
        geo::test_init();
        let k = [264, 1, 249];
        let a = chunk(7, k);
        assert_eq!(a, chunk(7, k));
        assert_ne!(a, chunk(8, k));
        assert_eq!(fingerprint(7), fingerprint(7));
        assert_ne!(fingerprint(7), fingerprint(8));
        let g = geo::get();
        for i in 0..2000 {
            let h = height(20261203, g.x0 + (i * 37 % 6144) as f32, g.z0 + (i * 91 % 6144) as f32);
            assert!((30.0..1300.0).contains(&h), "{h}");
        }
        let v = Valley::new(20261203);
        assert!(shape(20261203, v.bridge[0], v.bridge[2]).2 < 0.5, "{v:?}");
        let hs = Heights::new(1, k[0] * CS, k[2] * CS, 36);
        let (lo, hi) = hs.layers();
        assert!(lo <= hi && hi < WY);
    }

    #[test]
    fn ueberlagerung_trifft_rand() {
        geo::test_init();
        let k = [264, 1, 249];
        let hs = Heights::new(1, k[0] * CS - 2, k[2] * CS - 2, CS + 4);
        let mut f = Vec::new();
        padded(k, &hs, &mut f);
        let mut nb = vec![Vox::default(); VOL];
        nb[crate::vox::idx(0, 5, 5)] = Vox { d: 255, m: mat::SNOW };
        overlay(&mut f, k, [265, 1, 249], &nb); // rechter Nachbar: seine x = 0 ist unsere gepolsterte x = 33
        assert_eq!(f[((6 * 34) + 6) * 34 + 33], Vox { d: 255, m: mat::SNOW });
        assert_eq!(f[((6 * 34) + 6) * 34 + 32].m == mat::SNOW, false);
    }
}
