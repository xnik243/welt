//! Pflanzen-, Stein- und Bauwerk-Instanzen für die GPU sammeln: nur Spalten im (erweiterten) Sichtkegel, LOD je Instanz nach Abstand,
//! Ruinen nah mit Fenstern, fern als Platten (`ruin_near`),
//! ferne Bäume als Impostor (tree_impostors), Schattenbänder für die zwei Kaskaden, dazu das Flusswasser der sichtbaren Spalten.
//! Ein: geladene Spalten (`Col`), Modelle, Auge, Blick, Stufe. Aus: Instanz-Bytes + Zeichenaufrufe (`PlantDraw`), Impostor-Bereich, Wasser.
//! Tuning: `config` (REBUILD_MOVE, CULL_MARGIN, CULL_ALWAYS, imp_dist je Stufe) und `ranges` (LOD-Abstände je Art).
//! Leistung: Neubau nur bei ≥ 6 m Bewegung, Blick über den Kegelrand oder neuen Spalten (rate-begrenzt); Puffer werden wiederverwendet.
//! Ein Draw-Call je Modell × LOD (Instancing über alle Spalten), einer für alle Impostor.
use crate::config::{self, RenderLodConfig};
use crate::foliage_culling as cull;
use crate::gfx::{ModelInfo, PlantDraw};
use crate::tree_impostors as imp;
use crate::Col;
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use welt_shared::vox::CS;

/// Sichtweiten je Art (welt_shared::flora::Art): bis LOD 0, bis LOD 1, sichtbar bis; `far` = Sichtweite, `q` = Stufenfaktor.
fn ranges(art: u32, far: f32, q: f32) -> [f32; 3] {
    match art {
        0 => [45.0, 130.0, far],
        1 => [25.0, 60.0, 170.0],
        2 => [55.0 * q; 3],
        3 => [38.0 * q; 3],
        4 => [35.0, 90.0, 320.0],
        5 => [40.0 * q; 3],
        _ => [far; 3],
    }
}

#[derive(Default)]
pub struct Foliage {
    /// (Modell × 3 LOD) × 3 Schattenbänder
    buckets: Vec<Vec<u8>>,
    imp: Vec<u8>,
    pub inst: Vec<u8>,
    pub draws: Vec<PlantDraw>,
    /// Impostor im Instanzpuffer: (erste, Anzahl)
    pub imp_range: (u32, u32),
    pub water: Vec<u8>,
    at: Vec3,
    dir: Vec3,
    pub dirty: bool,
    t: f64,
    /// Dreiecke der Pflanzen (Bild, Schatten nah, Schatten fern)
    pub tris: [u32; 3],
    /// Spalten in der letzten Liste / insgesamt
    pub cols: [u32; 2],
}

impl Foliage {
    /// Nach dem Laden der Modelle (Anzahl der Modelle).
    pub fn reset(&mut self, models: usize) {
        self.buckets = vec![Vec::new(); models * 9];
        self.at = Vec3::splat(-1e9);
        self.dirty = true;
    }

    /// Liste neu bauen, wenn nötig; `true`, wenn sie neu ist (dann hochladen).
    #[allow(clippy::too_many_arguments)]
    pub fn rebuild(&mut self, cols: &HashMap<[i32; 2], Col>, models: &[ModelInfo], eye: Vec3, dir: Vec3, aspect: f32, cfg: &RenderLodConfig, now: f64) -> bool {
        let moved = Vec2::new(eye.x - self.at.x, eye.z - self.at.z).length() > config::REBUILD_MOVE;
        let turned = self.dir.dot(dir) < (config::CULL_MARGIN * 0.7).cos();
        if self.buckets.is_empty() || !(moved || turned || (self.dirty && now - self.t > 300.0)) {
            return false;
        }
        self.dirty = false;
        self.at = eye;
        self.dir = dir;
        self.t = now;
        for b in &mut self.buckets {
            b.clear();
        }
        self.imp.clear();
        self.water.clear();
        let far = (cfg.radius * CS) as f32;
        let q = cfg.small_q;
        let (i0, i1) = (cfg.imp_dist - cfg.imp_fade, cfg.imp_dist + cfg.imp_fade);
        let pl = cull::widened(eye, dir, config::FOV_Y_DEG.to_radians(), aspect, config::CULL_MARGIN, far + 64.0);
        let f32_at = |r: &[u8], i: usize| f32::from_le_bytes([r[i], r[i + 1], r[i + 2], r[i + 3]]);
        self.cols = [0, cols.len() as u32];
        for (c, col) in cols {
            let (x, z) = ((c[0] * CS) as f32, (c[1] * CS) as f32);
            let cd = Vec2::new(x + 16.0 - eye.x, z + 16.0 - eye.z).length() - 23.0;
            if cd > far {
                continue;
            }
            let (p, py) = (config::COL_PAD_XZ, config::COL_PAD_Y);
            if cd > config::CULL_ALWAYS && !cull::in_planes(&pl, Vec3::new(x - p, col.y[0] - 4.0, z - p), Vec3::new(x + 32.0 + p, col.y[1] + py, z + 32.0 + p)) {
                continue;
            }
            self.cols[0] += 1;
            self.water.extend_from_slice(&col.water);
            let ruin = if cd < cfg.ruin_near { &col.ruin } else { &col.ruin_far };
            for (list, small) in [(&col.big, false), (&col.small, true), (ruin, false), (&col.bau, false)] {
                if small && cd > config::SMALL_MAX * q {
                    continue;
                }
                for rec in list.chunks_exact(32) {
                    let m = u16::from_le_bytes([rec[28], rec[29]]) as usize;
                    let Some(mi) = models.get(m) else { continue };
                    let d = Vec2::new(f32_at(rec, 0) - eye.x, f32_at(rec, 8) - eye.z).length();
                    if imp::is_tree(m) && d > i0 {
                        imp::push(&mut self.imp, rec, mi.h, mi.r);
                        if d > i1 {
                            continue;
                        }
                    }
                    let r = ranges(mi.art, far, q);
                    let lod = if d < r[0] { 0 } else if d < r[1] { 1 } else if d < r[2] { 2 } else { continue };
                    let band = config::SH_BAND.iter().position(|&b| d < b).unwrap_or(2);
                    self.buckets[(m * 3 + lod) * 3 + band].extend_from_slice(rec);
                }
            }
        }
        self.inst.clear();
        self.draws.clear();
        for (i, b) in self.buckets.chunks_exact(3).enumerate() {
            let n = [0, 1, 2].map(|k| b[k].len() as u32 / 32);
            if n.iter().sum::<u32>() > 0 {
                self.draws.push(PlantDraw { m: (i / 3) as u16, lod: (i % 3) as u8, start: (self.inst.len() / 32) as u32, n: n[0] + n[1] + n[2], sh: [n[0], n[0] + n[1]] });
                b.iter().for_each(|b| self.inst.extend_from_slice(b));
            }
        }
        self.imp_range = ((self.inst.len() / 32) as u32, (self.imp.len() / 32) as u32);
        self.inst.extend_from_slice(&self.imp);
        self.tris = [self.imp_range.1 * 2, 0, 0];
        for d in &self.draws {
            let Some(m) = models.get(d.m as usize) else { continue };
            let t = |l: usize| (m.lods[l][1] + m.lods[l][2]) / 3;
            let l = d.lod as usize;
            self.tris[0] += d.n * t(l);
            if m.art != 3 {
                self.tris[1] += d.sh[0] * t(l);
                if m.art != 2 && m.art != 5 {
                    self.tris[2] += d.sh[1] * t(2);
                }
            }
        }
        true
    }
}
