//! Fluss- und Teichwasser je Chunk-Spalte: Vierecke im 2-m-Raster auf dem geneigten Wasserspiegel der Pipeline (Inn, Sill, Bäche),
//! Strömung je Eckpunkt aus `geo::flow` (flussab entlang der Gewässerlinie; Teiche 0 = ruhig, ohne Gischt).
//! Ein: Seed, Spalte. Aus: Eckpunkte [x, Spiegel, z, Tiefe, Strömung x, Strömung z] als f32 LE (Shader `vsw`/`fsw` in scene.wgsl).
//! Tuning: Schwelle 1,15 (Nähe zum Flussbett, gen::shape). Leistung: 17² Proben je Spalte, nur wo Wasser in der Nähe ist.
//! Test `spiegel_plausibel`: entlang Inn/Sill liegt der Spiegel nicht unter dem Bett und nicht über dem Ufer.
use crate::gen;
use crate::vox::CS;

/// Wasserfläche der Spalte im 2-m-Raster: nur Zellen, die ins Flussbett reichen; die Ränder stecken im Ufer.
pub fn column(seed: u32, cx: i32, cz: i32, out: &mut Vec<u8>) {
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
    for j in 0..N - 1 {
        for i in 0..N - 1 {
            let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            if c.iter().all(|&(a, b)| g[b * N + a][2] >= 1.15) {
                continue;
            }
            for (a, b) in c {
                let [h, w, t] = g[b * N + a];
                // Ecken am Ufer nie über dem Boden: dort taucht der Spiegel ins Ufer (kein Wasser, das übers Land läuft)
                let w = if t >= 1.15 { w.min(h - 0.05) } else { w };
                // Strömung aus der Pipeline (entlang Inn/Sill flussab, Teiche 0)
                let (x, z) = ((cx * CS + 2 * a as i32) as f32, (cz * CS + 2 * b as i32) as f32);
                let [fx, fz] = crate::geo::get().flow(x, z);
                let v = [x, w, z, w - h, fx, fz];
                out.extend(v.iter().flat_map(|f| f.to_le_bytes()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::geo::{self, WASSER};

    #[test]
    fn spiegel_plausibel() {
        geo::test_init();
        let g = geo::get();
        let (mut bed, mut bed_bad, mut bank, mut bank_bad, mut fast, mut still) = (0, 0, 0, 0, 0, 0);
        for j in 0..768 {
            for i in 0..768 {
                let (x, z) = (g.x0 + i as f32 * 8.0 + 4.0, g.z0 + j as f32 * 8.0 + 4.0);
                let Some(wl) = g.water(x, z) else { continue };
                let (h, _, t) = crate::gen::shape(1, x, z);
                if g.mask_frac(x, z, WASSER) > 0.99 {
                    bed += 1;
                    bed_bad += (wl < h - 0.05) as u32;
                    let f = g.flow(x, z);
                    let sp = (f[0] * f[0] + f[1] * f[1]).sqrt();
                    fast += (sp > 1.0) as u32;
                    still += (sp == 0.0) as u32;
                } else if t >= 1.99 && [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)].iter().any(|&(dx, dz)| g.mask_frac(x + dx, z + dz, WASSER) > 0.5) {
                    // Ufer direkt neben dem Bett: dort enden die Wasser-Vierecke, der Boden muss über dem Spiegel liegen
                    bank += 1;
                    bank_bad += (h < wl - 0.3) as u32;
                }
            }
        }
        eprintln!("Bett {bed} (Spiegel darunter {bed_bad}), Ufer {bank} (unter dem Spiegel {bank_bad}), schnell {fast}, ruhig {still}");
        assert!(bed > 5000 && (bed_bad as f32) < bed as f32 * 0.01);
        // Daten: wenige Uferpunkte liegen tiefer als der 8-m-Spiegel; `column` drückt den Spiegel dort ins Ufer
        assert!(bank > 500 && (bank_bad as f32) < bank as f32 * 0.06);
        assert!(fast > 2000, "Inn/Sill fließen kaum: {fast}");
        assert!(still > 0, "keine ruhigen Teiche");
    }
}
