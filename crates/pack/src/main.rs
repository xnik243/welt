//! Baut web/assets aus assets-roh: Modelle (MegaKit glTF, Reihenfolge welt_shared::flora::MODELS, drei LOD-Stufen über meshopt)
//! und Texturen als Streifen (eine Lage untereinander je Bild), die der Browser in Textur-Arrays lädt.
//!
//! modelle.bin (LE): "WM01", u32 Modelle, Lagen, davon aus pflanzen_a.jpg, Lagengröße, Eckpunkte, Indizes;
//! je Modell f32 Höhe, f32 Radius, u32 Art, 3 × (u32 erster Index, u32 deckend, u32 maskiert);
//! Eckpunkte à 32 B: f32×3 Ort, i8×4 Normale, f32×2 UV, u8×4 Farbe, u8×4 (Lage, 1 = maskiert, Wind 0..255, Quader mit Weltmaß-UV: 1 Pflanzentextur, 2 Fels aus den Bodentexturen); Indizes u32.
//!
//! terrain.bin: echtes Gelände aus raw_data/geo (tools/geo_pipeline), Format in welt_shared::geo.
//! Aufruf nur Gelände: cargo run -p welt-pack --release -- --nur-gelaende
mod stadt;

use image::{imageops::FilterType, DynamicImage, RgbImage, RgbaImage};
use std::collections::HashMap;
use std::path::Path;
use welt_shared::flora::{Art, MODELS};

const SIZE: u32 = 1024;
const ROH: &str = "assets-roh";
const OUT: &str = "web/assets";

#[derive(Clone, Copy, Default)]
struct V {
    p: [f32; 3],
    n: [f32; 3],
    uv: [f32; 2],
    col: [u8; 4],
    layer: u16,
    mask: bool,
    wind: u8,
}

struct Mesh {
    v: Vec<V>,
    opaque: Vec<u32>,
    masked: Vec<u32>,
}

/// Bild-Lagen der Pflanzen in Fundreihenfolge (Dateiname, maskiert).
#[derive(Default)]
struct Layers(Vec<(String, bool)>);

impl Layers {
    fn get(&mut self, uri: &str, mask: bool) -> u16 {
        if let Some(i) = self.0.iter().position(|l| l.0 == uri) {
            self.0[i].1 |= mask;
            return i as u16;
        }
        self.0.push((uri.to_string(), mask));
        (self.0.len() - 1) as u16
    }
}

fn load_gltf(name: &str, layers: &mut Layers) -> Mesh {
    let path = Path::new(ROH).join("megakit/glTF").join(format!("{name}.gltf"));
    let g = gltf::Gltf::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    let bufs = gltf::import_buffers(&g.document, path.parent(), g.blob.clone()).expect("Puffer");
    let mut m = Mesh { v: Vec::new(), opaque: Vec::new(), masked: Vec::new() };
    for mesh in g.document.meshes() {
        for prim in mesh.primitives() {
            let r = prim.reader(|b| Some(&bufs[b.index()]));
            let mat = prim.material();
            let mask = mat.alpha_mode() == gltf::material::AlphaMode::Mask;
            let uri = match mat.pbr_metallic_roughness().base_color_texture().map(|t| t.texture().source().source()) {
                Some(gltf::image::Source::Uri { uri, .. }) => uri.to_string(),
                _ => panic!("{name}: Material ohne Bilddatei"),
            };
            let layer = layers.get(&uri, mask);
            let base = m.v.len() as u32;
            let pos: Vec<[f32; 3]> = r.read_positions().expect("Orte").collect();
            let nrm: Vec<[f32; 3]> = r.read_normals().map(|n| n.collect()).unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; pos.len()]);
            let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_else(|| vec![[0.0; 2]; pos.len()]);
            let col: Vec<[u8; 4]> = r.read_colors(0).map(|c| c.into_rgba_u8().collect()).unwrap_or_else(|| vec![[255; 4]; pos.len()]);
            for i in 0..pos.len() {
                m.v.push(V { p: pos[i], n: nrm[i], uv: uv[i], col: col[i], layer, mask, wind: 0 });
            }
            let idx: Vec<u32> = r.read_indices().expect("Indizes").into_u32().map(|i| i + base).collect();
            if mask { m.masked.extend(idx) } else { m.opaque.extend(idx) }
        }
    }
    m
}

/// Quader x, z −0,5..0,5, y 0..1 (Fuß unten); UV entsteht im Shader aus Weltmaß.
fn block(layer: u16) -> Mesh {
    let mut m = Mesh { v: Vec::new(), opaque: Vec::new(), masked: Vec::new() };
    for d in 0..3usize {
        let (u, w) = ((d + 1) % 3, (d + 2) % 3);
        for s in [-1.0f32, 1.0] {
            let b = m.v.len() as u32;
            for (a, c) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                let mut p = [0.0; 3];
                let mut n = [0.0; 3];
                p[d] = 0.5 * s;
                p[u] = a;
                p[w] = c;
                n[d] = s;
                p[1] += 0.5;
                m.v.push(V { p, n, uv: [0.0; 2], col: [255; 4], layer, mask: false, wind: 0 });
            }
            let q = if s > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
            m.opaque.extend(q.map(|k| b + k));
        }
    }
    m
}

fn simplify(v: &[V], idx: &[u32], keep: f32, sloppy: bool) -> Vec<u32> {
    if idx.is_empty() {
        return Vec::new();
    }
    let pos: Vec<f32> = v.iter().flat_map(|v| v.p).collect();
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(pos.as_ptr() as *const u8, pos.len() * 4) };
    let ad = meshopt::VertexDataAdapter::new(bytes, 12, 0).expect("Adapter");
    let target = ((idx.len() as f32 * keep) as usize / 3 * 3).max(3);
    let out = if sloppy { meshopt::simplify_sloppy(idx, &ad, target, 0.5, None) } else { meshopt::simplify(idx, &ad, target, 0.1, meshopt::SimplifyOptions::None, None) };
    if out.is_empty() { idx.to_vec() } else { out }
}

/// Blattkarten ausdünnen: nur jede soundsovielte zusammenhängende Karte behalten und um ihre Mitte vergrößern (neue Eckpunkte).
/// Große Teile (Stamm, Äste – bei manchen Bäumen in derselben Gruppe) bleiben in Originalgröße und werden nur vereinfacht.
fn thin(v: &mut Vec<V>, idx: &[u32], keep: f32, grow: f32, keep_big: f32) -> Vec<u32> {
    let mut par: HashMap<u32, u32> = HashMap::new();
    fn root(par: &mut HashMap<u32, u32>, mut x: u32) -> u32 {
        while let Some(&p) = par.get(&x) {
            if p == x {
                break;
            }
            x = p;
        }
        x
    }
    for t in idx.chunks(3) {
        let r = root(&mut par, t[0]);
        par.entry(r).or_insert(r);
        for &k in &t[1..] {
            let q = root(&mut par, k);
            par.insert(q, r);
        }
    }
    let mut comps: HashMap<u32, Vec<u32>> = HashMap::new();
    for t in idx.chunks(3) {
        let r = root(&mut par, t[0]);
        comps.entry(r).or_default().extend_from_slice(t);
    }
    let mut keys: Vec<u32> = comps.keys().copied().collect();
    keys.sort();
    let (mut out, mut big) = (Vec::new(), Vec::new());
    for (n, k) in keys.iter().enumerate() {
        let tris = &comps[k];
        if tris.len() > 3 * 48 {
            big.extend_from_slice(tris);
            continue;
        }
        if ((n as f32 * 0.618_034).fract()) >= keep {
            continue;
        }
        let mut uniq: Vec<u32> = tris.clone();
        uniq.sort();
        uniq.dedup();
        let c = uniq.iter().fold([0.0f32; 3], |a, &i| [a[0] + v[i as usize].p[0], a[1] + v[i as usize].p[1], a[2] + v[i as usize].p[2]]).map(|x| x / uniq.len() as f32);
        let base = v.len() as u32;
        let map: HashMap<u32, u32> = uniq.iter().enumerate().map(|(j, &i)| (i, base + j as u32)).collect();
        for &i in &uniq {
            let mut nv = v[i as usize];
            nv.p = [0, 1, 2].map(|a| c[a] + (nv.p[a] - c[a]) * grow);
            v.push(nv);
        }
        out.extend(tris.iter().map(|i| map[i]));
    }
    out.extend(if keep_big < 1.0 { simplify(v, &big, keep_big, true) } else { big });
    out
}

/// Bilder untereinander als Streifen speichern; maskierte: Farbe unter durchsichtigen Pixeln = mittlere Blattfarbe (keine dunklen Ränder in Mip-Stufen).
fn strip(files: &[(String, bool)], out: &str) {
    let mut img = RgbaImage::new(SIZE, SIZE * files.len() as u32);
    for (i, (f, mask)) in files.iter().enumerate() {
        let src = image::open(Path::new(ROH).join("megakit/glTF").join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        let mut t = src.resize_exact(SIZE, SIZE, FilterType::Lanczos3).to_rgba8();
        // Stimmung: rosa Laub der knorrigen Bäume und Büsche in dunkles, welkes Oliv umfärben (Helligkeit bleibt)
        // … und das lachsfarbene Totholz in kaltes, verwittertes Grau
        let tint = match f.as_str() {
            _ if f.starts_with("Leaves_TwistedTree") => Some([0.42f32 * 1.6, 0.40 * 1.6, 0.24 * 1.6]),
            "Bark_DeadTree.png" => Some([0.5, 0.5, 0.52]),
            _ => None,
        };
        if let Some(k) = tint {
            for p in t.pixels_mut() {
                let l = (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) / 255.0;
                let c = k.map(|k| (k * l * 255.0).min(255.0) as u8);
                (p[0], p[1], p[2]) = (c[0], c[1], c[2]);
            }
        }
        if *mask {
            let (mut sum, mut n) = ([0u64; 3], 0u64);
            for p in t.pixels().filter(|p| p[3] > 128) {
                (0..3).for_each(|k| sum[k] += p[k] as u64);
                n += 1;
            }
            let avg = sum.map(|s| (s / n.max(1)) as u8);
            for p in t.pixels_mut().filter(|p| p[3] < 8) {
                *p = image::Rgba([avg[0], avg[1], avg[2], 0]);
            }
        }
        image::imageops::replace(&mut img, &t, 0, (i as u32 * SIZE) as i64);
    }
    save(DynamicImage::ImageRgba8(img), out);
}

fn save(img: DynamicImage, out: &str) {
    let p = Path::new(OUT).join(out);
    if out.ends_with(".jpg") {
        let f = std::fs::File::create(&p).expect("Datei");
        let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 88);
        e.encode_image(&DynamicImage::ImageRgb8(img.to_rgb8())).expect("JPG");
    } else {
        img.save(&p).expect("PNG");
    }
    println!("{} {} KB", p.display(), std::fs::metadata(&p).map(|m| m.len() / 1024).unwrap_or(0));
}

/// Bodentexturen (ambientCG) in Material-Reihenfolge ab Gras: Farbe × Umgebungsverdeckung; Normale x, y + Höhe in Blau.
fn ground() {
    const SETS: [&str; 6] = ["Grass004", "Ground054", "Rock051", "Ground094C", "Snow012", "Ground037"];
    let mut farbe = RgbImage::new(SIZE, SIZE * SETS.len() as u32);
    let mut norm = RgbImage::new(SIZE, SIZE * SETS.len() as u32);
    for (i, s) in SETS.iter().enumerate() {
        let f = |k: &str| {
            let p = Path::new(ROH).join("ambientcg").join(s).join(format!("{s}_1K-JPG_{k}.jpg"));
            image::open(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).resize_exact(SIZE, SIZE, FilterType::Lanczos3)
        };
        let (c, n, d) = (f("Color").to_rgb8(), f("NormalGL").to_rgb8(), f("Displacement").to_luma8());
        let ao = Path::new(ROH).join("ambientcg").join(s).join(format!("{s}_1K-JPG_AmbientOcclusion.jpg")).exists().then(|| f("AmbientOcclusion").to_luma8());
        for y in 0..SIZE {
            for x in 0..SIZE {
                let a = ao.as_ref().map_or(1.0, |a| (a.get_pixel(x, y)[0] as f32 / 255.0).powf(0.6));
                let p = c.get_pixel(x, y);
                farbe.put_pixel(x, y + i as u32 * SIZE, image::Rgb([0, 1, 2].map(|k| (p[k] as f32 * a) as u8)));
                let q = n.get_pixel(x, y);
                norm.put_pixel(x, y + i as u32 * SIZE, image::Rgb([q[0], q[1], d.get_pixel(x, y)[0]]));
            }
        }
    }
    save(DynamicImage::ImageRgb8(farbe), "boden_farbe.jpg");
    save(DynamicImage::ImageRgb8(norm), "boden_norm.jpg");
}

/// Gelände-Rohdaten aus raw_data/geo zu web/assets/terrain.bin packen (u16-Raster zeilenweise als Differenzen, dann Deflate),
/// dazu Strömung, grobe Fernsicht-Höhen und die Stadt (Gebäude, Brücken, Wahrzeichen) sowie Karte und Ortsnamen für Taste M.
fn terrain() {
    let dir = Path::new("raw_data/geo");
    let Ok(meta) = std::fs::read_to_string(dir.join("world_meta.json")) else {
        println!("raw_data/geo fehlt: Gelände übersprungen (erst tools/geo_pipeline/build_innsbruck.py)");
        return;
    };
    let m: serde_json::Value = serde_json::from_str(&meta).expect("world_meta.json");
    let f = |k: &str| m[k].as_f64().unwrap_or_else(|| panic!("world_meta.json: {k}"));
    let (n, wn) = (f("grid") as usize, f("water_grid") as usize);
    let read = |name: &str, len: usize| {
        let b = std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(b.len(), len, "{name}: falsche Größe");
        b
    };
    let delta = |b: Vec<u8>, w: usize| -> Vec<u8> {
        let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let mut out = Vec::with_capacity(b.len());
        for row in v.chunks_exact(w) {
            let mut prev = 0u16;
            for &x in row {
                out.extend(x.wrapping_sub(prev).to_le_bytes());
                prev = x;
            }
        }
        out
    };
    let far_n = f("far_grid") as usize;
    let city: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("stadt.json")).expect("stadt.json")).expect("stadt.json");
    let blobs = [
        delta(read("terrain_height.bin", n * n * 2), n),
        read("terrain_mask.bin", n * n),
        delta(read("water.bin", wn * wn * 2), wn),
        read("flow.bin", wn * wn * 2),
        delta(read("far_height.bin", far_n * far_n * 2), far_n),
        stadt::encode(&city, f("data_x0") as f32, f("data_z0") as f32, f("size_m") as f32),
    ]
    .map(|b| miniz_oxide::deflate::compress_to_vec(&b, 9));
    let start = &m["start"];
    let mut out = b"WT02".to_vec();
    for v in [m["frame_gk"][0].as_f64().unwrap(), m["frame_gk"][1].as_f64().unwrap()] {
        out.extend(v.to_le_bytes());
    }
    for v in [f("data_x0"), f("data_z0"), f("size_m"), f("res_m"), f("y0_m"), f("y_span_m"), f("water_res_m"), start[0].as_f64().unwrap(), start[1].as_f64().unwrap(), start[2].as_f64().unwrap()] {
        out.extend((v as f32).to_le_bytes());
    }
    for v in [n, wn, blobs[0].len(), blobs[1].len(), blobs[2].len(), blobs[3].len(), far_n] {
        out.extend((v as u32).to_le_bytes());
    }
    out.extend((f("far_res_m") as f32).to_le_bytes());
    for v in [blobs[4].len(), blobs[5].len()] {
        out.extend((v as u32).to_le_bytes());
    }
    for b in &blobs {
        out.extend(b);
    }
    std::fs::write(Path::new(OUT).join("terrain.bin"), &out).expect("schreiben");
    for name in ["world_meta.json", "world_pois.json", "map_base.webp", "map_labels.json"] {
        std::fs::copy(dir.join(name), Path::new(OUT).join(name)).expect(name);
    }
    welt_shared::geo::parse(&out).expect("terrain.bin lässt sich nicht wieder lesen");
    let kb = blobs.each_ref().map(|b| b.len() / 1024);
    println!("terrain.bin {} KB (Höhe {}, Maske {}, Wasser {}, Strömung {}, Fernsicht {}, Stadt {} KB), {n}² Punkte", out.len() / 1024, kb[0], kb[1], kb[2], kb[3], kb[4], kb[5]);
}

fn main() {
    std::fs::create_dir_all(OUT).expect("Ordner");
    if std::env::args().any(|a| a == "--nur-gelaende") {
        return terrain();
    }
    terrain();
    let only_models = std::env::args().any(|a| a == "--nur-modelle");
    let mut layers = Layers::default();
    let mut meshes: Vec<Mesh> = MODELS.iter().filter(|m| !m.name.starts_with('@')).map(|m| load_gltf(m.name, &mut layers)).collect();
    let find = |l: &Layers, f: &str| l.0.iter().position(|x| x.0 == f).unwrap_or_else(|| panic!("{f} fehlt")) as u16;
    for m in MODELS.iter().filter(|m| m.name.starts_with('@')) {
        meshes.push(block(find(&layers, if m.name == "@stein" { "Rocks_Diffuse.png" } else { "Bark_NormalTree.png" })));
    }
    // Lagen umsortieren: deckende zuerst (JPG), maskierte danach (PNG)
    let mut order: Vec<usize> = (0..layers.0.len()).collect();
    order.sort_by_key(|&i| layers.0[i].1);
    let remap: HashMap<u16, u16> = order.iter().enumerate().map(|(new, &old)| (old as u16, new as u16)).collect();
    let sorted: Vec<(String, bool)> = order.iter().map(|&i| layers.0[i].clone()).collect();
    let n_jpg = sorted.iter().filter(|l| !l.1).count() as u32;

    let (mut verts, mut idx, mut head) = (Vec::<u8>::new(), Vec::<u32>::new(), Vec::<u8>::new());
    let mut nv = 0u32;
    for (mi, (model, mesh)) in MODELS.iter().zip(meshes.iter_mut()).enumerate() {
        let (lo, hi) = mesh.v.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.p[1]), b.max(v.p[1])));
        let h = hi.max(0.01);
        let rad = mesh.v.iter().map(|v| (v.p[0] * v.p[0] + v.p[2] * v.p[2]).sqrt()).fold(0.0f32, f32::max);
        for v in mesh.v.iter_mut() {
            v.layer = remap[&v.layer];
            let t = ((v.p[1] - lo) / (h - lo)).clamp(0.0, 1.0);
            v.wind = match model.art {
                Art::Baum => (t.powf(1.6) * 255.0) as u8,
                Art::Busch | Art::Klein | Art::Gras => (t * 255.0) as u8,
                _ => 0,
            };
        }
        // (Anteil deckend, grob vereinfachen, Anteil Blattkarten, Vergrößerung der Karten)
        let lods: [(f32, bool, f32, f32); 3] = match model.art {
            Art::Baum if model.name.starts_with("Dead") => [(1.0, false, 1.0, 1.0), (0.35, true, 1.0, 1.0), (0.06, true, 1.0, 1.0)],
            // LOD 2 nur bis zur Impostor-Schwelle (client config.rs imp_dist), dahinter Billboard-Impostor (tree_impostors.rs)
            Art::Baum => [(1.0, false, 1.0, 1.0), (0.3, true, 0.6, 1.3), (0.06, true, 0.38, 1.75)],
            Art::Busch => [(1.0, false, 1.0, 1.0), (0.4, true, 0.55, 1.35), (0.15, true, 0.25, 2.0)],
            Art::Stein => [(1.0, false, 1.0, 1.0), (0.4, false, 1.0, 1.0), (0.12, true, 1.0, 1.0)],
            _ => [(1.0, false, 1.0, 1.0); 3],
        };
        head.extend(h.to_le_bytes());
        head.extend(rad.to_le_bytes());
        head.extend((model.art as u32).to_le_bytes());
        let mut tris = Vec::new();
        for (keep, sloppy, mk, grow) in lods {
            let o = if keep < 1.0 { simplify(&mesh.v, &mesh.opaque, keep, sloppy) } else { mesh.opaque.clone() };
            let masked = mesh.masked.clone();
            let m = if mk < 1.0 { thin(&mut mesh.v, &masked, mk, grow, keep) } else { masked };
            for x in [idx.len() as u32, o.len() as u32, m.len() as u32] {
                head.extend(x.to_le_bytes());
            }
            tris.push((o.len() + m.len()) / 3);
            idx.extend(o.iter().chain(m.iter()).map(|i| i + nv));
        }
        for v in &mesh.v {
            for f in v.p {
                verts.extend(f.to_le_bytes());
            }
            let l = (v.n[0] * v.n[0] + v.n[1] * v.n[1] + v.n[2] * v.n[2]).sqrt().max(1e-6);
            verts.extend(v.n.map(|c| ((c / l) * 127.0).round() as i8 as u8));
            verts.push(0);
            verts.extend(v.uv[0].to_le_bytes());
            verts.extend(v.uv[1].to_le_bytes());
            verts.extend(v.col);
            verts.extend([v.layer as u8, v.mask as u8, v.wind, match model.name { "@holz" => 1, "@stein" => 2, _ => 0 }]);
        }
        nv += mesh.v.len() as u32;
        let avg = mesh.v.iter().fold([0u32; 3], |a, v| [a[0] + v.col[0] as u32, a[1] + v.col[1] as u32, a[2] + v.col[2] as u32]).map(|s| s / mesh.v.len().max(1) as u32);
        println!("{mi:2} {:24} h {h:5.2} r {rad:5.2} Dreiecke {tris:?} Farbe {avg:?}", model.name);
    }
    let mut out = b"WM01".to_vec();
    for x in [MODELS.len() as u32, sorted.len() as u32, n_jpg, SIZE, nv, idx.len() as u32] {
        out.extend(x.to_le_bytes());
    }
    out.extend(head);
    out.extend(verts);
    out.extend(idx.iter().flat_map(|i| i.to_le_bytes()));
    std::fs::write(Path::new(OUT).join("modelle.bin"), &out).expect("schreiben");
    println!("modelle.bin {} KB, Lagen {:?}", out.len() / 1024, sorted.iter().map(|l| &l.0).collect::<Vec<_>>());
    if !only_models {
        strip(&sorted[..n_jpg as usize], "pflanzen_a.jpg");
        strip(&sorted[n_jpg as usize..], "pflanzen_b.png");
        ground();
    }
}
