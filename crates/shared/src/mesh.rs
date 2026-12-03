//! Surface Nets: glatte Oberfläche aus dem Dichtefeld. Ein Eckpunkt je Zelle mit Vorzeichenwechsel (Mittel der Kantenschnitte),
//! ein Viereck je Kante mit Wechsel. Eingabe: 34³ Proben (Chunk + 1 Rand), Ausgabe: Vierecke mit je 4 gepackten Eckpunkten.
//! Eckpunkt = 3 × u32: [0] x | y << 16, [1] z | Normale (oktaedrisch, 2 × u8) << 16, [2] Material.
//! Orte in 1/1024 m relativ zur Chunk-Ecke, um +1 m verschoben (Bereich −1..33 m).
use crate::flora::Flora;
use crate::gen::{self, Heights};
use crate::vox::{self, Key, Vox, CS, SURF, WY};
use serde::{Deserialize, Serialize};

pub const P: usize = 34;
const C: usize = P - 1;
pub type Vert = [u32; 3];

#[inline]
fn pi(x: usize, y: usize, z: usize) -> usize {
    (y * P + z) * P + x
}
#[inline]
fn ci(x: usize, y: usize, z: usize) -> usize {
    (y * C + z) * C + x
}

/// Normale → 2 × u8 (Oktaeder um y, untere Hälfte umgeklappt); Gegenstück `oct_dec` in shaders/terrain.wgsl.
pub fn oct(n: [f32; 3]) -> u32 {
    let s = n[0].abs() + n[1].abs() + n[2].abs();
    let (mut u, mut v) = (n[0] / s, n[2] / s);
    if n[1] < 0.0 {
        (u, v) = ((1.0 - v.abs()) * u.signum(), (1.0 - u.abs()) * v.signum());
    }
    let q = |f: f32| ((f * 0.5 + 0.5) * 255.0 + 0.5) as u32;
    q(u) | q(v) << 8
}

/// Wiederverwendbare Puffer (ein Mesher je Worker).
#[derive(Default)]
pub struct Mesher {
    cell: Vec<u32>,
    pos: Vec<[f32; 3]>,
    verts: Vec<Vert>,
    flora: Option<Flora>,
}

const EDGES: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];

impl Mesher {
    /// `f`: 34³ Proben, Ecke 0 = Chunk-Ecke − 1. `out` bekommt 4 Eckpunkte je Viereck (Reihenfolge gegen den Uhrzeigersinn von außen).
    pub fn run(&mut self, f: &[Vox], out: &mut Vec<Vert>) {
        out.clear();
        self.cell.clear();
        self.cell.resize(C * C * C, u32::MAX);
        self.pos.clear();
        self.verts.clear();
        for y in 0..C {
            for z in 0..C {
                for x in 0..C {
                    let mut d = [0f32; 8];
                    // Material der festen Probe, die der Oberfläche am nächsten liegt (kleinste feste Dichte)
                    let (mut mask, mut best) = (0u8, (u8::MAX, 0u8));
                    for (k, dk) in d.iter_mut().enumerate() {
                        let v = f[pi(x + (k & 1), y + (k >> 1 & 1), z + (k >> 2 & 1))];
                        *dk = v.d as f32;
                        if v.d >= SURF {
                            mask |= 1 << k;
                            if v.d <= best.0 {
                                best = (v.d, v.m);
                            }
                        }
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    let (mut s, mut n) = ([0f32; 3], 0f32);
                    for &(a, b) in &EDGES {
                        if (mask >> a & 1) != (mask >> b & 1) {
                            let t = (128.0 - d[a]) / (d[b] - d[a]);
                            for (ax, sa) in s.iter_mut().enumerate() {
                                let (pa, pb) = ((a >> ax & 1) as f32, (b >> ax & 1) as f32);
                                *sa += pa + (pb - pa) * t;
                            }
                            n += 1.0;
                        }
                    }
                    let p = [x as f32 + s[0] / n, y as f32 + s[1] / n, z as f32 + s[2] / n];
                    let g = [
                        (d[1] + d[3] + d[5] + d[7]) - (d[0] + d[2] + d[4] + d[6]),
                        (d[2] + d[3] + d[6] + d[7]) - (d[0] + d[1] + d[4] + d[5]),
                        (d[4] + d[5] + d[6] + d[7]) - (d[0] + d[1] + d[2] + d[3]),
                    ];
                    let l = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
                    let nn = if l > 1e-6 { [-g[0] / l, -g[1] / l, -g[2] / l] } else { [0.0, 1.0, 0.0] };
                    let q = |v: f32| (v * 1024.0) as u32;
                    self.cell[ci(x, y, z)] = self.verts.len() as u32;
                    self.verts.push([q(p[0]) | q(p[1]) << 16, q(p[2]) | oct(nn) << 16, best.1 as u32]);
                    self.pos.push(p);
                }
            }
        }
        // Vierecke: Kanten ab den eigenen Proben (gepolstert 1..=32) in +x, +y, +z; die Kante −1→0 gehört dem Nachbarn
        let inside = |x: usize, y: usize, z: usize| f[pi(x, y, z)].d >= SURF;
        for y in 1..=32 {
            for z in 1..=32 {
                for x in 1..=32 {
                    let s = inside(x, y, z);
                    for a in 0..3 {
                        let mut t = [x, y, z];
                        t[a] += 1;
                        if s == inside(t[0], t[1], t[2]) {
                            continue;
                        }
                        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
                        let cell = |du: usize, dv: usize| {
                            let mut c = [x, y, z];
                            c[u] -= du;
                            c[v] -= dv;
                            self.cell[ci(c[0], c[1], c[2])]
                        };
                        // (−,−) (+,−) (+,+) (−,+) in (u, v): gegen den Uhrzeigersinn von +a gesehen
                        let q = [cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)];
                        let q = if s { q } else { [q[0], q[3], q[2], q[1]] };
                        let dist = |i: usize, j: usize| {
                            let (a, b) = (self.pos[q[i] as usize], self.pos[q[j] as usize]);
                            (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
                        };
                        // Dreiecke 0-1-2 und 0-2-3: die kürzere Diagonale nach 0–2 drehen (weniger Knicke)
                        let q = if dist(1, 3) < dist(0, 2) { [q[1], q[2], q[3], q[0]] } else { q };
                        out.extend(q.iter().map(|&i| self.verts[i as usize]));
                    }
                }
            }
        }
    }
}

/// Auftrag an einen Worker: eine Spalte (cx, cz) samt geänderter Chunks im 3×3-Umfeld (RLE).
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Job {
    pub seed: u32,
    pub col: [i32; 2],
    pub mods: Vec<(Key, Vec<u8>)>,
}

/// Ergebnis: nicht-leere Chunks der Spalte, Eckpunkte als Bytes (je 3 × u32 LE, direkt hochladbar).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Done {
    pub col: [i32; 2],
    pub chunks: Vec<(Key, Vec<u8>)>,
    /// Pflanzen und Ortsteile der Spalte (flora::encode, 32 Bytes je Stück)
    pub plants: Vec<u8>,
    /// Flusswasser: Vierecke aus je 4 Eckpunkten [x, Spiegel, z, Tiefe, Fluss x, Fluss z] als f32 LE
    pub water: Vec<u8>,
}

/// Wasserfläche der Spalte im 2-m-Raster: nur Zellen, die ins Flussbett reichen; die Ränder stecken im Ufer.
fn water(seed: u32, cx: i32, cz: i32, out: &mut Vec<u8>) {
    const N: usize = 17;
    let mut g = [[0f32; 3]; N * N];
    let mut any = false;
    for j in 0..N {
        for i in 0..N {
            let s = gen::shape(seed, (cx * CS + 2 * i as i32) as f32, (cz * CS + 2 * j as i32) as f32);
            g[j * N + i] = [s.0, s.1, s.2];
            any |= s.2 < 1.15;
        }
    }
    if !any {
        return;
    }
    let wl = |i: usize, j: usize| g[j.min(N - 1) * N + i.min(N - 1)][1];
    for j in 0..N - 1 {
        for i in 0..N - 1 {
            let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            if c.iter().all(|&(a, b)| g[b * N + a][2] >= 1.15) {
                continue;
            }
            for (a, b) in c {
                let [h, w, _] = g[b * N + a];
                // Fließrichtung = Gefälle des Spiegels
                let fx = (wl(a.saturating_sub(1), b) - wl(a + 1, b)) * 0.25;
                let fz = (wl(a, b.saturating_sub(1)) - wl(a, b + 1)) * 0.25;
                let v = [(cx * CS + 2 * a as i32) as f32, w, (cz * CS + 2 * b as i32) as f32, w - h, fx, fz];
                out.extend(v.iter().flat_map(|f| f.to_le_bytes()));
            }
        }
    }
}

impl Mesher {
    /// Alle Lagen einer Spalte, in denen Oberfläche liegen kann (plus ±1 um geänderte Chunks).
    pub fn column(&mut self, job: &Job) -> Done {
        let [cx, cz] = job.col;
        let hs = Heights::new(job.seed, cx * CS - 2, cz * CS - 2, CS + 4);
        let mods: Vec<(Key, Vec<Vox>)> = job.mods.iter().filter_map(|(k, b)| Some((*k, vox::unrle(b)?))).collect();
        let (mut lo, mut hi) = hs.layers();
        for (k, _) in &mods {
            (lo, hi) = (lo.min(k[1] - 1), hi.max(k[1] + 1));
        }
        let (mut f, mut out) = (Vec::with_capacity(P * P * P), Vec::new());
        let mut done = Done { col: job.col, chunks: Vec::new(), plants: Vec::new(), water: Vec::new() };
        if self.flora.as_ref().is_none_or(|f| f.seed != job.seed) {
            self.flora = Some(Flora::new(job.seed));
        }
        if let Some(fl) = &self.flora {
            let mut ps = Vec::new();
            fl.column(cx, cz, &hs, &mut ps);
            crate::flora::encode(&ps, &mut done.plants);
        }
        water(job.seed, cx, cz, &mut done.water);
        for cy in lo.max(0)..=hi.min(WY - 1) {
            let k = [cx, cy, cz];
            gen::padded(k, &hs, &mut f);
            for (mk, d) in &mods {
                if (0..3).all(|a| (mk[a] - k[a]).abs() <= 1) {
                    gen::overlay(&mut f, k, *mk, d);
                }
            }
            self.run(&f, &mut out);
            if !out.is_empty() {
                done.chunks.push((k, out.iter().flatten().flat_map(|u| u.to_le_bytes()).collect()));
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vox::mat;

    #[test]
    fn ebene_gibt_eine_lage_vierecke() {
        // Boden bis y = 10,5 (gepolstert 11,5): fest darunter, Luft darüber
        let f: Vec<Vox> = (0..P * P * P)
            .map(|i| {
                let y = (i / (P * P)) as f32;
                Vox { d: (128.0 + (11.5 - y) * 32.0).clamp(0.0, 255.0) as u8, m: mat::GRASS }
            })
            .collect();
        let (mut m, mut out) = (Mesher::default(), Vec::new());
        m.run(&f, &mut out);
        assert_eq!(out.len(), 32 * 32 * 4);
        for v in &out {
            assert_eq!(v[0] >> 16, (11.5 * 1024.0) as u32);
            assert_eq!(v[1] >> 16, oct([0.0, 1.0, 0.0]));
            assert_eq!(v[2], mat::GRASS as u32);
        }
        // Luft überall: nichts
        m.run(&vec![Vox::default(); P * P * P], &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn spalte_mit_aenderung() {
        crate::geo::test_init();
        let mut m = Mesher::default();
        let a = m.column(&Job { seed: 1, col: [264, 249], mods: vec![] });
        assert!(!a.chunks.is_empty());
        let (x, z) = (264 * CS + 16, 249 * CS + 16);
        let h = gen::height(1, x as f32, z as f32);
        let k = vox::key_of(x, h as i32, z);
        // unveränderter Chunk als „Änderung“: Ergebnis muss gleich bleiben (Generator und Überlagerung passen zusammen)
        let same = m.column(&Job { seed: 1, col: [264, 249], mods: vec![(k, vox::rle(&gen::chunk(1, k)))] });
        assert_eq!(a.chunks, same.chunks);
        let mut d = gen::chunk(1, k);
        assert!(vox::sphere(&mut d, [k[0] * CS, k[1] * CS, k[2] * CS], [x as f32, h, z as f32], 3.0, false, 0));
        let b = m.column(&Job { seed: 1, col: [264, 249], mods: vec![(k, vox::rle(&d))] });
        assert_ne!(a.chunks, b.chunks);
    }
}
