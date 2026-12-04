//! Fernsicht: grobes Gelände-Netz bis zum Horizont (ohne Voxel), damit aus dem Tal die echte Nordkette und das Mittelgebirge zu sehen sind.
//! Ein: `geo` (Höhen 2 m und Maske im Datenkasten, Fernsicht-Raster 64 m über den ganzen 16-km-Rahmen). Aus: Eckpunkte (16 B: x, y, z f32,
//! u32 Normale oktaedrisch | Material << 16) und Indizes, einmal beim Start gebaut; gezeichnet mit `vs_far` + demselben `fs_t` wie die Voxel.
//! Tuning: INNER (Rasterweite im Datenkasten), SKIRT (Schürze gegen Spalten), Absenken in Voxel-Reichweite in far_terrain.wgsl.
//! Leistung: ~100 k Eckpunkte, ~190 k Dreiecke, ein Draw-Call; der Tiefentest verwirft es überall, wo Voxel-Gelände davor liegt.
use welt_shared::gen::SNOW_Y;
use welt_shared::geo::{self, FELS, STADT, WALD, WASSER};
use welt_shared::mesh::oct;
use welt_shared::vox::mat;

/// Rasterweite (m) im Datenkasten; außen gilt das Fernsicht-Raster (64 m).
const INNER: f32 = 32.0;
/// Schürze (m) am Rand des Datenkastens: verdeckt Spalten zwischen feinem und grobem Raster.
const SKIRT: f32 = 60.0;
/// Baumgrenze (Welt-y, ~1510 m ü. A.): darunter ist es außerhalb der Karte Wald.
const TREELINE_Y: f32 = 990.0;

/// Material wie beim Voxel-Gelände: Schnee in der Höhe, Fels an Steilhängen, Waldboden, Stadt, Matsch am Wasser, sonst Gras.
fn material(h: f32, slope: f32, m: Option<u8>) -> u32 {
    let m = m.unwrap_or(if h < TREELINE_Y { WALD } else { 0 });
    (if h > SNOW_Y - slope * 30.0 {
        mat::SNOW
    } else if slope > 1.0 || m & FELS != 0 {
        mat::ROCK
    } else if m & WASSER != 0 {
        mat::SAND
    } else if m & STADT != 0 {
        mat::PAVE
    } else if m & WALD != 0 {
        mat::MOSS
    } else {
        mat::GRASS
    }) as u32
}

fn vert(out: &mut Vec<u8>, x: f32, y: f32, z: f32, n: [f32; 3], k: u32) {
    for v in [x, y, z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(oct(n) | k << 16).to_le_bytes());
}

/// Raster mit `n` × `n` Punkten ab (x0, z0) im Abstand `step`; `skip(i, j)` lässt das Viereck (i, j) aus.
fn grid(v: &mut Vec<u8>, idx: &mut Vec<u32>, n: usize, x0: f32, z0: f32, step: f32, h: &dyn Fn(f32, f32) -> f32, m: &dyn Fn(f32, f32) -> Option<u8>, skip: &dyn Fn(usize, usize) -> bool) {
    let base = (v.len() / 16) as u32;
    for j in 0..n {
        for i in 0..n {
            let (x, z) = (x0 + i as f32 * step, z0 + j as f32 * step);
            let y = h(x, z);
            let (gx, gz) = ((h(x + step, z) - h(x - step, z)) / (2.0 * step), (h(x, z + step) - h(x, z - step)) / (2.0 * step));
            let l = (gx * gx + gz * gz + 1.0).sqrt();
            vert(v, x, y, z, [-gx / l, 1.0 / l, -gz / l], material(y, (gx * gx + gz * gz).sqrt(), m(x, z)));
        }
    }
    let at = |i: usize, j: usize| base + (j * n + i) as u32;
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            if !skip(i, j) {
                idx.extend([at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)]);
            }
        }
    }
}

/// Netz bauen: feines Raster über dem Datenkasten (mit Schürze), grobes Raster über dem ganzen Rahmen mit Loch für den Kasten.
pub fn build() -> (Vec<u8>, Vec<u32>) {
    let g = geo::get();
    let (mut v, mut idx) = (Vec::new(), Vec::new());
    // innen
    let n = (g.size / INNER) as usize + 1;
    let hi = |x: f32, z: f32| g.height(x, z);
    grid(&mut v, &mut idx, n, g.x0, g.z0, INNER, &hi, &|x, z| Some(g.mask_at(x, z)), &|_, _| false);
    // Schürze: Randpunkte doppelt, SKIRT tiefer, beidseitig
    let b = g.bounds();
    let edge: Vec<(f32, f32)> = (0..n - 1)
        .map(|k| (b[0] + k as f32 * INNER, b[1]))
        .chain((0..n - 1).map(|k| (b[2], b[1] + k as f32 * INNER)))
        .chain((0..n - 1).map(|k| (b[2] - k as f32 * INNER, b[3])))
        .chain((0..n - 1).map(|k| (b[0], b[3] - k as f32 * INNER)))
        .collect();
    for (k, &(x, z)) in edge.iter().enumerate() {
        let (x1, z1) = edge[(k + 1) % edge.len()];
        let s = (v.len() / 16) as u32;
        let (y0, y1) = (hi(x, z), hi(x1, z1));
        let mk = material(y0, 0.0, Some(g.mask_at(x, z)));
        for (px, py, pz) in [(x, y0, z), (x1, y1, z1), (x, y0 - SKIRT, z), (x1, y1 - SKIRT, z1)] {
            vert(&mut v, px, py, pz, [0.0, 1.0, 0.0], mk);
        }
        idx.extend([s, s + 2, s + 1, s + 1, s + 2, s + 3, s, s + 1, s + 2, s + 1, s + 3, s + 2]);
    }
    // außen: Fernsicht-Raster (Punkt (i, j) bei ((i + 0.5)·res, (j + 0.5)·res)), Eckpunkte auf Vielfachen von res
    let (fr, fnn) = (g.far_res, g.far_n);
    let ho = |x: f32, z: f32| {
        let (u, w) = ((x / fr - 0.5).clamp(0.0, (fnn - 1) as f32), (z / fr - 0.5).clamp(0.0, (fnn - 1) as f32));
        let (i, j) = (u.floor() as usize, w.floor() as usize);
        let (fx, fz) = (u - i as f32, w - j as f32);
        let (a, b, c, d) = (g.far_at(i, j), g.far_at(i + 1, j), g.far_at(i, j + 1), g.far_at(i + 1, j + 1));
        a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
    };
    let (k0, k1) = ((b[0] / fr).round() as usize, (b[2] / fr).round() as usize);
    let inside = |i: usize, j: usize| i >= k0 && i + 1 <= k1 && j >= k0 && j + 1 <= k1;
    grid(&mut v, &mut idx, fnn + 1, 0.0, 0.0, fr, &ho, &|_, _| None, &inside);
    (v, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netz_deckt_rahmen_und_ist_klein() {
        geo::test_init();
        let (v, idx) = build();
        let n = v.len() / 16;
        assert!(idx.iter().all(|&i| (i as usize) < n));
        assert!(idx.len() / 3 < 260_000, "{} Dreiecke", idx.len() / 3);
        // höchster Punkt: Nordkette/Karwendel über 2200 m ü. A.
        let top = v.chunks_exact(16).map(|c| f32::from_le_bytes([c[4], c[5], c[6], c[7]])).fold(f32::MIN, f32::max);
        assert!(top + geo::get().y0_m > 2200.0, "{top}");
    }
}
