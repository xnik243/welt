//! Ruinen der Stadt aus den echten OSM-Grundrissen, dazu Innmauer, Bahn-Viadukte mit Bögen und Brückengeländer/-pfeiler, je Chunk-Spalte.
//! Ein: `geo::get().city` (Gebäude mit Zone und Geschossen, Linienstücke), Geländehöhe. Aus: Quader-Instanzen (32 B wie flora::encode,
//! Modell `@stein`/`@holz`, Byte 30 Tönung = Palette | Helligkeit << 3, Byte 31 Neigung um die Längsachse) in drei Listen:
//! `near` (Fassaden mit Fensteröffnungen, Kronen, Sockel bis unter den Boden), `far` (eine Platte je Kante), `bau` (immer sichtbar).
//! Tuning: LEVEL_H, Verfall je Zone in `building`, Bogenweite ARCH. Leistung: einmal je Spalte im Worker, keine Zuweisung im Zeichnen.
use crate::city::{self, Building, DECK_T};
use crate::flora::STEIN;
use crate::gen::{noise, rnd};
use crate::geo;

/// Geschosshöhe (m) je Zone: außen, Kern, Mariahilf, Altstadt.
const LEVEL_H: [f32; 4] = [3.0, 3.3, 3.3, 3.6];
/// Ziel-Spannweite der Viaduktbögen (m).
const ARCH: f32 = 9.0;

/// Eine Quader-Instanz anhängen: Fußpunkt (Mitte unten), Drehung um y, Größe, Modell, Tönung, Neigung (rad, ±π/2) um die Längsachse.
pub fn put(out: &mut Vec<u8>, p: [f32; 3], yaw: f32, s: [f32; 3], m: u16, tint: u8, roll: f32) {
    for v in p.iter().chain([yaw].iter()).chain(s.iter()) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&m.to_le_bytes());
    out.extend_from_slice(&[tint, (roll * (127.0 / 1.5708)).round().clamp(-127.0, 127.0) as i8 as u8]);
}

/// Tönung: Palette (0 Stein, 1 Ocker, 2 Altrosa, 3 Blassgrün, 4 Graublau, 5 Ruß, 6 Beton, 7 Gold) und Helligkeit 0..31.
pub fn tint(pal: u8, bright: f32) -> u8 {
    pal | ((bright.clamp(0.0, 31.0) as u8) << 3)
}

/// Ein Quader entlang einer Richtung `d` (Einheitsvektor) ab Punkt `a`: von t0 bis t1, Höhe y0..y1, Dicke th, seitlich versetzt um `off`.
#[allow(clippy::too_many_arguments)]
pub fn along(out: &mut Vec<u8>, a: [f32; 2], d: [f32; 2], t0: f32, t1: f32, y0: f32, y1: f32, th: f32, off: f32, tn: u8) {
    let t = (t0 + t1) * 0.5;
    let p = [a[0] + d[0] * t - d[1] * off, y0, a[1] + d[1] * t + d[0] * off];
    put(out, p, (-d[1]).atan2(d[0]), [t1 - t0, (y1 - y0).max(0.05), th], STEIN, tn, 0.0);
}

/// Wie `along` über die ganze Länge `len`, aber geneigt um den Anstieg `rise` (Rampe, Brücke am Hang); y0 = Unterkante in der Mitte.
#[allow(clippy::too_many_arguments)]
fn ramp(out: &mut Vec<u8>, a: [f32; 2], d: [f32; 2], len: f32, rise: f32, y0: f32, h: f32, th: f32, off: f32, tn: u8) {
    let t = len * 0.5;
    let p = [a[0] + d[0] * t - d[1] * off, y0, a[1] + d[1] * t + d[0] * off];
    put(out, p, (-d[1]).atan2(d[0]), [(len * len + rise * rise).sqrt() + 0.1, h, th], STEIN, tn, rise.atan2(len));
}

/// Alles, was in Spalte `c` steht.
pub fn column(c: [i32; 2], near: &mut Vec<u8>, far: &mut Vec<u8>, bau: &mut Vec<u8>) {
    let city = &geo::get().city;
    let (bs, ps) = city.in_col(c);
    for &i in bs {
        building(i as usize, &city.buildings[i as usize], near, far);
    }
    for &i in ps {
        let p = &city.pieces[i as usize];
        line_piece(i, p, &city.lines[p.line as usize], bau);
    }
}

fn building(i: usize, b: &Building, near: &mut Vec<u8>, far: &mut Vec<u8>) {
    let g = geo::get();
    let r = |k: i32| rnd(i as i32, k, 0xB0A7);
    let dist = |p: [f32; 2], q: [f32; 2]| ((p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1])).sqrt();
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(b.pts.len());
    for &p in &b.pts {
        if pts.last().is_none_or(|&q| dist(q, p) > 0.8) {
            pts.push(p);
        }
    }
    while pts.len() > 2 && dist(pts[0], *pts.last().unwrap()) < 0.8 {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return;
    }
    let z = (b.zone as usize).min(3);
    let lh = LEVEL_H[z];
    let base = pts.iter().map(|p| g.height(p[0], p[1])).fold(f32::MAX, f32::min);
    // Verfall: Kern und Altstadt stehen höher, außen niedrig und eingewachsen
    let (lo, hi, holes) = [(0.3, 0.7, 0.16), (0.5, 0.95, 0.1), (0.55, 0.95, 0.08), (0.6, 1.0, 0.07)][z];
    let levels = b.levels.max(1) as usize;
    let full = levels as f32 * lh;
    let d0 = lo + (hi - lo) * r(1);
    let tn = match z {
        3 => tint([1, 2, 3, 4, 1, 2][(r(2) * 6.0) as usize % 6], 13.0 + r(3) * 7.0),
        2 => tint([1, 2, 3, 4][(r(2) * 4.0) as usize % 4], 12.0 + r(3) * 6.0),
        1 => tint(if r(2) < 0.3 { 5 } else if r(2) < 0.4 { 1 } else { 0 }, 11.0 + r(3) * 8.0),
        _ => tint(if r(2) < 0.35 { 5 } else { 0 }, 10.0 + r(3) * 8.0),
    };
    let longest = (0..n).max_by(|&a, &c| dist(pts[a], pts[(a + 1) % n]).total_cmp(&dist(pts[c], pts[(c + 1) % n]))).unwrap_or(0);
    let mut s_acc = 0.0;
    for e in 0..n {
        let (a, q) = (pts[e], pts[(e + 1) % n]);
        let len = dist(a, q);
        let d = [(q[0] - a[0]) / len, (q[1] - a[1]) / len];
        let nb = (len / 3.0).round().max(1.0) as usize;
        let bay = len / nb as f32;
        // Krone: Höhe je Pfeiler, entlang des Umfangs zusammenhängend gezackt
        let top: Vec<f32> = (0..=nb)
            .map(|k| {
                let nz = noise((s_acc + k as f32 * bay) / 7.0, i as f32 * 0.173, 0xC40) - 0.5;
                base + full * (d0 + nz * 0.8 * (1.2 - d0)).clamp(0.12, 1.0)
            })
            .collect();
        s_acc += len;
        let gmin = g.height(a[0], a[1]).min(g.height(q[0], q[1]));
        let avg = top.iter().sum::<f32>() / top.len() as f32;
        along(far, a, d, -0.3, len + 0.3, gmin - 1.5, avg, 0.6, 0.0, tn);
        // Pfeiler bis unter den örtlichen Boden (kein Schweben am Hang)
        for (k, &tk) in top.iter().take(nb).enumerate() {
            let t = k as f32 * bay;
            let gy = g.height(a[0] + d[0] * t, a[1] + d[1] * t) - 1.2;
            let w = if k == 0 { 1.1 } else { 0.85 };
            along(near, a, d, t - w * 0.5, t + w * 0.5, gy, tk, 0.62, 0.0, tn);
        }
        // Bänder: Sockel, Brüstung/Sturz je Geschoss, Gesims; nur über Feldern, deren Pfeiler hoch genug stehen
        let door = (e == longest && nb >= 2).then(|| 1 + (r(5) * (nb - 1) as f32) as usize % (nb - 1));
        let mut bands = vec![(gmin - 1.5, base + 0.9)];
        for k in 0..levels {
            let y = base + k as f32 * lh;
            bands.push(if k + 1 < levels { (y + lh - 0.8, y + lh + 0.9) } else { (y + lh - 0.8, y + lh) });
        }
        for (bi, &(y0, y1)) in bands.iter().enumerate() {
            let mut run: Option<usize> = None;
            for k in 0..=nb {
                let ok = k < nb
                    && top[k].min(top[k + 1]) >= y1 - 0.2
                    && !(bi == 0 && door == Some(k))
                    && (bi == 0 || rnd(i as i32 * 64 + e as i32, (k * 32 + bi) as i32, 0x401E) > holes);
                match (ok, run) {
                    (true, None) => run = Some(k),
                    (false, Some(k0)) => {
                        along(near, a, d, k0 as f32 * bay, k as f32 * bay, y0, y1, 0.5, 0.0, tn);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
    }
    // Kern: eingestürzte Decke schräg im Inneren
    if z >= 1 && r(6) < 0.4 && levels >= 2 {
        let (a, q) = (pts[longest], pts[(longest + 1) % n]);
        let len = dist(a, q);
        let d = [(q[0] - a[0]) / len, (q[1] - a[1]) / len];
        let inward = { let c = pts.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0] / n as f32, s[1] + p[1] / n as f32]); if (c[0] - a[0]) * -d[1] + (c[1] - a[1]) * d[0] > 0.0 { 1.0 } else { -1.0 } };
        let nrm = [-d[1] * inward, d[0] * inward];
        let mid = [a[0] + d[0] * len * 0.5 + nrm[0] * 0.8, a[1] + d[1] * len * 0.5 + nrm[1] * 0.8];
        let y = base + lh * (1.0 + (levels as f32 - 1.0) * d0 * 0.5).floor();
        put(near, [mid[0], y, mid[1]], (-nrm[1]).atan2(nrm[0]), [(lh * 2.2).min(9.0), 0.35, (len * 0.6).min(12.0)], STEIN, tn, -0.45 - 0.3 * r(7));
    }
}

/// Innmauer, Viadukt (mit Bögen) oder Brückengeländer und -pfeiler für ein Linienstück.
fn line_piece(i: u32, p: &city::Piece, l: &city::Line, out: &mut Vec<u8>) {
    let g = geo::get();
    let (a2, b2) = ([p.a[0], p.a[2]], [p.b[0], p.b[2]]);
    let len = ((b2[0] - a2[0]) * (b2[0] - a2[0]) + (b2[1] - a2[1]) * (b2[1] - a2[1])).sqrt();
    if len < 0.3 {
        return;
    }
    let d = [(b2[0] - a2[0]) / len, (b2[1] - a2[1]) / len];
    let at = |t: f32| [a2[0] + d[0] * t, a2[1] + d[1] * t];
    let ground = |t: f32| {
        let q = at(t);
        g.height(q[0], q[1])
    };
    let deck = |t: f32| p.a[1] + (p.b[1] - p.a[1]) * t / len;
    let stone = tint(5, 17.0 + rnd(i as i32, 3, 0x11) * 4.0);
    match l.kind {
        city::INNMAUER => {
            let m = at(len * 0.5);
            let side = |s: f32| g.height(m[0] - d[1] * s, m[1] + d[0] * s);
            let top = side(3.0).max(side(-3.0)).max(ground(len * 0.5)) + 0.9;
            along(out, a2, d, -0.2, len + 0.2, ground(0.0).min(ground(len)) - 3.0, top, l.w, 0.0, stone);
        }
        city::VIADUKT => {
            let w = l.w;
            let rise = deck(len) - deck(0.0);
            ramp(out, a2, d, len, rise, deck(len * 0.5) - 2.0, 2.3, w, 0.0, stone);
            for s in [-1.0, 1.0] {
                ramp(out, a2, d, len, rise, deck(len * 0.5) + 0.3, 0.6, 0.35, s * (w * 0.5 - 0.17), stone);
            }
            let n = (len / ARCH).round().max(1.0) as usize;
            let span = len / n as f32;
            for j in 0..n {
                let (t0, tm) = (j as f32 * span, (j as f32 + 0.5) * span);
                let soffit = deck(tm) - 2.0;
                let clear = soffit - ground(tm);
                if clear < 3.0 {
                    // niedrig: geschlossene Mauer bis zum Boden
                    along(out, a2, d, t0, t0 + span, ground(tm) - 1.0, soffit, w - 0.4, 0.0, stone);
                    continue;
                }
                along(out, a2, d, t0 - 0.9, t0 + 0.9, ground(t0).min(ground(t0 + 0.9)) - 1.0, deck(t0) - 2.0, w, 0.0, stone);
                if j + 1 == n {
                    along(out, a2, d, len - 0.9, len + 0.9, ground(len) - 1.0, deck(len) - 2.0, w, 0.0, stone);
                }
                // Bogen aus vier Sehnen (flacher, wenn der Platz fehlt)
                let rr = span * 0.5 - 0.9;
                let f = ((clear - 1.0) / rr).min(1.0);
                let sy = soffit - f * rr;
                let pt = |th: f32| (tm + rr * th.cos(), sy + f * rr * th.sin());
                for k in 0..4 {
                    let (p0, p1) = (pt(std::f32::consts::PI * (1.0 - k as f32 / 4.0)), pt(std::f32::consts::PI * (1.0 - (k + 1) as f32 / 4.0)));
                    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
                    let c = at((p0.0 + p1.0) * 0.5);
                    put(out, [c[0], (p0.1 + p1.1) * 0.5, c[1]], (-d[1]).atan2(d[0]), [(dx * dx + dy * dy).sqrt() + 0.2, 0.7, w], STEIN, stone, dy.atan2(dx));
                }
            }
        }
        _ => {
            // begehbare Brücke (Fahrbahn als Voxel im Generator): Geländer, Träger, Pfeiler
            let w = l.w;
            let rail = if l.kind == city::FUSS { tint(0, 12.0) } else { stone };
            let rise = deck(len) - deck(0.0);
            for s in [-1.0, 1.0] {
                ramp(out, a2, d, len, rise, deck(len * 0.5) - 0.2, 1.2, 0.25, s * (w * 0.5 - 0.15), rail);
            }
            if l.kind != city::FUSS {
                ramp(out, a2, d, len, rise, deck(len * 0.5) - DECK_T - 0.9, 1.0, w - 0.8, 0.0, stone);
            }
            let clear = deck(0.0) - DECK_T - ground(0.0);
            if clear > 3.0 {
                along(out, a2, d, -0.8, 0.8, ground(0.0) - 1.0, deck(0.0) - DECK_T, w * 0.8, 0.0, stone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::WASSER;

    #[test]
    fn stadt_quader_und_bruecken() {
        geo::test_init();
        let g = geo::get();
        assert!(g.city.buildings.len() > 13000 && g.city.heroes.len() == 6);
        let ck = g.ck();
        let (mut n, mut f, mut b, mut most) = (0, 0, 0, 0);
        let (mut near, mut far, mut bau) = (Vec::new(), Vec::new(), Vec::new());
        for cz in ck[1]..ck[3] {
            for cx in ck[0]..ck[2] {
                for v in [&mut near, &mut far, &mut bau] {
                    v.clear();
                }
                column([cx, cz], &mut near, &mut far, &mut bau);
                crate::innsbruck_landmarks::column([cx, cz], &mut bau);
                n += near.len() / 32;
                f += far.len() / 32;
                b += bau.len() / 32;
                most = most.max((near.len() + bau.len()) / 32);
            }
        }
        eprintln!("Ruinen nah {n}, fern {f}, Bauwerke {b}, höchstens {most} je Spalte");
        assert!(n > 100_000 && f < n / 3 && most < 20_000);
        // begehbare Brücken über dem Wasser: Fahrbahn über dem Spiegel
        let mut over = 0;
        for p in &g.city.pieces {
            let (x, z) = ((p.a[0] + p.b[0]) * 0.5, (p.a[2] + p.b[2]) * 0.5);
            let fl = g.flow(x, z);
            // Inn und Sill (schnell fließend); über kleinen Bächen darf die Platte ins Wasser reichen
            if city::walkable(g.city.lines[p.line as usize].kind) && g.mask_frac(x, z, WASSER) > 0.9 && fl[0] * fl[0] + fl[1] * fl[1] > 1.0 {
                let (top, _) = g.city.deck(x, z).expect("Brücke ohne Fahrbahn");
                let wl = g.water(x, z).unwrap_or(-100.0);
                assert!(top > wl + 1.0, "Fahrbahn im Wasser bei {x}, {z}: {top} über {wl}, Linie {:?}", g.city.lines[p.line as usize].pts);
                over += 1;
            }
        }
        assert!(over >= 10, "nur {over} Brückenstücke über Wasser");
    }
}
