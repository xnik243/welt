//! Gelände aus dem Seed. Nur +, *, floor und sqrt: Browser (wasm) und Server rechnen bitgleich.
//! Höhe je Spalte (Großform + Hügel + Bergkämme), daraus Dichte und Material je Zelle.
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

/// Bergkämme 0..1: scharf, wo das Rauschen die Mitte kreuzt; feine Oktaven nur auf den Kämmen.
fn ridged(mut x: f32, mut z: f32, s: u32, oct: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut w) = (0.0, 1.0, 0.0, 1.0);
    for o in 0..oct {
        let n = 1.0 - (noise(x, z, s.wrapping_add(o.wrapping_mul(104_729))) * 2.0 - 1.0).abs();
        let n = n * n * w;
        w = n;
        sum += n * amp;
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

/// Halbe Flussbreite in Metern (ungefähr; das Rauschen ändert die Steigung) und Umrechnung Rauschen → Halbbreiten.
pub const RIVER_W: f32 = 8.0;
const RIVER_K: f32 = 260.0;

/// Gelände an einer Stelle: (Höhe, Wasserspiegel des Flusses, Abstand zur Flussmitte in Halbbreiten).
/// Der Fluss folgt der Linie, wo ein großes Rauschen 0,5 kreuzt, und gräbt sich ein Tal; sein Spiegel liegt immer unter dem Gelände ringsum.
pub fn shape(seed: u32, x: f32, z: f32) -> (f32, f32, f32) {
    let c = fbm(x / 1400.0, z / 1400.0, seed, 4);
    let hills = fbm(x / 170.0, z / 170.0, seed ^ 0x5151, 5);
    let m = smooth(0.52, 0.78, c);
    let r = if m > 0.0 { ridged(x / 520.0, z / 520.0, seed ^ 0xA3A3, 5) } else { 0.0 };
    let base = 30.0 + c * 60.0;
    let mut h = base + hills * 20.0 * (0.5 + c) + r * m * 160.0;
    let wl = base - 1.0;
    let t = (fbm(x / 1100.0, z / 1100.0, seed ^ 0x7E7E, 3) - 0.5).abs() * RIVER_K;
    if t < 8.0 {
        // Bett 1,8 m unter dem Spiegel, Ufer knapp darüber, nach 8 Halbbreiten wieder das normale Gelände
        let bed = wl - 1.8 + 2.3 * smooth(0.0, 1.3, t) + (t - 1.0).max(0.0) * 0.6;
        h = bed + (h - bed) * smooth(1.0, 8.0, t);
    }
    (h, wl, t)
}

/// Geländehöhe in Metern (etwa 28..270).
pub fn height(seed: u32, x: f32, z: f32) -> f32 {
    shape(seed, x, z).0
}

/// Walddichte 0..1 (ab etwa 0,55 dichter Wald).
pub fn forest(seed: u32, x: f32, z: f32) -> f32 {
    fbm(x / 260.0, z / 260.0, seed ^ 0xF0F0, 3)
}

/// Oberstes Material bei flachem Boden: Matsch am Fluss, liegengebliebene Schneeflecken, Waldboden im Wald, sonst Gras.
fn top(seed: u32, x: f32, z: f32, t: f32) -> u8 {
    if t < 1.25 {
        mat::SAND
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
    } else if h > 215.0 - slope * 30.0 {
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

/// Startort: flache Wiese am Waldrand, 50–110 m vom Fluss, mit Blick auf hohe Berge in 350–700 m.
fn find_spawn(seed: u32) -> [f32; 3] {
    let c = (crate::vox::WX * CS / 2) as f32;
    let mut best = (f32::MAX, [c, 0.0, c]);
    for i in -16..=16 {
        for j in -16..=16 {
            let (x, z) = (c + i as f32 * 64.0, c + j as f32 * 64.0);
            let (h, _, t) = shape(seed, x, z);
            let view = (0..16).map(|a| (a as f32 * 0.3927, 350.0 + (a % 2) as f32 * 350.0)).map(|(w, r)| height(seed, x + r * w.cos(), z + r * w.sin())).fold(h, f32::max) - h;
            let near_river = ((t * RIVER_W - 80.0).abs() - 30.0).max(0.0);
            let edge = (forest(seed, x, z) - 0.5).abs();
            let score = slope2(seed, x, z) * 20.0 + (h - 60.0).abs() * 0.3 + ((i * i + j * j) as f32).sqrt() * 0.5 - view.min(150.0) * 0.5 + near_river * 0.4 + edge * 60.0;
            if score < best.0 {
                best = (score, [x + 0.5, h + 1.0, z + 0.5]);
            }
        }
    }
    best.1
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
    pub fn new(seed: u32) -> Valley {
        let spawn = find_spawn(seed);
        let at = |p: [f32; 2]| [p[0], height(seed, p[0], p[1]), p[1]];
        let camp = at(ring_best(spawn, 6.0, 12.0, |x, z| slope2(seed, x, z)));
        let circle = at(ring_best(spawn, 80.0, 260.0, |x, z| slope2(seed, x, z) * 25.0 - height(seed, x, z)));
        let ruin = at(ring_best(spawn, 90.0, 280.0, |x, z| slope2(seed, x, z) * 30.0 + (forest(seed, x, z) - 0.57).abs() * 80.0 + if shape(seed, x, z).2 < 4.0 { 99.0 } else { 0.0 }));
        // Brücke: nächste Flussmitte; Richtung quer zum Fluss = Gefälle des Fluss-Rauschens
        let b = ring_best(spawn, 20.0, 400.0, |x, z| shape(seed, x, z).2 * 40.0 + ((x - spawn[0]).powi(2) + (z - spawn[2]).powi(2)).sqrt() * 0.05);
        let f = |x: f32, z: f32| fbm(x / 1100.0, z / 1100.0, seed ^ 0x7E7E, 3);
        let grad = |b: [f32; 2]| (f(b[0] + 1.0, b[1]) - f(b[0] - 1.0, b[1]), f(b[0], b[1] + 1.0) - f(b[0], b[1] - 1.0));
        // auf die Mittellinie ziehen (Newton-Schritte entlang des Gefälles)
        let mut b = b;
        for _ in 0..5 {
            let (gx, gz) = grad(b);
            let e = (f(b[0], b[1]) - 0.5) * 2.0 / (gx * gx + gz * gz).max(1e-12);
            b = [b[0] - e * gx, b[1] - e * gz];
        }
        let (gx, gz) = grad(b);
        let l = (gx * gx + gz * gz).sqrt().max(1e-9);
        let (dx, dz) = (gx / l, gz / l);
        let mut half = RIVER_W;
        while half < 40.0 && (shape(seed, b[0] + dx * half, b[1] + dz * half).2 < 1.4 || shape(seed, b[0] - dx * half, b[1] - dz * half).2 < 1.4) {
            half += 1.0;
        }
        let wl = shape(seed, b[0], b[1]).1;
        Valley { spawn, camp, circle, ruin, bridge: [b[0], wl, b[1]], bridge_dir: [dx, dz, half + 1.5] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitgleich_und_im_rahmen() {
        let a = chunk(7, [64, 1, 64]);
        assert_eq!(a, chunk(7, [64, 1, 64]));
        assert_ne!(a, chunk(8, [64, 1, 64]));
        for i in 0..2000 {
            let h = height(20261203, (i * 37 % 4096) as f32, (i * 91 % 4096) as f32);
            assert!((28.0..300.0).contains(&h), "{h}");
        }
        let hs = Heights::new(1, 0, 0, 36);
        let v = Valley::new(20261203);
        assert!(shape(20261203, v.bridge[0], v.bridge[2]).2 < 0.5, "{v:?}");
        let (lo, hi) = hs.layers();
        assert!(lo <= hi && hi < WY);
    }

    #[test]
    fn ueberlagerung_trifft_rand() {
        let k = [3, 1, 3];
        let hs = Heights::new(1, k[0] * CS - 2, k[2] * CS - 2, CS + 4);
        let mut f = Vec::new();
        padded(k, &hs, &mut f);
        let mut nb = vec![Vox::default(); VOL];
        nb[crate::vox::idx(0, 5, 5)] = Vox { d: 255, m: mat::SNOW };
        overlay(&mut f, k, [4, 1, 3], &nb); // rechter Nachbar: seine x = 0 ist unsere gepolsterte x = 33
        assert_eq!(f[((6 * 34) + 6) * 34 + 33], Vox { d: 255, m: mat::SNOW });
        assert_eq!(f[((6 * 34) + 6) * 34 + 32].m == mat::SNOW, false);
    }
}
