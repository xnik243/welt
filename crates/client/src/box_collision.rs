//! Kollision mit Stadt-Quadern (Ruinenwände, Sockel, Geländer, Innmauer, Wahrzeichen): Punkt im gedrehten Quader?
//! Ein: geladene Spalten (`Col::ruin`, `Col::bau`, 32-B-Instanzen), Spielerort. Aus: `hit(p)` für `Terrain::solid`.
//! Geneigte Quader (Bögen, Dachplatten, Anlaufbahn) zählen nicht mit; begehbare Brücken sind Voxel im Generator.
//! Tuning: config::BOX_NEAR (Umkreis), config::BOX_MOVE (Neubau ab Bewegung). Leistung: Liste mit wenigen hundert Quadern, Neubau selten.
use crate::config;
use crate::Col;
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use welt_shared::vox::CS;

/// Seitlicher Spielraum (m) um jeden Quader.
const PAD: f32 = 0.1;

#[derive(Default)]
pub struct Boxes {
    /// je Quader: Mitte x, Fuß y, Mitte z, cos, sin, halbe Länge, Oberkante y, halbe Tiefe
    list: Vec<[f32; 8]>,
    at: Option<Vec3>,
    pub dirty: bool,
}

impl Boxes {
    /// Liste der Quader um `p` neu sammeln, wenn der Spieler weit genug gelaufen ist oder neue Spalten da sind.
    pub fn refresh(&mut self, cols: &HashMap<[i32; 2], Col>, p: Vec3) {
        if self.at.is_some_and(|a| Vec2::new(a.x - p.x, a.z - p.z).length() < config::BOX_MOVE) && !self.dirty {
            return;
        }
        self.at = Some(p);
        self.dirty = false;
        self.list.clear();
        let r = config::BOX_NEAR;
        let f = |r: &[u8], i: usize| f32::from_le_bytes([r[i], r[i + 1], r[i + 2], r[i + 3]]);
        let (c0, c1) = (((p.x - r - 40.0) / CS as f32).floor() as i32, ((p.x + r + 40.0) / CS as f32).floor() as i32);
        let (z0, z1) = (((p.z - r - 40.0) / CS as f32).floor() as i32, ((p.z + r + 40.0) / CS as f32).floor() as i32);
        for cz in z0..=z1 {
            for cx in c0..=c1 {
                let Some(col) = cols.get(&[cx, cz]) else { continue };
                for rec in col.ruin.chunks_exact(32).chain(col.bau.chunks_exact(32)) {
                    if rec[31] != 0 {
                        continue;
                    }
                    let (x, y, z, yaw) = (f(rec, 0), f(rec, 4), f(rec, 8), f(rec, 12));
                    let (sx, sy, sz) = (f(rec, 16), f(rec, 20), f(rec, 24));
                    if Vec2::new(x - p.x, z - p.z).length() - 0.5 * (sx + sz) > r {
                        continue;
                    }
                    self.list.push([x, y, z, yaw.cos(), yaw.sin(), sx * 0.5 + PAD, y + sy, sz * 0.5 + PAD]);
                }
            }
        }
    }

    /// Liegt `p` in einem der Quader?
    pub fn hit(&self, p: Vec3) -> bool {
        self.list.iter().any(|b| {
            if p.y < b[1] || p.y > b[6] {
                return false;
            }
            // Umkehrung von yrot (scene.wgsl): Welt → Quader
            let (dx, dz) = (p.x - b[0], p.z - b[2]);
            let lx = dx * b[3] - dz * b[4];
            let lz = dx * b[4] + dz * b[3];
            lx.abs() < b[5] && lz.abs() < b[7]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gedrehte_wand() {
        let mut b = Boxes::default();
        // 10 m lange Wand entlang x, um 90° gedreht: dann entlang −z (yrot: x → (cos, −sin))
        let yaw = std::f32::consts::FRAC_PI_2;
        b.list.push([0.0, 0.0, 0.0, yaw.cos(), yaw.sin(), 5.0, 3.0, 0.3]);
        assert!(b.hit(Vec3::new(0.0, 1.0, -4.0)));
        assert!(!b.hit(Vec3::new(4.0, 1.0, 0.0)));
        assert!(!b.hit(Vec3::new(0.0, 3.5, -4.0)));
    }
}
