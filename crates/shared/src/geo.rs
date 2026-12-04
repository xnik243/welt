//! Echtes Gelände (Innsbruck) aus `web/assets/terrain.bin`: Höhen und Maske im 2-m-Raster, Wasserspiegel im 8-m-Raster.
//! Jeder Prozess und jeder Worker lädt die Datei einmal (`init`), danach liest der Generator nur noch daraus.
//! Nur f32-Grundrechenarten und floor: Browser (wasm) und Server rechnen bitgleich.
//!
//! terrain.bin „WT02“, alles little endian:
//!   f64 gk[2]  Gauß-Krüger EPSG:31254 der Welt-Ecke (0, 0): E = gk[0] + x, N = gk[1] − z
//!   f32 x0, z0, size, res, y0_m, y_span, wres, start[3]
//!   u32 n, wn, len_h, len_m, len_w, len_flow, far_n; f32 far_res; u32 len_far, len_city
//!   danach sechs Deflate-Blöcke (roh, miniz_oxide): Höhen u16 n² (je Zeile als Differenzen), Maske u8 n², Wasser u16 wn² (je Zeile
//!   als Differenzen), Strömung i8 wn² × 2 (x, z in m/s · 50, Teiche 0), Fernsicht-Höhen u16 far_n² über den ganzen Weltrahmen
//!   (Punkt (i, j) bei x = (i + 0.5)·far_res, je Zeile als Differenzen), Stadt (Format in `city`).
//! Rasterpunkt (i, j) liegt bei x = x0 + (i + 0.5)·res, z = z0 + (j + 0.5)·res; Zeilen laufen von Nord nach Süd.
//! Höhe und Wasser: Welt-y = v · y_span / 65535 (Welt-y 0 = y0_m über Adria); Wasser 0 = kein Wasser.
use std::sync::OnceLock;

/// Bits der Maske (terrain_mask.bin).
pub const WALD: u8 = 1;
pub const WASSER: u8 = 2;
pub const WEG: u8 = 4;
pub const FELS: u8 = 8;
pub const STADT: u8 = 16;
pub const GEBAEUDE: u8 = 32;
pub const BRUECKE: u8 = 64;

pub struct Geo {
    pub gk: [f64; 2],
    pub x0: f32,
    pub z0: f32,
    pub size: f32,
    pub res: f32,
    pub y0_m: f32,
    pub y_span: f32,
    pub wres: f32,
    /// Startort (Füße) aus der Pipeline.
    pub start: [f32; 3],
    pub n: usize,
    pub wn: usize,
    k: f32,
    h: Vec<u16>,
    mask: Vec<u8>,
    water: Vec<u16>,
    flow: Vec<i8>,
    pub far_n: usize,
    pub far_res: f32,
    far: Vec<u16>,
    pub city: crate::city::City,
}

static GEO: OnceLock<Geo> = OnceLock::new();

/// Geodaten setzen (ein zweiter Aufruf ändert nichts).
pub fn init(b: &[u8]) -> Result<(), String> {
    if GEO.get().is_none() {
        let _ = GEO.set(parse(b)?);
    }
    Ok(())
}

pub fn get() -> &'static Geo {
    GEO.get().expect("Geodaten nicht geladen: erst geo::init(terrain.bin)")
}

pub fn loaded() -> bool {
    GEO.get().is_some()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_file(path: &str) -> Result<(), String> {
    init(&std::fs::read(path).map_err(|e| format!("{path}: {e} (erst welt-pack --nur-gelaende)"))?)
}

/// Für Tests aller Crates: web/assets/terrain.bin des Arbeitsbereichs.
#[cfg(not(target_arch = "wasm32"))]
pub fn test_init() {
    load_file(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/assets/terrain.bin")).unwrap();
}

pub fn parse(b: &[u8]) -> Result<Geo, String> {
    if b.len() < 100 || &b[..4] != b"WT02" {
        return Err("terrain.bin: kein WT02 (welt-pack --nur-gelaende neu laufen lassen)".into());
    }
    let f64_at = |o: usize| f64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let f32_at = |i: usize| f32::from_le_bytes(b[20 + i * 4..24 + i * 4].try_into().unwrap());
    let u32_at = |i: usize| u32::from_le_bytes(b[60 + i * 4..64 + i * 4].try_into().unwrap()) as usize;
    let (n, wn, far_n) = (u32_at(0), u32_at(1), u32_at(6));
    let lens = [u32_at(2), u32_at(3), u32_at(4), u32_at(5), u32_at(8), u32_at(9)];
    let mut o = 100;
    let mut blob = |i: usize, len: usize| -> Result<Vec<u8>, String> {
        let l = lens[i];
        let src = b.get(o..o + l).ok_or("terrain.bin: zu kurz")?;
        o += l;
        let v = miniz_oxide::inflate::decompress_to_vec_with_limit(src, len).map_err(|e| format!("terrain.bin: {e:?}"))?;
        (v.len() == len).then_some(v).ok_or_else(|| format!("terrain.bin: Block {i} hat falsche Größe"))
    };
    let undelta = |v: Vec<u8>, w: usize| -> Vec<u16> {
        let mut out = Vec::with_capacity(v.len() / 2);
        for row in v.chunks_exact(w * 2) {
            let mut prev = 0u16;
            for c in row.chunks_exact(2) {
                prev = prev.wrapping_add(u16::from_le_bytes([c[0], c[1]]));
                out.push(prev);
            }
        }
        out
    };
    let h = undelta(blob(0, n * n * 2)?, n);
    let mask = blob(1, n * n)?;
    let water = undelta(blob(2, wn * wn * 2)?, wn);
    let flow = blob(3, wn * wn * 2)?.into_iter().map(|v| v as i8).collect();
    let far = undelta(blob(4, far_n * far_n * 2)?, far_n);
    let cl = lens[5];
    let city_raw = miniz_oxide::inflate::decompress_to_vec_with_limit(b.get(o..o + cl).ok_or("terrain.bin: zu kurz")?, 64 << 20).map_err(|e| format!("terrain.bin Stadt: {e:?}"))?;
    let city = crate::city::parse(&city_raw, f32_at(0), f32_at(1))?;
    let y_span = f32_at(5);
    Ok(Geo {
        gk: [f64_at(4), f64_at(12)],
        x0: f32_at(0),
        z0: f32_at(1),
        size: f32_at(2),
        res: f32_at(3),
        y0_m: f32_at(4),
        y_span,
        wres: f32_at(6),
        start: [f32_at(7), f32_at(8), f32_at(9)],
        n,
        wn,
        k: y_span / 65535.0,
        h,
        mask,
        water,
        flow,
        far_n,
        far_res: f32::from_le_bytes(b[88..92].try_into().unwrap()),
        far,
        city,
    })
}

/// Bilinear im Raster (n × n) an der Rasterstelle (u, v); am Rand festgehalten.
#[inline]
fn bilin(n: usize, u: f32, v: f32, at: impl Fn(usize) -> f32) -> f32 {
    let m = (n - 1) as f32;
    let (u, v) = (u.clamp(0.0, m), v.clamp(0.0, m));
    let (fu, fv) = (u.floor(), v.floor());
    let (fx, fz) = (u - fu, v - fv);
    let (i, j) = (fu as usize, fv as usize);
    let (i1, j1) = ((i + 1).min(n - 1), (j + 1).min(n - 1));
    let (a, b, c, d) = (at(j * n + i), at(j * n + i1), at(j1 * n + i), at(j1 * n + i1));
    a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
}

impl Geo {
    #[inline]
    fn uv(&self, x: f32, z: f32, res: f32) -> (f32, f32) {
        ((x - self.x0) / res - 0.5, (z - self.z0) / res - 0.5)
    }

    /// Geländehöhe (Welt-y in Metern), bilinear zwischen den 2-m-Punkten.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let (u, v) = self.uv(x, z, self.res);
        bilin(self.n, u, v, |i| self.h[i] as f32) * self.k
    }

    /// Masken-Bits des nächsten Rasterpunkts.
    pub fn mask_at(&self, x: f32, z: f32) -> u8 {
        let m = (self.n - 1) as f32;
        let (u, v) = self.uv(x, z, self.res);
        let (i, j) = ((u + 0.5).floor().clamp(0.0, m) as usize, (v + 0.5).floor().clamp(0.0, m) as usize);
        self.mask[j * self.n + i]
    }

    /// Anteil 0..1 der Punkte mit einem der `bits`, bilinear (weiche Ränder).
    pub fn mask_frac(&self, x: f32, z: f32, bits: u8) -> f32 {
        let (u, v) = self.uv(x, z, self.res);
        bilin(self.n, u, v, |i| (self.mask[i] & bits != 0) as u8 as f32)
    }

    /// Wasserspiegel (Welt-y) oder None, wo kein Fluss in der Nähe ist. Bilinear, wenn alle vier Ecken Wasser haben, sonst Mittel der vorhandenen.
    pub fn water(&self, x: f32, z: f32) -> Option<f32> {
        let n = self.wn;
        let m = (n - 1) as f32;
        let (u, v) = self.uv(x, z, self.wres);
        let (u, v) = (u.clamp(0.0, m), v.clamp(0.0, m));
        let (i, j) = (u.floor() as usize, v.floor() as usize);
        let (i1, j1) = ((i + 1).min(n - 1), (j + 1).min(n - 1));
        let c = [j * n + i, j * n + i1, j1 * n + i, j1 * n + i1].map(|k| self.water[k]);
        if c.iter().all(|&w| w > 0) {
            return Some(bilin(n, u, v, |k| self.water[k] as f32) * self.k);
        }
        let (s, cnt) = c.iter().filter(|&&w| w > 0).fold((0.0f32, 0.0f32), |(s, n), &w| (s + w as f32, n + 1.0));
        (cnt > 0.0).then(|| s / cnt * self.k)
    }

    /// Strömung (m/s, x und z) am nächsten Wasserpunkt; Teiche und Land: 0.
    pub fn flow(&self, x: f32, z: f32) -> [f32; 2] {
        let m = (self.wn - 1) as f32;
        let (u, v) = self.uv(x, z, self.wres);
        let (i, j) = ((u + 0.5).floor().clamp(0.0, m) as usize, (v + 0.5).floor().clamp(0.0, m) as usize);
        let k = (j * self.wn + i) * 2;
        [self.flow[k] as f32 / 50.0, self.flow[k + 1] as f32 / 50.0]
    }

    /// Grobe Höhe (Welt-y) des Fernsicht-Rasters am Punkt (i, j), auch außerhalb des Datenkastens.
    pub fn far_at(&self, i: usize, j: usize) -> f32 {
        self.far[j.min(self.far_n - 1) * self.far_n + i.min(self.far_n - 1)] as f32 * self.k
    }

    /// Weltrand in Metern: [x0, z0, x1, z1].
    pub fn bounds(&self) -> [f32; 4] {
        [self.x0, self.z0, self.x0 + self.size, self.z0 + self.size]
    }

    /// Chunk-Spalten mit Gelände: [cx0, cz0, cx1, cz1) (Rand ausschließlich).
    pub fn ck(&self) -> [i32; 4] {
        self.bounds().map(|v| (v / crate::vox::CS as f32).floor() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn innsbruck_plausibel() {
        test_init();
        let g = get();
        assert_eq!(g.ck(), [160, 160, 352, 352]);
        let s = g.start;
        let h = g.height(s[0], s[2]);
        assert!((h - s[1]).abs() < 0.5, "Start {s:?}, Höhe {h}");
        // Inn knapp 100 m nördlich des Bezugspunkts (Altstadt bei der Innbrücke): Wasser, etwa 573 m ü. A.
        let c = g.x0 + g.size * 0.5;
        let (x, z) = (0..75 * 75).map(|i| (c + (i % 75 - 37) as f32 * 4.0, c - (i / 75) as f32 * 2.0)).find(|&(x, z)| g.mask_frac(x, z, WASSER) > 0.9).expect("kein Inn nördlich der Mitte");
        let wl = g.water(x, z).unwrap() + g.y0_m;
        assert!((565.0..580.0).contains(&wl), "Inn {wl}");
        // Norden (kleines z) höher als Süden: Nordkette
        assert!(g.height(c, g.z0 + 100.0) > g.height(c, g.z0 + g.size - 100.0) + 200.0);
    }
}
