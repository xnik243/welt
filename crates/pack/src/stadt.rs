//! Stadt-Daten (raw_data/geo/stadt.json aus tools/geo_pipeline/stadt.py) kompakt binär für terrain.bin („WT02“, Block 6).
//! Ein: JSON mit buildings/lines/heroes. Aus: Bytes im Format von welt_shared::city (dort beschrieben und gelesen).
//! Koordinaten als u16 (0,1 m ab Datenkasten-Ecke), Höhen der Brücken als u16 (1/32 m); Linien nur innerhalb des Datenkastens.
//! Tuning: keins. Leistung: ~14 000 Gebäude, < 0,5 s.
use serde_json::Value;
use welt_shared::city::{HERO_KEYS, Q, QY};

pub fn encode(v: &Value, x0: f32, z0: f32, size: f32) -> Vec<u8> {
    let q = |x: f64, o: f32| ((x as f32 - o) * Q).round().clamp(0.0, 65535.0) as u16;
    let inside = |p: &Value| {
        let (x, z) = (p[0].as_f64().unwrap() as f32, p[1].as_f64().unwrap() as f32);
        x >= x0 && z >= z0 && x < x0 + size && z < z0 + size
    };
    let mut out = Vec::new();
    let pts2 = |out: &mut Vec<u8>, ps: &[Value]| {
        out.extend((ps.len() as u16).to_le_bytes());
        for p in ps {
            out.extend(q(p[0].as_f64().unwrap(), x0).to_le_bytes());
            out.extend(q(p[1].as_f64().unwrap(), z0).to_le_bytes());
        }
    };
    let bs = v["buildings"].as_array().expect("buildings");
    out.extend((bs.len() as u32).to_le_bytes());
    for b in bs {
        out.push(b["z"].as_u64().unwrap() as u8);
        out.push(b["l"].as_u64().unwrap() as u8);
        pts2(&mut out, b["p"].as_array().unwrap());
    }
    // Linien in Stücke innerhalb des Datenkastens teilen
    let mut lines = Vec::new();
    for l in v["lines"].as_array().expect("lines") {
        let ps = l["p"].as_array().unwrap();
        let ys = l["y"].as_array();
        let mut run: Vec<(&Value, f64)> = Vec::new();
        for (i, p) in ps.iter().enumerate() {
            if inside(p) {
                run.push((p, ys.map_or(0.0, |y| y[i].as_f64().unwrap())));
            }
            if (!inside(p) || i + 1 == ps.len()) && !run.is_empty() {
                if run.len() >= 2 {
                    lines.push((l["k"].as_u64().unwrap() as u8, l["w"].as_f64().unwrap(), std::mem::take(&mut run)));
                }
                run.clear();
            }
        }
    }
    out.extend((lines.len() as u32).to_le_bytes());
    for (k, w, run) in &lines {
        out.push(*k);
        out.push((w * 4.0).round().clamp(0.0, 255.0) as u8);
        out.extend((run.len() as u16).to_le_bytes());
        for (p, y) in run {
            out.extend(q(p[0].as_f64().unwrap(), x0).to_le_bytes());
            out.extend(q(p[1].as_f64().unwrap(), z0).to_le_bytes());
            out.extend((((*y as f32) * QY).round().clamp(0.0, 65535.0) as u16).to_le_bytes());
        }
    }
    let hs = v["heroes"].as_array().expect("heroes");
    out.extend((hs.len() as u32).to_le_bytes());
    for h in hs {
        let key = h["key"].as_str().unwrap();
        out.push(HERO_KEYS.iter().position(|k| *k == key).unwrap_or_else(|| panic!("Wahrzeichen {key}")) as u8);
        let f = |k: &str| h[k].as_f64().unwrap_or(0.0) as f32;
        for x in [f("x"), f("z"), f("yaw"), h["size"][0].as_f64().unwrap_or(0.0) as f32, h["size"][1].as_f64().unwrap_or(0.0) as f32, f("y")] {
            out.extend(x.to_le_bytes());
        }
        pts2(&mut out, h["outline"].as_array().map_or(&[][..], |a| a.as_slice()));
    }
    out
}
