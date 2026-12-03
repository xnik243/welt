//! Gelände aus dem Seed. Nur +, *, floor und sqrt: Browser (wasm) und Server rechnen bitgleich.
//! Höhe je Spalte (Großform + Hügel + Bergkämme), daraus Dichte und Material je Zelle.
use crate::vox::{mat, Key, Vox, CS, SLOPE, SURF, VOL, WY};

fn hash(x: i32, z: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

#[inline]
fn rnd(x: i32, z: i32, s: u32) -> f32 {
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
fn fbm(mut x: f32, mut z: f32, s: u32, oct: u32) -> f32 {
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

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Geländehöhe in Metern (etwa 30..270).
pub fn height(seed: u32, x: f32, z: f32) -> f32 {
    let c = fbm(x / 1400.0, z / 1400.0, seed, 4);
    let hills = fbm(x / 170.0, z / 170.0, seed ^ 0x5151, 5);
    let m = smooth(0.52, 0.78, c);
    let r = if m > 0.0 { ridged(x / 520.0, z / 520.0, seed ^ 0xA3A3, 5) } else { 0.0 };
    30.0 + c * 60.0 + hills * 20.0 * (0.5 + c) + r * m * 160.0
}

/// Dichte an einer Probe ohne Änderungen (gleiche Formel wie `vox`).
pub fn density(seed: u32, x: i32, y: i32, z: i32) -> u8 {
    (128.0 + (height(seed, x as f32, z as f32) - y as f32) * SLOPE).clamp(0.0, 255.0) as u8
}

/// Dichte und Material einer Zelle aus Spaltenhöhe und Steigung.
#[inline]
pub fn vox(h: f32, slope: f32, y: i32) -> Vox {
    let depth = h - y as f32;
    let d = (128.0 + depth * SLOPE).clamp(0.0, 255.0) as u8;
    if d < SURF {
        return Vox { d, m: mat::AIR };
    }
    let m = if slope > 1.0 || depth > 4.0 + (1.0 - slope) * 2.0 {
        mat::ROCK
    } else if h > 215.0 - slope * 30.0 {
        mat::SNOW
    } else if h < 33.0 {
        mat::SAND
    } else if depth < 1.2 && slope < 0.6 {
        mat::GRASS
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
}

impl Heights {
    pub fn new(seed: u32, x0: i32, z0: i32, n: i32) -> Heights {
        let h = (0..n * n).map(|i| height(seed, (x0 + i % n) as f32, (z0 + i / n) as f32)).collect();
        Heights { x0, z0, n, h }
    }
    #[inline]
    pub fn at(&self, x: i32, z: i32) -> f32 {
        self.h[((z - self.z0) * self.n + (x - self.x0)) as usize]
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
                v.push(vox(hs.at(wx, wz), hs.slope(wx, wz), o[1] + y));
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
                out.push(vox(hs.at(wx, wz), hs.slope(wx, wz), o[1] + y));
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
