//! Sichtkegel-Auswahl (View-Frustum-Culling) auf Hüllkörper-Ebene: Chunks, Pflanzen-Spalten, Stadt-Zellen.
//! Ein: View-Projektion bzw. Auge + Blick. Aus: 6 Ebenen, Test „Kasten im Kegel?“.
//! Tuning: `config::CULL_MARGIN` (erweiterter Kegel, damit die Pflanzenliste nicht bei jeder Mausbewegung neu entsteht).
//! Leistung: 6 Skalarprodukte je Kasten, keine Allokation.
use glam::{Mat4, Vec3, Vec4};

/// Ebenen (links, rechts, unten, oben, nah, fern) aus einer View-Projektion; innen ist positiv.
pub fn planes(m: Mat4) -> [Vec4; 6] {
    let r = |i| m.row(i);
    [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1), r(2), r(3) - r(2)]
}

/// Liegt der Kasten lo..hi (teilweise) im Kegel?
pub fn in_planes(p: &[Vec4; 6], lo: Vec3, hi: Vec3) -> bool {
    p.iter().all(|pl| pl.truncate().dot(Vec3::select(pl.truncate().cmpgt(Vec3::ZERO), hi, lo)) + pl.w >= 0.0)
}

/// Kegel um `margin` (Radiant) nach allen Seiten weiter als die Kamera (Bildwinkel `fov_y`, Seitenverhältnis `aspect`).
pub fn widened(eye: Vec3, dir: Vec3, fov_y: f32, aspect: f32, margin: f32, far: f32) -> [Vec4; 6] {
    let half_x = (aspect * (fov_y * 0.5).tan()).atan();
    let fy = (fov_y + 2.0 * margin).min(3.0);
    let hx = (half_x + margin).min(1.5);
    let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    planes(Mat4::perspective_rh(fy, hx.tan() / (fy * 0.5).tan(), 0.5, far) * Mat4::look_to_rh(eye, dir, up))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kegel_vorn_ja_hinten_nein() {
        let p = widened(Vec3::ZERO, Vec3::NEG_Z, 70f32.to_radians(), 1.78, 0.3, 1000.0);
        let b = |c: Vec3| in_planes(&p, c - Vec3::splat(5.0), c + Vec3::splat(5.0));
        assert!(b(Vec3::new(0.0, 0.0, -100.0)));
        assert!(!b(Vec3::new(0.0, 0.0, 100.0)));
        // knapp neben dem Bildrand (Halbwinkel ~51°), aber im erweiterten Kegel (~68°)
        assert!(b(Vec3::new(100.0 * 1.6, 0.0, -100.0)));
        assert!(!b(Vec3::new(100.0 * 4.0, 0.0, -100.0)));
        assert!(!b(Vec3::new(0.0, 0.0, -1200.0)));
    }
}
