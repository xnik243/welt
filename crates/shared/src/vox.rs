//! Voxel-Welt: Chunks mit 32³ Zellen, je Zelle Dichte (0 Luft … 255 fest, Oberfläche bei 128) und Material.
//! Die Welt ist „Generator + Änderungen“: unveränderte Chunks rechnet jeder selbst aus dem Seed, geänderte kommen vom Server.

pub const CS: i32 = 32;
pub const VOL: usize = (CS * CS * CS) as usize;
/// Welthöhe in Chunks: y 0..WY (2048 m über 520 m ü. A.); x/z kommen aus den Geodaten (`col_in_world`).
pub const WY: i32 = 64;
pub const SURF: u8 = 128;
/// Dichte-Anstieg je Meter (Gelände und Kugel-Werkzeug gleich, damit Kanten weich ineinander laufen).
pub const SLOPE: f32 = 32.0;

pub type Key = [i32; 3];

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Vox {
    pub d: u8,
    pub m: u8,
}

pub mod mat {
    pub const AIR: u8 = 0;
    pub const GRASS: u8 = 1;
    pub const DIRT: u8 = 2;
    pub const ROCK: u8 = 3;
    pub const SAND: u8 = 4;
    pub const SNOW: u8 = 5;
    /// Waldboden (Erde, Laub, Moos)
    pub const MOSS: u8 = 6;
    /// verwittertes Pflaster (Stadtstraßen, Brücken in der Stadt)
    pub const PAVE: u8 = 7;
}

#[inline]
pub fn idx(x: i32, y: i32, z: i32) -> usize {
    ((y * CS + z) * CS + x) as usize
}

#[inline]
pub fn key_of(x: i32, y: i32, z: i32) -> Key {
    [x.div_euclid(CS), y.div_euclid(CS), z.div_euclid(CS)]
}

pub fn in_world(k: Key) -> bool {
    col_in_world([k[0], k[2]]) && (0..WY).contains(&k[1])
}

/// Chunk-Spalte (cx, cz) innerhalb der Geodaten?
pub fn col_in_world(c: [i32; 2]) -> bool {
    let r = crate::geo::get().ck();
    (r[0]..r[2]).contains(&c[0]) && (r[1]..r[3]).contains(&c[1])
}

/// Lauflängen: je Lauf Dichte, Material, Länge (u16 LE).
pub fn rle(v: &[Vox]) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    let mut i = 0;
    while i < v.len() {
        let mut n = 1;
        while i + n < v.len() && v[i + n] == v[i] && n < 65535 {
            n += 1;
        }
        out.extend_from_slice(&[v[i].d, v[i].m]);
        out.extend_from_slice(&(n as u16).to_le_bytes());
        i += n;
    }
    out
}

/// Gegenstück zu `rle`; None, wenn die Länge nicht genau ein Chunk ist (fremde Daten).
pub fn unrle(b: &[u8]) -> Option<Vec<Vox>> {
    let mut v = Vec::with_capacity(VOL);
    for r in b.chunks_exact(4) {
        let n = u16::from_le_bytes([r[2], r[3]]) as usize;
        if v.len() + n > VOL {
            return None;
        }
        v.extend(std::iter::repeat_n(Vox { d: r[0], m: r[1] }, n));
    }
    (v.len() == VOL && b.len() % 4 == 0).then_some(v)
}

/// Kugel-Werkzeug auf einen Chunk (Ecke `o` in Weltkoordinaten): `add` schüttet auf, sonst wird gegraben.
/// Rückgabe: ob sich etwas geändert hat.
pub fn sphere(data: &mut [Vox], o: [i32; 3], c: [f32; 3], r: f32, add: bool, m: u8) -> bool {
    let lo = |a: usize| ((c[a] - r - 2.0).floor() as i32 - o[a]).clamp(0, CS - 1);
    let hi = |a: usize| ((c[a] + r + 2.0).ceil() as i32 - o[a]).clamp(0, CS - 1);
    let mut changed = false;
    for y in lo(1)..=hi(1) {
        for z in lo(2)..=hi(2) {
            for x in lo(0)..=hi(0) {
                let (dx, dy, dz) = ((o[0] + x) as f32 - c[0], (o[1] + y) as f32 - c[1], (o[2] + z) as f32 - c[2]);
                let ds = (128.0 + (r - (dx * dx + dy * dy + dz * dz).sqrt()) * SLOPE).clamp(0.0, 255.0) as u8;
                let v = &mut data[idx(x, y, z)];
                let old = *v;
                if add {
                    v.d = v.d.max(ds);
                    if old.d < SURF && v.d >= SURF {
                        v.m = m;
                    }
                } else {
                    v.d = v.d.min(255 - ds);
                }
                changed |= *v != old;
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_hin_und_zurueck() {
        let mut v = vec![Vox { d: 255, m: mat::ROCK }; VOL];
        v[5] = Vox { d: 3, m: 0 };
        assert_eq!(unrle(&rle(&v)), Some(v));
        assert_eq!(unrle(&[1, 2, 3]), None);
        assert_eq!(unrle(&[1, 2, 0xFF, 0xFF, 1, 2, 0xFF, 0xFF]), None); // zu lang
    }

    #[test]
    fn graben_und_aufschuetten() {
        let mut v = vec![Vox { d: 255, m: mat::ROCK }; VOL];
        assert!(sphere(&mut v, [0, 0, 0], [16.0, 16.0, 16.0], 2.0, false, 0));
        assert!(v[idx(16, 16, 16)].d < SURF);
        assert!(v[idx(16, 16, 22)].d >= SURF);
        assert!(sphere(&mut v, [0, 0, 0], [16.0, 16.0, 16.0], 1.0, true, mat::DIRT));
        assert_eq!(v[idx(16, 16, 16)].m, mat::DIRT);
        assert_eq!(key_of(-1, 31, 32), [-1, 0, 1]);
    }
}
