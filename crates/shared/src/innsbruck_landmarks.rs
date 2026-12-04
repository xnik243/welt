//! Wahrzeichen Innsbrucks an ihren echten OSM-Orten, je eines mit eigenem Baumeister aus Quadern (später durch glTF ersetzbar):
//! Triumphpforte, Annasäule, Stadtturm, Goldenes Dachl, Dom zu St. Jakob (Turmstümpfe), Bergiselschanze (Turm, Kopf, Anlaufbahn).
//! Ein: `geo::get().city.heroes` (Ort, Hauptachse yaw = atan2(dx, dz), Größe), Geländehöhe. Aus: Quader-Instanzen in `bau` (immer sichtbar).
//! Tuning: Maße stehen in den Baumeistern (Meter, grob nach Fotos/Plänen). Leistung: wenige hundert Quader insgesamt, einmal je Spalte.
use crate::city::{Hero, HERO_KEYS};
use crate::flora::STEIN;
use crate::geo::{self, GEBAEUDE};
use crate::innsbruck_ruins::{put, tint};
use std::f32::consts::{FRAC_PI_4, PI};

/// Ortsrahmen eines Wahrzeichens: Mitte, Hauptachse u, Querachse v, Bodenhöhe.
struct Fr<'a> {
    c: [f32; 2],
    u: [f32; 2],
    v: [f32; 2],
    y: f32,
    out: &'a mut Vec<u8>,
}

impl Fr<'_> {
    fn at(&self, a: f32, b: f32) -> [f32; 2] {
        [self.c[0] + self.u[0] * a + self.v[0] * b, self.c[1] + self.u[1] * a + self.v[1] * b]
    }
    /// Quader mit Mitte (a, b): Länge `la` entlang u (bzw. v, wenn `quer`), Tiefe `lb`, Höhe y0..y1 über dem Boden, Neigung `roll` in Längsrichtung.
    #[allow(clippy::too_many_arguments)]
    fn bx(&mut self, a: f32, b: f32, la: f32, lb: f32, y0: f32, y1: f32, tn: u8, roll: f32, quer: bool) {
        let p = self.at(a, b);
        let d = if quer { self.v } else { self.u };
        put(self.out, [p[0], self.y + y0, p[1]], (-d[1]).atan2(d[0]), [la, y1 - y0, lb], STEIN, tn, roll);
    }
    /// Quader um 45° gedreht (für Achtecke aus zwei Quadern).
    fn bx45(&mut self, a: f32, b: f32, s: f32, y0: f32, y1: f32, tn: u8) {
        let p = self.at(a, b);
        let yaw = (-self.u[1]).atan2(self.u[0]);
        for k in 0..2 {
            put(self.out, [p[0], self.y + y0, p[1]], yaw + k as f32 * FRAC_PI_4, [s, y1 - y0, s], STEIN, tn, 0.0);
        }
    }
    /// Rundbogen quer zur Achse (Öffnung entlang u): Mitte b, halbe Weite r, Kämpfer bei y, Tiefe `dep`, aus vier Sehnen.
    fn arch(&mut self, a: f32, b: f32, r: f32, y: f32, dep: f32, tn: u8) {
        let pt = |t: f32| (b + r * t.cos(), y + r * t.sin());
        for k in 0..4 {
            let (p0, p1) = (pt(PI * (1.0 - k as f32 / 4.0)), pt(PI * (1.0 - (k + 1) as f32 / 4.0)));
            let (db, dy) = (p1.0 - p0.0, p1.1 - p0.1);
            self.bx(a, (p0.0 + p1.0) * 0.5, (db * db + dy * dy).sqrt() + 0.15, dep, (p0.1 + p1.1) * 0.5, (p0.1 + p1.1) * 0.5 + 0.5, tn, dy.atan2(db), true);
        }
    }
}

/// Wahrzeichen, deren Mitte in Spalte `c` liegt.
pub fn column(c: [i32; 2], bau: &mut Vec<u8>) {
    let g = geo::get();
    let cs = crate::vox::CS as f32;
    for h in &g.city.heroes {
        if [(h.x / cs).floor() as i32, (h.z / cs).floor() as i32] != c {
            continue;
        }
        let u = [h.yaw.sin(), h.yaw.cos()];
        let mut f = Fr { c: [h.x, h.z], u, v: [-u[1], u[0]], y: g.height(h.x, h.z), out: bau };
        match HERO_KEYS.get(h.key as usize).copied() {
            Some("triumphpforte") => triumphpforte(&mut f),
            Some("annasaeule") => annasaeule(&mut f),
            Some("stadtturm") => stadtturm(&mut f, h),
            Some("goldenes_dachl") => goldenes_dachl(&mut f, h),
            Some("dom") => dom(&mut f, h),
            Some("bergisel") => bergisel(&mut f, h),
            _ => {}
        }
    }
}

/// Dreibogiges Tor quer über der Maria-Theresien-Straße (Straße entlang u).
fn triumphpforte(f: &mut Fr) {
    let st = tint(0, 20.0);
    let dep = 5.0;
    for s in [-1.0, 1.0] {
        f.bx(0.0, s * 7.25, 2.5, dep, -1.0, 8.6, st, 0.0, true); // äußere Pfeiler
        f.bx(0.0, s * 3.0, 1.2, dep, -1.0, 8.6, st, 0.0, true); // innere Pfeiler
        f.bx(0.0, s * 4.8, 2.4, dep, 4.2, 8.6, st, 0.0, true); // über den Seitenbögen
        f.arch(0.0, s * 4.8, 1.2, 3.0, dep, st);
        f.bx(0.0, s * 7.25, 2.9, dep + 0.5, -1.0, 0.9, st, 0.0, true); // Sockel
    }
    f.bx(0.0, 0.0, 4.8, dep, 7.4, 8.6, st, 0.0, true);
    f.arch(0.0, 0.0, 2.4, 5.0, dep, st);
    f.bx(0.0, 0.0, 17.6, dep + 0.6, 8.6, 9.6, st, 0.0, true); // Gebälk
    f.bx(0.0, -1.5, 9.0, dep - 0.4, 9.6, 13.5, st, 0.0, true); // Attika, rechts abgebrochen
    f.bx(0.0, 4.4, 3.2, dep - 0.4, 9.6, 11.8, st, 0.04, true);
    f.bx(0.0, -4.5, 1.0, 1.0, 13.5, 15.2, tint(5, 14.0), 0.0, true); // Figurenrest
}

/// Säule auf Sockel mit Eckfiguren, oben die Madonna.
fn annasaeule(f: &mut Fr) {
    let (st, red, fig) = (tint(0, 17.0), tint(2, 13.0), tint(7, 7.0));
    f.bx(0.0, 0.0, 5.2, 5.2, -1.0, 0.5, st, 0.0, false);
    f.bx(0.0, 0.0, 3.0, 3.0, 0.5, 3.5, st, 0.0, false);
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        f.bx(a * 2.1, b * 2.1, 0.6, 0.6, 0.5, 2.2, fig, 0.0, false);
    }
    f.bx45(0.0, 0.0, 0.85, 3.5, 13.0, red);
    f.bx(0.0, 0.0, 1.4, 1.4, 13.0, 13.6, st, 0.0, false);
    f.bx(0.0, 0.0, 0.7, 0.7, 13.6, 15.6, fig, 0.0, false);
}

/// Stadtturm: Schaft, Umgang, Achteck, Zwiebelhaube, Spitze (leicht geneigt).
fn stadtturm(f: &mut Fr, h: &Hero) {
    let (st, cu) = (tint(0, 15.0), tint(3, 10.0));
    let w = h.len.max(6.0);
    for s in [-1.0, 1.0] {
        f.bx(0.0, s * (w * 0.5 - 0.6), w, 1.2, -1.0, 31.0, st, 0.0, false);
        f.bx(s * (w * 0.5 - 0.6), 0.0, 1.2, w - 2.4, -1.0, 31.0, st, 0.0, false);
        f.bx(0.0, s * (w * 0.5 + 0.55), w + 1.6, 0.3, 31.6, 32.7, st, 0.0, false);
        f.bx(s * (w * 0.5 + 0.55), 0.0, 0.3, w + 1.6, 31.6, 32.7, st, 0.0, false);
    }
    f.bx(0.0, 0.0, w + 1.6, w + 1.6, 31.0, 31.6, st, 0.0, false);
    f.bx45(0.0, 0.0, w * 0.8, 31.6, 39.0, st);
    for (s, y0, y1) in [(0.75, 39.0, 41.0), (0.55, 41.0, 43.0), (0.32, 43.0, 45.0), (0.18, 45.0, 47.5)] {
        f.bx45(0.0, 0.0, w * s, y0, y1, cu);
    }
    f.bx(0.0, 0.0, 0.3, 0.3, 47.5, 51.0, tint(5, 10.0), 0.12, false);
}

/// Prunkerker mit goldenem Dach vor der Fassade des Neuhofs (Straße auf der Seite ohne Gebäude).
fn goldenes_dachl(f: &mut Fr, h: &Hero) {
    let g = geo::get();
    let p = |s: f32| f.at(0.0, s * 5.0);
    let (pa, pb) = (p(1.0), p(-1.0));
    let side = if g.mask_frac(pa[0], pa[1], GEBAEUDE) <= g.mask_frac(pb[0], pb[1], GEBAEUDE) { 1.0 } else { -1.0 };
    let (st, gold) = (tint(1, 16.0), tint(7, 15.0));
    let (w, d) = (h.len.max(5.0), h.wid.max(1.4));
    f.bx(0.0, -side * (d * 0.5 + 0.5), 15.0, 1.0, -1.0, 16.0, tint(2, 13.0), 0.0, false); // Fassade dahinter
    for s in [-1.0, 1.0] {
        f.bx(s * (w * 0.5 - 0.4), 0.0, 0.8, d, -1.0, 3.5, st, 0.0, false);
        f.bx(s * (w * 0.5 - 0.2), side * 0.1, 0.35, d - 0.3, 7.0, 9.6, st, 0.0, false);
        f.bx(s * 1.0, side * (d * 0.5 - 0.2), 0.3, 0.3, 7.0, 9.6, st, 0.0, false);
    }
    f.bx(0.0, 0.0, w, d, 3.5, 6.5, st, 0.0, false);
    f.bx(0.0, side * 0.15, w + 0.3, d + 0.3, 6.5, 7.0, st, 0.0, false);
    f.bx(0.0, 0.0, w + 0.4, d + 0.4, 9.6, 9.9, st, 0.0, false);
    // Dach: Platte zur Straße geneigt, Firstbalken
    f.bx(0.0, side * 0.35, d + 1.4, w + 0.6, 9.9, 10.2, gold, -0.55 * side, true);
    f.bx(0.0, -side * (d * 0.5 - 0.1), w + 0.2, 0.5, 9.9, 11.0, gold, 0.0, false);
}

/// Dom: Umfassungsmauern mit hohen Fenstern, Zwillingstürme als Stümpfe an der Westfassade, Tambour mit eingesunkener Kuppel.
fn dom(f: &mut Fr, h: &Hero) {
    let (st, cu) = (tint(1, 13.0), tint(3, 9.0));
    let (l, w) = (h.len.max(40.0), h.wid.max(20.0));
    let fw = if f.u[0] > 0.0 { -1.0 } else { 1.0 }; // Westende bei a = fw · l/2
    // Mauern: Pfeiler alle ~6 m, Sockel, Mittelband, Gesims über heilen Feldern
    let walls = [((-l * 0.5, -w * 0.5), (l * 0.5, -w * 0.5)), ((l * 0.5, -w * 0.5), (l * 0.5, w * 0.5)), ((l * 0.5, w * 0.5), (-l * 0.5, w * 0.5)), ((-l * 0.5, w * 0.5), (-l * 0.5, -w * 0.5))];
    for (wi, ((a0, b0), (a1, b1))) in walls.into_iter().enumerate() {
        let len = ((a1 - a0) * (a1 - a0) + (b1 - b0) * (b1 - b0)).sqrt();
        let (da, db) = ((a1 - a0) / len, (b1 - b0) / len);
        let n = (len / 6.0).round().max(1.0) as usize;
        let quer = da.abs() < 0.5;
        for k in 0..=n {
            let t = len * k as f32 / n as f32;
            let top = 24.0 - 5.0 * (crate::gen::noise(t / 9.0, wi as f32 * 3.1, 0xD0) - 0.3).max(0.0) * 2.0;
            f.bx(a0 + da * t, b0 + db * t, 1.6, 1.4, -1.0, top, st, 0.0, quer);
        }
        for (y0, y1) in [(-1.5, 3.0), (12.0, 13.5), (22.5, 24.0)] {
            let cut = if y0 > 20.0 { 0.55 } else { 1.0 };
            f.bx(a0 + da * len * cut * 0.5, b0 + db * len * cut * 0.5, len * cut, 1.0, y0, y1, st, 0.0, quer);
        }
    }
    // Türme
    for (s, top) in [(-1.0, 36.0), (1.0, 31.0)] {
        let (a, b) = (fw * (l * 0.5 - 4.0), s * (w * 0.5 - 4.0));
        f.bx(a, b, 9.0, 9.0, -1.0, top, st, 0.0, false);
        f.bx(a, b - s * 2.2, 9.0, 4.5, top, top + 4.0, st, 0.0, false);
        f.bx(a + fw * 2.2, b - s * 2.2, 4.5, 4.5, top + 4.0, top + 6.5, st, 0.0, false);
    }
    // Tambour und Kuppel über der Vierung (Ostseite)
    let ad = -fw * (l * 0.5 - 15.0);
    f.bx45(ad, 0.0, 13.0, 18.0, 31.0, st);
    for (k, (s, y0, y1)) in [(11.0, 31.0, 34.0), (8.0, 34.0, 36.5), (4.5, 36.5, 38.0)].into_iter().enumerate() {
        f.bx(ad + 0.3 * k as f32, 0.0, s, s, y0, y1, cu, 0.06 * k as f32, false);
    }
    // Reste des Dachs an den Längsmauern
    for s in [-1.0, 1.0] {
        f.bx(0.0, s * (w * 0.5 - 3.0), l * 0.4, 6.0, 22.0, 22.4, tint(5, 12.0), 0.0, false);
        f.bx(fw * l * 0.25, s * (w * 0.5 - 3.5), 6.5, l * 0.2, 21.0, 21.35, tint(5, 12.0), s * 0.5, true);
    }
}

/// Bergiselschanze: Betonturm am hohen Ende, Kopf obenauf, stählerne Anlaufbahn mit Stützen bis zum Schanzentisch.
fn bergisel(f: &mut Fr, h: &Hero) {
    let g = geo::get();
    let l = h.len.max(60.0);
    let (e1, e2) = (f.at(l * 0.5, 0.0), f.at(-l * 0.5, 0.0));
    let s = if g.height(e1[0], e1[1]) >= g.height(e2[0], e2[1]) { 1.0 } else { -1.0 };
    // Rahmen neu: a = 0 am Turm, wächst zum Tisch
    let t0 = if s > 0.0 { e1 } else { e2 };
    let u = [f.u[0] * -s, f.u[1] * -s];
    let mut r = Fr { c: t0, u, v: [-u[1], u[0]], y: g.height(t0[0], t0[1]), out: &mut *f.out };
    let (beton, stahl) = (tint(6, 15.0), tint(5, 9.0));
    r.bx(0.0, 0.0, 7.0, 7.0, -1.0, 40.0, beton, 0.0, false);
    r.bx(4.0, 0.0, 22.0, 9.5, 40.0, 46.0, beton, 0.0, false);
    r.bx(16.0, 0.0, 8.0, 6.5, 41.0, 44.5, beton, -0.12, false);
    // Anlaufbahn: steil oben, flach am Tisch; Höhe über dem Turmboden
    let low = {
        let p = r.at(l, 0.0);
        g.height(p[0], p[1]) - r.y + 3.0
    };
    let yk = |a: f32| {
        let t = ((a - 8.0) / (l - 8.0)).clamp(0.0, 1.0);
        low + (40.0 - low) * (1.0 - t).powf(1.6)
    };
    let n = 8;
    for k in 0..n {
        let (a0, a1) = (8.0 + (l - 8.0) * k as f32 / n as f32, 8.0 + (l - 8.0) * (k + 1) as f32 / n as f32);
        let (y0, y1) = (yk(a0), yk(a1));
        let (da, dy) = (a1 - a0, y1 - y0);
        let ln = (da * da + dy * dy).sqrt() + 0.2;
        r.bx((a0 + a1) * 0.5, 0.0, ln, 4.2, (y0 + y1) * 0.5 - 0.8, (y0 + y1) * 0.5, stahl, dy.atan2(da), false);
        for b in [-2.1, 2.1] {
            r.bx((a0 + a1) * 0.5, b, ln, 0.15, (y0 + y1) * 0.5, (y0 + y1) * 0.5 + 1.0, stahl, dy.atan2(da), false);
        }
        let p = r.at(a1, 0.0);
        let gy = g.height(p[0], p[1]) - r.y;
        if y1 - gy > 2.0 {
            for b in [-1.8, 1.8] {
                r.bx(a1, b, 0.6, 0.6, gy - 1.0, y1 - 0.8, stahl, 0.0, false);
            }
        }
    }
}
