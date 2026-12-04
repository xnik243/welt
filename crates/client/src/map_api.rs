//! Schnittstelle für die Karte (web/interactive_map.js) und die Regions-Anzeige (web/region_hud.js): Ort, Blick, Höhe, Teleport.
//! Ein: Ziel auf der Karte (Welt x, z). Aus: `where_am_i` = [x, y, z, Blick (rad, 0 = Norden, im Uhrzeigersinn), Höhe m ü. A.];
//! `teleport` setzt die Füße 2 m über Boden oder Brückenfahrbahn, nie ins Wasser oder in einen Gebäude-Grundriss (Suche bis 40 m).
//! Tuning: config::ALLOW_MAP_TELEPORT. Leistung: nur Abfragen, wenn die Karte offen ist bzw. zweimal je Sekunde für die Anzeige.
use crate::{config, Game};
use glam::Vec3;
use std::f32::consts::TAU;
use wasm_bindgen::prelude::*;
use welt_shared::gen;
use welt_shared::geo::{self, GEBAEUDE, WASSER};

#[wasm_bindgen]
impl Game {
    pub fn where_am_i(&self) -> Vec<f32> {
        let f = self.look();
        let y0 = if geo::loaded() { geo::get().y0_m } else { 0.0 };
        vec![self.pos.x, self.pos.y, self.pos.z, f.x.atan2(-f.z), self.pos.y + y0]
    }

    /// Spieler nach (x, z) versetzen; `false`, wenn abgeschaltet oder kein sicherer Platz in der Nähe ist.
    pub fn teleport(&mut self, x: f32, z: f32) -> bool {
        if !config::ALLOW_MAP_TELEPORT || !geo::loaded() {
            return false;
        }
        let (g, seed) = (geo::get(), self.t.seed);
        let b = g.bounds();
        let ok = |x: f32, z: f32| {
            x > b[0] + 40.0 && z > b[1] + 40.0 && x < b[2] - 40.0 && z < b[3] - 40.0 && g.mask_frac(x, z, WASSER | GEBAEUDE) == 0.0 && gen::shape(seed, x, z).2 > 2.5
        };
        let spot = (0..=20)
            .flat_map(|r| {
                let n = (r * 6).max(1);
                (0..n).map(move |k| {
                    let a = k as f32 / n as f32 * TAU;
                    (x + a.cos() * r as f32 * 2.0, z + a.sin() * r as f32 * 2.0)
                })
            })
            .find(|&(x, z)| ok(x, z));
        let Some((x, z)) = spot else { return false };
        let y = gen::height(seed, x, z).max(gen::deck(x, z).0) + 2.0;
        self.pos = Vec3::new(x, y, z);
        self.vel = Vec3::ZERO;
        true
    }
}
