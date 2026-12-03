//! Browser-Spiel: Welt aus Seed + Änderungen, Spalten in Web Workern gemeshed, Laufen/Fliegen, Graben/Aufschütten,
//! Leistungsanzeige (F3) und Messflug (?messflug). JS (web/main.js) liefert Eingaben, Netz und Worker-Ergebnisse.
mod gfx;

use gfx::{ChunkGpu, Env, Gfx, Inst, PlantDraw};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::{HashMap, HashSet};
use wasm_bindgen::prelude::*;
use welt_shared::gen;
use welt_shared::mesh::{Done, Job};
use welt_shared::proto::{self, C2S, S2C};
use welt_shared::vox::{self, Key, Vox, CS, SURF, WY};

const DAY: f64 = 1200.0; // Sekunden je Tag
const START_PHASE: f64 = 0.14; // Vormittag
/// Halbe Breite der Schatten-Kaskaden in m (nah, fern).
const SHADOW_R: [f32; 2] = [40.0, 220.0];
/// Sichtweite in Chunks je Stufe (Eco, Hoch, Ultra, Extrem).
const RADIUS: [i32; 4] = [8, 12, 16, 20];
const EYE: f32 = 1.62;
const BENCH_S: f64 = 60.0;

#[wasm_bindgen(start)]
pub fn init() {
    console_error_panic_hook::set_once();
}

/// Spalte: `want` steigt bei Änderungen, `have` ist der Stand des gezeigten Gitters.
struct Col {
    want: u32,
    have: u32,
    inflight: Option<(u32, f64)>,
    keys: Vec<Key>,
    /// Pflanzen-Instanzen (32 Bytes), getrennt nach groß (Bäume, Büsche, Felsen, Quader) und klein (nur in der Nähe)
    big: Vec<u8>,
    small: Vec<u8>,
    water: Vec<u8>,
}

impl Col {
    fn new() -> Col {
        Col { want: 1, have: 0, inflight: None, keys: Vec::new(), big: Vec::new(), small: Vec::new(), water: Vec::new() }
    }
}

/// Sichtweiten je Art (welt_shared::flora::Art): bis LOD 0, bis LOD 1, sichtbar bis; `far` = Sichtweite, `q` = Stufenfaktor.
fn ranges(art: u32, far: f32, q: f32) -> [f32; 3] {
    match art {
        0 => [45.0, 130.0, far],
        1 => [25.0, 60.0, 170.0],
        2 => [55.0 * q; 3],
        3 => [38.0 * q; 3],
        4 => [35.0, 90.0, 320.0],
        5 => [40.0 * q; 3],
        _ => [far; 3],
    }
}
const SMALL_MAX: f32 = 55.0 * 1.3;
/// Pflanzen werfen nur bis hierher Schatten (nahe, ferne Kaskade); Rand für 6 m Bewegung und lange Abendschatten.
const SH_BAND: [f32; 2] = [100.0, 300.0];

#[derive(Default)]
struct Stat {
    t0: f64,
    n: u32,
    dt: f32,
    dt_max: f32,
    cpu: f32,
    job_ms: f32,
    jobs: u32,
    line: String,
}

struct Bench {
    start: Option<f64>,
    y: f32,
    dts: Vec<f32>,
    cpus: Vec<f32>,
    gpus: Vec<f32>,
    result: Option<String>,
}

#[wasm_bindgen]
pub struct Game {
    gfx: Gfx,
    env: Env,
    t: Terrain,
    online: bool,
    status: String,
    pending: HashSet<Key>,
    cols: HashMap<[i32; 2], Col>,
    last_pc: Option<[i32; 2]>,
    gpu: Vec<ChunkGpu>,
    slot: HashMap<Key, u32>,
    free: Vec<u32>,
    vis: Vec<u32>,
    sh: Vec<u32>,
    order: Vec<(f32, u32)>,
    insts: Vec<Inst>,
    out: Vec<Vec<u8>>,
    spawn: Vec3,
    pos: Vec3,
    vel: Vec3,
    yaw: f32,
    pitch: f32,
    ground: bool,
    fly: bool,
    keys: HashSet<String>,
    btn: [bool; 3],
    edit_cd: f32,
    pos_cd: f32,
    others: Vec<(u32, [f32; 3], f32)>,
    valley: Option<gen::Valley>,
    /// Startort für Bilder (?ort=feuer|fluss|wald|ruine|kreis), Look (?look=a), Tageszeit (?zeit=0..1)
    ort: String,
    look: u8,
    phase: f64,
    flora_dirty: bool,
    flora_at: Vec3,
    flora_t: f64,
    buckets: Vec<Vec<u8>>,
    inst_buf: Vec<u8>,
    draws: Vec<PlantDraw>,
    water_buf: Vec<u8>,
    sh2: Vec<u32>,
    flora_tris: [u32; 3],
    tier: u8,
    radius: i32,
    last: f64,
    quads: u32,
    stat: Stat,
    bench: Option<Bench>,
}

/// Geodaten (assets/terrain.bin) laden, vor `start`.
#[wasm_bindgen]
pub fn geo_init(b: &[u8]) -> Result<(), JsValue> {
    welt_shared::geo::init(b).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub async fn start(canvas: web_sys::HtmlCanvasElement, tier: u8, messflug: bool, look: u8, zeit: f64, ort: String) -> Result<Game, JsValue> {
    let (w, h) = (canvas.width(), canvas.height());
    let mut gfx = Gfx::new(canvas, w, h).await.map_err(|e| JsValue::from_str(&e))?;
    let tier = tier.min(3);
    gfx.set_tier(tier);
    Ok(Game {
        gfx,
        env: bytemuck::Zeroable::zeroed(),
        t: Terrain { seed: 0, mods: HashMap::new() },
        online: false,
        status: "Verbinde …".into(),
        pending: HashSet::new(),
        cols: HashMap::new(),
        last_pc: None,
        gpu: Vec::new(),
        slot: HashMap::new(),
        free: Vec::new(),
        vis: Vec::new(),
        sh: Vec::new(),
        order: Vec::new(),
        insts: Vec::new(),
        out: Vec::new(),
        spawn: Vec3::ZERO,
        pos: Vec3::new(2048.0, 100.0, 2048.0),
        vel: Vec3::ZERO,
        yaw: 0.0,
        pitch: -0.1,
        ground: false,
        fly: false,
        keys: HashSet::new(),
        btn: [false; 3],
        edit_cd: 0.0,
        pos_cd: 0.0,
        others: Vec::new(),
        valley: None,
        ort,
        look,
        phase: if (0.0..=1.0).contains(&zeit) { zeit } else { START_PHASE },
        flora_dirty: false,
        flora_at: Vec3::splat(-1e9),
        flora_t: 0.0,
        buckets: Vec::new(),
        inst_buf: Vec::new(),
        draws: Vec::new(),
        water_buf: Vec::new(),
        sh2: Vec::new(),
        flora_tris: [0; 3],
        tier,
        radius: RADIUS[tier as usize],
        last: 0.0,
        quads: 0,
        stat: Stat::default(),
        bench: messflug.then(|| Bench { start: None, y: 0.0, dts: Vec::new(), cpus: Vec::new(), gpus: Vec::new(), result: None }),
    })
}

fn planes(m: Mat4) -> [Vec4; 6] {
    let r = |i| m.row(i);
    [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1), r(2), r(3) - r(2)]
}

fn in_planes(p: &[Vec4; 6], lo: Vec3, hi: Vec3) -> bool {
    p.iter().all(|pl| pl.truncate().dot(Vec3::select(pl.truncate().cmpgt(Vec3::ZERO), hi, lo)) + pl.w >= 0.0)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lin(c: [f32; 3]) -> Vec3 {
    Vec3::from(c).powf(2.2)
}

#[wasm_bindgen]
impl Game {
    // ---------- Schnittstelle zu JS ----------

    pub fn net(&mut self, b: &[u8]) {
        let Some(m) = proto::dec::<S2C>(b) else { return };
        match m {
            S2C::Hello { seed, spawn, mods, geo, .. } => {
                self.t.seed = seed;
                let own = gen::fingerprint(seed);
                if own == geo {
                    web_sys::console::log_1(&format!("Geodaten bitgleich mit dem Server ({own:016x})").into());
                } else {
                    web_sys::console::error_1(&format!("Geodaten weichen ab: Browser {own:016x}, Server {geo:016x}").into());
                }
                self.spawn = Vec3::from(spawn);
                self.pos = self.spawn;
                self.pending = mods.into_iter().collect();
                self.online = true;
                self.status = "Lade Welt …".into();
                // zum höchsten Punkt in 500 m Umkreis schauen
                let (s, seed) = (self.spawn, self.t.seed);
                let a = (0..16).map(|i| i as f32 * 0.3927).max_by(|&a, &b| {
                    let h = |w: f32| gen::height(seed, s.x - 500.0 * w.sin(), s.z - 500.0 * w.cos());
                    h(a).total_cmp(&h(b))
                });
                self.yaw = a.unwrap_or(0.0);
                let v = gen::Valley::new(seed);
                self.place(&v);
                self.valley = Some(v);
            }
            S2C::Chunk { k, rle } => {
                let Some(d) = vox::unrle(&rle) else { return };
                self.t.mods.insert(k, (rle, d));
                self.pending.remove(&k);
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        if let Some(c) = self.cols.get_mut(&[k[0] + dx, k[2] + dz]) {
                            c.want += 1;
                        }
                    }
                }
            }
            S2C::Players(list) => self.others = list,
            S2C::Kick(msg) => {
                self.online = false;
                self.status = msg;
            }
        }
    }

    /// modelle.bin übernehmen; Rückgabe [Lagen, davon aus pflanzen_a.jpg, Lagengröße] für das Laden der Texturen.
    pub fn models(&mut self, b: &[u8]) -> Result<Vec<u32>, JsValue> {
        let (l, j, s) = self.gfx.set_models(b).map_err(|e| JsValue::from_str(&e))?;
        self.buckets = vec![Vec::new(); self.gfx.models.len() * 9];
        self.flora_dirty = true;
        Ok(vec![l, j, s])
    }

    /// Eine Mip-Stufe einer Texturlage (kind 0 Boden-Farbe, 1 Boden-Normale, 2 Pflanzen).
    pub fn tex(&mut self, kind: u32, layers: u32, size: u32, layer: u32, mip: u32, bmp: web_sys::ImageBitmap) {
        #[cfg(target_arch = "wasm32")]
        self.gfx.tex(kind as usize, layers, size, layer, mip, &bmp);
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (kind, layers, size, layer, mip, bmp);
    }

    /// Nächste Nachricht an den Server (undefined, wenn keine).
    pub fn take_out(&mut self) -> Option<Vec<u8>> {
        self.out.pop()
    }

    /// Nächster Meshing-Auftrag für einen freien Worker: Spalten mit Änderungen zuerst, sonst die nächste.
    pub fn next_job(&mut self, now: f64) -> Option<Vec<u8>> {
        let pc = [(self.pos.x / CS as f32).floor() as i32, (self.pos.z / CS as f32).floor() as i32];
        let mut best: Option<([i32; 2], i64)> = None;
        for (c, col) in &self.cols {
            if col.inflight.is_some() || col.have == col.want || self.blocked(*c) {
                continue;
            }
            let d = ((c[0] - pc[0]).pow(2) + (c[1] - pc[1]).pow(2)) as i64 - if col.have > 0 { 1 << 30 } else { 0 };
            if best.is_none_or(|b| d < b.1) {
                best = Some((*c, d));
            }
        }
        let (c, _) = best?;
        let mut mods = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                for cy in 0..WY {
                    if let Some((rle, _)) = self.t.mods.get(&[c[0] + dx, cy, c[1] + dz]) {
                        mods.push(([c[0] + dx, cy, c[1] + dz], rle.clone()));
                    }
                }
            }
        }
        let col = self.cols.get_mut(&c)?;
        col.inflight = Some((col.want, now));
        Some(proto::enc(&Job { seed: self.t.seed, col: c, mods }))
    }

    pub fn job_done(&mut self, b: &[u8], now: f64) {
        let Some(d) = proto::dec::<Done>(b) else { return };
        let Some(col) = self.cols.get_mut(&d.col) else { return };
        let Some((gen, t)) = col.inflight.take() else { return };
        col.have = gen;
        col.big.clear();
        col.small.clear();
        for rec in d.plants.chunks_exact(32) {
            let m = u16::from_le_bytes([rec[28], rec[29]]) as usize;
            let art = self.gfx.models.get(m).map_or(0, |m| m.art);
            if matches!(art, 2 | 3 | 5) { col.small.extend_from_slice(rec) } else { col.big.extend_from_slice(rec) }
        }
        col.water = d.water;
        self.flora_dirty = true;
        let old = std::mem::take(&mut col.keys);
        col.keys = d.chunks.iter().map(|c| c.0).collect();
        self.stat.job_ms += (now - t) as f32;
        self.stat.jobs += 1;
        for k in old {
            if !d.chunks.iter().any(|c| c.0 == k) {
                if let Some(i) = self.slot.remove(&k) {
                    self.gpu[i as usize].quads = 0;
                    self.free.push(i);
                }
            }
        }
        for (k, verts) in &d.chunks {
            let i = match self.slot.get(k) {
                Some(&i) => i,
                None => {
                    let i = self.free.pop().unwrap_or_else(|| {
                        self.gpu.push(ChunkGpu::default());
                        self.gpu.len() as u32 - 1
                    });
                    self.slot.insert(*k, i);
                    i
                }
            };
            let org = [(k[0] * CS) as f32, (k[1] * CS) as f32, (k[2] * CS) as f32];
            self.gfx.upload(&mut self.gpu[i as usize], org, verts);
        }
    }

    pub fn key(&mut self, code: String, down: bool) {
        if down {
            if code == "KeyF" && !self.keys.contains(&code) {
                self.fly = !self.fly;
                self.vel = Vec3::ZERO;
            }
            self.keys.insert(code);
        } else {
            self.keys.remove(&code);
        }
    }

    pub fn mouse_move(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.0022;
        self.pitch = (self.pitch - dy * 0.0022).clamp(-1.55, 1.55);
    }

    pub fn mouse_btn(&mut self, b: u8, down: bool) {
        if let Some(s) = self.btn.get_mut(b as usize) {
            *s = down;
            if down {
                self.edit_cd = 0.0;
            }
        }
    }

    /// Maus freigegeben: nichts bleibt gedrückt.
    pub fn clear_input(&mut self) {
        self.keys.clear();
        self.btn = [false; 3];
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.gfx.resize(w, h);
    }

    pub fn set_tier(&mut self, t: u8) {
        self.tier = t.min(3);
        self.radius = RADIUS[self.tier as usize];
        self.gfx.set_tier(self.tier);
        self.last_pc = None;
    }

    /// Text in der Bildmitte (Laden, Fehler); leer im Spiel.
    pub fn status(&self) -> String {
        self.status.clone()
    }

    /// Leistungsanzeige (F3), einmal je Sekunde neu.
    pub fn overlay(&self) -> String {
        self.stat.line.clone()
    }

    /// Ergebnis des Messflugs, sobald fertig.
    pub fn bench_result(&self) -> Option<String> {
        self.bench.as_ref().and_then(|b| b.result.clone())
    }

    /// Ein Bild: `now` aus requestAnimationFrame, `cpu_last` = Dauer des letzten `frame`-Aufrufs in ms (misst JS).
    pub fn frame(&mut self, now: f64, cpu_last: f32) {
        let dt = if self.last == 0.0 { 0.016 } else { ((now - self.last) / 1000.0) as f32 };
        self.last = now;
        self.stats(now, dt, cpu_last);
        if self.online {
            self.stream();
            let here = self.cols.get(&self.col_of(self.pos)).is_some_and(|c| c.have > 0);
            if self.bench.is_some() {
                self.bench_step(now, dt, cpu_last);
            } else if here {
                self.status.clear();
                self.physics(dt.min(0.1));
                self.edits(dt.min(0.1));
            }
            self.pos_cd -= dt;
            if self.pos_cd <= 0.0 {
                self.pos_cd = 0.1;
                self.out.push(proto::enc(&C2S::Pos { p: self.pos.to_array(), yaw: self.yaw }));
            }
        }
        self.draw(now);
    }
}


/// Gelände für Abfragen im Hauptthread: gleiche Dichte wie beim Meshing (Generator, darüber geänderte Chunks).
struct Terrain {
    seed: u32,
    mods: HashMap<Key, (Vec<u8>, Vec<Vox>)>,
}

impl Terrain {
    fn dens(&self, x: i32, y: i32, z: i32) -> f32 {
        let k = vox::key_of(x, y, z);
        match self.mods.get(&k) {
            Some((_, d)) => d[vox::idx(x - k[0] * CS, y - k[1] * CS, z - k[2] * CS)].d as f32,
            None => gen::density(self.seed, x, y, z) as f32,
        }
    }

    fn solid(&self, p: Vec3) -> bool {
        let b = p.floor();
        let f = p - b;
        let (x, y, z) = (b.x as i32, b.y as i32, b.z as i32);
        let mut s = 0.0;
        for k in 0..8 {
            let (dx, dy, dz) = (k & 1, k >> 1 & 1, k >> 2 & 1);
            let w = (if dx == 1 { f.x } else { 1.0 - f.x }) * (if dy == 1 { f.y } else { 1.0 - f.y }) * (if dz == 1 { f.z } else { 1.0 - f.z });
            s += w * self.dens(x + dx, y + dy, z + dz);
        }
        s >= SURF as f32
    }

    /// Körper an Ort `p` (Füße) in Bewegungsrichtung `dir` blockiert?
    fn body_blocked(&self, p: Vec3, dir: Vec3) -> bool {
        let ahead = p + dir.normalize_or_zero() * 0.3;
        [0.45, 1.0, 1.7].iter().any(|&h| self.solid(ahead + Vec3::Y * h))
    }
}

/// Laufen mit Schwerkraft: Teilschritte ≤ 0,25 m, Stufen bis 0,6 m, Gleiten an Wänden, Füße aus dem Boden schieben.
/// `target`: gewünschte waagerechte Geschwindigkeit (m/s).
fn walk(t: &Terrain, pos: &mut Vec3, vel: &mut Vec3, ground: &mut bool, target: Vec3, jump: bool, dt: f32) {
    let a = if *ground { 14.0 } else { 3.0 };
    let hv = Vec3::new(vel.x, 0.0, vel.z).lerp(target, (a * dt).min(1.0));
    *vel = Vec3::new(hv.x, (vel.y - 22.0 * dt).max(-55.0), hv.z);
    if *ground && jump {
        vel.y = 7.2;
    }
    let n = ((vel.length() * dt / 0.25).ceil() as i32).max(1);
    let h = dt / n as f32;
    *ground = false;
    for _ in 0..n {
        let d = Vec3::new(vel.x, 0.0, vel.z) * h;
        if d != Vec3::ZERO {
            let np = *pos + d;
            if !t.body_blocked(np, d) {
                *pos = np;
            } else if !t.body_blocked(np + Vec3::Y * 0.6, d) && !t.solid(*pos + Vec3::Y * 2.4) {
                *pos = np + Vec3::Y * 0.6;
            } else {
                for m in [Vec3::new(d.x, 0.0, 0.0), Vec3::new(0.0, 0.0, d.z)] {
                    if m != Vec3::ZERO && !t.body_blocked(*pos + m, m) {
                        *pos += m;
                    } else {
                        *vel *= if m.x != 0.0 { Vec3::new(0.0, 1.0, 1.0) } else { Vec3::new(1.0, 1.0, 0.0) };
                    }
                }
            }
        }
        let mut i = 0;
        while t.solid(*pos) && i < 12 {
            pos.y += 0.05;
            i += 1;
        }
        if i > 0 {
            vel.y = vel.y.max(0.0);
            *ground = true;
        }
        let np = *pos + Vec3::Y * vel.y * h;
        if vel.y <= 0.0 && t.solid(np) {
            let (mut lo, mut hi) = (np.y, pos.y);
            for _ in 0..6 {
                let m = (lo + hi) * 0.5;
                if t.solid(Vec3::new(np.x, m, np.z)) {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            pos.y = hi;
            vel.y = 0.0;
            *ground = true;
        } else if vel.y > 0.0 && t.solid(np + Vec3::Y * 1.8) {
            vel.y = 0.0;
        } else {
            *pos = np;
        }
    }
    *pos = clamp_world(*pos);
}

/// Im Gelände der Geodaten halten (0,5 m vom Rand).
fn clamp_world(p: Vec3) -> Vec3 {
    let b = welt_shared::geo::get().bounds();
    p.clamp(Vec3::new(b[0] + 0.5, -20.0, b[1] + 0.5), Vec3::new(b[2] - 0.5, (WY * CS) as f32 + 200.0, b[3] - 0.5))
}

impl Game {
    fn col_of(&self, p: Vec3) -> [i32; 2] {
        [(p.x / CS as f32).floor() as i32, (p.z / CS as f32).floor() as i32]
    }

    /// Wartet die Spalte noch auf geänderte Chunks vom Server?
    fn blocked(&self, c: [i32; 2]) -> bool {
        !self.pending.is_empty() && (-1..=1).any(|dz| (-1..=1).any(|dx| (0..WY).any(|cy| self.pending.contains(&[c[0] + dx, cy, c[1] + dz]))))
    }

    /// Spalten im Umkreis anlegen, ferne freigeben (nur wenn der Spieler die Spalte wechselt).
    fn stream(&mut self) {
        let pc = self.col_of(self.pos);
        if self.last_pc == Some(pc) {
            return;
        }
        self.last_pc = Some(pc);
        let r = self.radius;
        for dz in -r..=r {
            for dx in -r..=r {
                let c = [pc[0] + dx, pc[1] + dz];
                if dx * dx + dz * dz <= r * r && vox::col_in_world(c) {
                    self.cols.entry(c).or_insert_with(Col::new);
                }
            }
        }
        let far = (r + 2) * (r + 2);
        let gone: Vec<[i32; 2]> = self.cols.keys().filter(|c| (c[0] - pc[0]).pow(2) + (c[1] - pc[1]).pow(2) > far).copied().collect();
        self.flora_dirty = true;
        for c in gone {
            if let Some(col) = self.cols.remove(&c) {
                for k in col.keys {
                    if let Some(i) = self.slot.remove(&k) {
                        self.gpu[i as usize].quads = 0;
                        self.free.push(i);
                    }
                }
            }
        }
    }

    /// Für Bilder: an einen Ort des Tals stellen und hinschauen.
    fn place(&mut self, v: &gen::Valley) {
        let seed = self.t.seed;
        let ground = |x: f32, z: f32| Vec3::new(x, gen::height(seed, x, z), z);
        let at = |p: [f32; 3]| Vec3::new(p[0], p[1], p[2]);
        let mut lift = 0.0;
        let (from, to) = match self.ort.as_str() {
            "feuer" => (at(v.camp) + Vec3::new(4.5, 0.0, 3.0), at(v.camp)),
            "kreis" => (at(v.circle) + Vec3::new(-11.0, 0.0, 9.0), at(v.circle)),
            "ruine" => (at(v.ruin) + Vec3::new(9.5, 0.0, -7.0), at(v.ruin)),
            "fluss" => {
                let [dx, dz, half] = v.bridge_dir;
                let b = at(v.bridge);
                (b + Vec3::new(dx, 0.0, dz) * (half + 6.0) + Vec3::new(dz, 0.0, -dx) * 18.0, b)
            }
            "wald" => {
                // dichtester Wald im Umkreis, Blick tiefer hinein
                let s = at(v.spawn);
                let mut best = (0.0f32, s);
                for r in [40.0f32, 70.0, 100.0, 140.0] {
                    for k in 0..24 {
                        let a = k as f32 * 0.2618;
                        let p = s + Vec3::new(a.cos(), 0.0, a.sin()) * r;
                        let f = gen::forest(seed, p.x, p.z);
                        if f > best.0 && gen::shape(seed, p.x, p.z).2 > 3.0 {
                            best = (f, p);
                        }
                    }
                }
                let p = best.1;
                (p, p + (p - s).normalize_or_zero() * 30.0)
            }
            // ort=x,z,Höhe über Boden,Ziel-x,Ziel-z: Bild aus der Luft, schaltet Fliegen ein
            o if o.contains(',') => {
                let v: Vec<f32> = o.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                let [x, z, up, tx, tz] = v[..] else { return };
                lift = up;
                (Vec3::new(x, 0.0, z), ground(tx, tz))
            }
            _ => return,
        };
        let from = ground(from.x, from.z) + Vec3::Y * (0.2 + lift);
        let d = to - from;
        self.pos = from;
        self.yaw = (-d.x).atan2(-d.z);
        self.pitch = if lift > 0.0 { (d.y / Vec2::new(d.x, d.z).length().max(1.0)).atan() } else { -0.06 };
        self.fly |= lift > 0.0;
    }

    /// Pflanzen nach Entfernung in Modell × LOD sortieren und hochladen; Flusswasser sammeln.
    /// ponytail: nur bei Bewegung ≥ 6 m oder neuen Spalten, ohne Sichtkegel (GPU verwirft Unsichtbares); bei Engpass Culling je Spalte oder per Compute
    fn rebuild_flora(&mut self, eye: Vec3, now: f64) {
        let moved = Vec2::new(eye.x - self.flora_at.x, eye.z - self.flora_at.z).length() > 6.0;
        if self.buckets.is_empty() || !(moved || (self.flora_dirty && now - self.flora_t > 300.0)) {
            return;
        }
        self.flora_dirty = false;
        self.flora_at = eye;
        self.flora_t = now;
        for b in &mut self.buckets {
            b.clear();
        }
        self.water_buf.clear();
        let far = (self.radius * CS) as f32;
        let q = [0.5, 0.75, 1.0, 1.3][self.tier as usize];
        let models = &self.gfx.models;
        let f32_at = |r: &[u8], i: usize| f32::from_le_bytes([r[i], r[i + 1], r[i + 2], r[i + 3]]);
        for (c, col) in &self.cols {
            let cd = Vec2::new((c[0] * CS + CS / 2) as f32 - eye.x, (c[1] * CS + CS / 2) as f32 - eye.z).length() - 23.0;
            if cd > far {
                continue;
            }
            self.water_buf.extend_from_slice(&col.water);
            for (list, small) in [(&col.big, false), (&col.small, true)] {
                if small && cd > SMALL_MAX * q {
                    continue;
                }
                for rec in list.chunks_exact(32) {
                    let m = u16::from_le_bytes([rec[28], rec[29]]) as usize;
                    let Some(mi) = models.get(m) else { continue };
                    let d = Vec2::new(f32_at(rec, 0) - eye.x, f32_at(rec, 8) - eye.z).length();
                    let r = ranges(mi.art, far, q);
                    let lod = if d < r[0] { 0 } else if d < r[1] { 1 } else if d < r[2] { 2 } else { continue };
                    // Band für die Schatten-Kaskaden (nah, mittel, nur im Bild)
                    let band = SH_BAND.iter().position(|&b| d < b).unwrap_or(2);
                    self.buckets[(m * 3 + lod) * 3 + band].extend_from_slice(rec);
                }
            }
        }
        self.inst_buf.clear();
        self.draws.clear();
        for (i, b) in self.buckets.chunks_exact(3).enumerate() {
            let n = b.iter().map(|b| b.len() as u32 / 32).collect::<Vec<_>>();
            if n.iter().sum::<u32>() > 0 {
                self.draws.push(PlantDraw { m: (i / 3) as u16, lod: (i % 3) as u8, start: (self.inst_buf.len() / 32) as u32, n: n[0] + n[1] + n[2], sh: [n[0], n[0] + n[1]] });
                b.iter().for_each(|b| self.inst_buf.extend_from_slice(b));
            }
        }
        self.flora_tris = [0; 3];
        for d in &self.draws {
            let Some(m) = models.get(d.m as usize) else { continue };
            let t = |l: usize| (m.lods[l][1] + m.lods[l][2]) / 3;
            let l = d.lod as usize;
            self.flora_tris[0] += d.n * t(l);
            if m.art != 3 {
                self.flora_tris[1] += d.sh[0] * t(l);
                if m.art != 2 && m.art != 5 {
                    self.flora_tris[2] += d.sh[1] * t(2);
                }
            }
        }
        self.gfx.set_plants(&self.inst_buf, &self.draws);
        self.gfx.set_water(&self.water_buf);
    }

    fn look(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }

    fn physics(&mut self, dt: f32) {
        let k = |c: &str| self.keys.contains(c);
        let (fwd, right) = (Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()), Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin()));
        let mut wish = Vec3::ZERO;
        for (c, d) in [("KeyW", fwd), ("KeyS", -fwd), ("KeyD", right), ("KeyA", -right)] {
            if k(c) {
                wish += d;
            }
        }
        let (wish, run, jump) = (wish.normalize_or_zero(), k("ShiftLeft") || k("ShiftRight"), k("Space"));
        if self.fly {
            let up = (jump as i32 - k("KeyC") as i32) as f32;
            let v = (wish + Vec3::Y * up).normalize_or_zero() * if run { 70.0 } else { 20.0 };
            self.pos = clamp_world(self.pos + v * dt);
            return;
        }
        walk(&self.t, &mut self.pos, &mut self.vel, &mut self.ground, wish * if run { 8.0 } else { 4.5 }, jump, dt);
    }

    /// Linke Taste gräbt, rechte schüttet auf; gedrückt halten wiederholt.
    fn edits(&mut self, dt: f32) {
        self.edit_cd -= dt;
        let (dig, add) = (self.btn[0], self.btn[2]);
        if !(dig || add) || self.edit_cd > 0.0 {
            return;
        }
        self.edit_cd = 0.15;
        let (eye, dir) = (self.pos + Vec3::Y * EYE, self.look());
        let (mut t, mut prev) = (0.0, 0.0);
        while t < 8.0 {
            if self.t.solid(eye + dir * t) {
                let (mut a, mut b) = (prev, t);
                for _ in 0..6 {
                    let m = (a + b) * 0.5;
                    if self.t.solid(eye + dir * m) {
                        b = m;
                    } else {
                        a = m;
                    }
                }
                let hit = eye + dir * b;
                if dig {
                    self.out.push(proto::enc(&C2S::Edit { p: hit.to_array(), r: 1.4, add: false }));
                } else {
                    let c = hit - dir * 0.9;
                    // nicht in den eigenen Körper schütten
                    let axis = Vec3::new(self.pos.x, c.y.clamp(self.pos.y, self.pos.y + 1.8), self.pos.z);
                    if c.distance(axis) > 1.2 + 0.45 {
                        self.out.push(proto::enc(&C2S::Edit { p: c.to_array(), r: 1.2, add: true }));
                    }
                }
                return;
            }
            prev = t;
            t += 0.1;
        }
    }

    // ---------- Messflug: 60 s feste Acht um den Startort, 30 m über Grund ----------

    fn bench_step(&mut self, now: f64, dt: f32, cpu: f32) {
        let Some(b) = self.bench.as_mut() else { return };
        let ready = self.cols.values().filter(|c| c.have > 0).count();
        if b.start.is_none() {
            // erst losfliegen, wenn der Umkreis geladen ist
            if ready < self.cols.len() || self.cols.is_empty() {
                self.status = format!("Messflug: lade Welt {} / {} Spalten …", ready, self.cols.len());
                return;
            }
            self.status.clear();
            b.start = Some(now);
            b.y = self.pos.y + 30.0;
        }
        let t = (now - b.start.unwrap_or(now)) / 1000.0;
        if t >= BENCH_S {
            if b.result.is_none() {
                let mut d = b.dts.clone();
                d.sort_by(f32::total_cmp);
                let n = d.len().max(1) as f32;
                let avg = d.iter().sum::<f32>() / n;
                let p99 = d.get(((d.len() as f32) * 0.99) as usize).copied().unwrap_or(0.0);
                let mean = |v: &Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
                b.result = Some(format!(
                    "Messflug {:.0} s: {:.1} fps im Mittel, 1%-Tief {:.1} fps (p99 {:.1} ms), längstes Bild {:.1} ms, Ruckler >33 ms: {}, CPU {:.2} ms, GPU {:.2} ms, Stufe {}, {}, {} Chunks, {:.0}k Vierecke im Bild, Pflanzen {:?}k Dreiecke (Bild, Schatten nah, fern)",
                    BENCH_S,
                    1000.0 / avg.max(0.001),
                    1000.0 / p99.max(0.001),
                    p99,
                    d.last().copied().unwrap_or(0.0),
                    d.iter().filter(|&&x| x > 33.4).count(),
                    mean(&b.cpus),
                    mean(&b.gpus),
                    self.tier,
                    if self.gfx.webgpu { "WebGPU" } else { "WebGL 2" },
                    self.slot.len(),
                    self.quads as f32 / 1000.0,
                    self.flora_tris.map(|t| t / 1000),
                ));
            }
            return;
        }
        b.dts.push(dt * 1000.0);
        b.cpus.push(cpu);
        b.gpus.push(self.gfx.gpu_ms);
        let w = std::f64::consts::TAU / BENCH_S;
        let r = 520.0;
        let at = |t: f64| Vec3::new((r * (w * t).sin()) as f32, 0.0, (r * 0.5 * (2.0 * w * t).sin()) as f32);
        let base = Vec3::new(self.spawn.x, 0.0, self.spawn.z);
        let p = base + at(t);
        let ahead = base + at(t + 1.0);
        let ground = [0.0f32, 0.5, 1.0].iter().map(|&f| {
            let q = p.lerp(ahead, f);
            gen::height(self.t.seed, q.x, q.z)
        });
        let target = ground.fold(0.0f32, f32::max) + 30.0;
        b.y += (target - b.y) * (dt * 1.5).min(1.0);
        self.pos = Vec3::new(p.x, b.y, p.z);
        let d = (ahead - p).normalize_or_zero();
        self.yaw = (-d.x).atan2(-d.z);
        self.pitch = -0.18;
    }

    fn stats(&mut self, now: f64, dt: f32, cpu: f32) {
        let s = &mut self.stat;
        s.n += 1;
        s.dt += dt;
        s.dt_max = s.dt_max.max(dt);
        s.cpu += cpu;
        if now - s.t0 < 1000.0 {
            return;
        }
        let n = s.n.max(1) as f32;
        let ready = self.cols.values().filter(|c| c.have > 0).count();
        let busy = self.cols.values().filter(|c| c.inflight.is_some()).count();
        s.line = format!(
            "{:.0} fps · {:.1} ms (max {:.1}) · CPU {:.2} ms · GPU {}\nChunks {} sichtbar / {} · {:.0}k Vierecke · Spalten {}/{} · Worker {} · Meshing {:.1} ms\n{} {} · Stufe {} · Sicht {} m · {:.0} {:.0} {:.0}{}",
            n / s.dt.max(0.001),
            s.dt / n * 1000.0,
            s.dt_max * 1000.0,
            s.cpu / n,
            if self.gfx.gpu_ms > 0.0 { format!("{:.2} ms", self.gfx.gpu_ms) } else { "–".into() },
            self.vis.len(),
            self.slot.len(),
            self.quads as f32 / 1000.0,
            ready,
            self.cols.len(),
            busy,
            s.job_ms / s.jobs.max(1) as f32,
            if self.gfx.webgpu { "WebGPU" } else { "WebGL 2" },
            self.gfx.adapter_name,
            self.tier,
            self.radius * CS,
            self.pos.x,
            self.pos.y,
            self.pos.z,
            if self.fly { " · fliegt (F)" } else { "" },
        );
        *s = Stat { t0: now, line: std::mem::take(&mut s.line), ..Stat::default() };
    }

    // ---------- Zeichnen ----------

    fn draw(&mut self, now: f64) {
        let t = if self.bench.is_some() { START_PHASE * DAY + 60.0 } else { self.phase * DAY + now / 1000.0 };
        let eye = self.pos + Vec3::Y * EYE;
        let dir = self.look();
        let far = (self.radius * CS) as f32 + 64.0;
        let vp = Mat4::perspective_rh(70f32.to_radians(), self.gfx.aspect(), 0.1, far) * Mat4::look_to_rh(eye, dir, Vec3::Y);

        // Sonne, Himmel, Licht (Tag 20 min)
        let a = ((t / DAY).fract() * std::f64::consts::TAU) as f32;
        let sun = Vec3::new(a.cos(), a.sin(), 0.35).normalize();
        let e = sun.y;
        let day = smooth(-0.1, 0.22, e);
        let dusk = (-((e - 0.06) / 0.13).powi(2)).exp();
        // Stimmung: kalt, bedeckt, grau; Abendrot nur als fahles, schmutziges Glimmen; Nächte fast schwarz
        let zen = lin([0.012, 0.016, 0.03]).lerp(lin([0.30, 0.35, 0.42]), day).lerp(lin([0.26, 0.24, 0.30]), dusk * 0.5);
        let hor = lin([0.03, 0.038, 0.055]).lerp(lin([0.50, 0.54, 0.58]), day).lerp(lin([0.62, 0.44, 0.34]), dusk * 0.6);
        let amb = Vec3::new(0.012, 0.016, 0.028).lerp(Vec3::new(0.15, 0.165, 0.19), day).lerp(Vec3::new(0.12, 0.10, 0.10), dusk * 0.4);
        let gnd = amb * Vec3::new(0.45, 0.45, 0.42);
        let (ldir, lcol, strength) = if e > -0.04 {
            (sun, Vec3::new(1.0, 0.5, 0.25).lerp(Vec3::new(0.92, 0.9, 0.86), smooth(0.0, 0.35, e)) * 0.62 * smooth(-0.04, 0.08, e), 0.85)
        } else {
            (-sun, Vec3::new(0.3, 0.38, 0.6) * 0.18 * smooth(0.04, 0.2, -e), 0.6)
        };

        // Schatten-Kaskaden: orthografisch um den Blickpunkt, auf Texel gerastet (kein Flimmern beim Gehen)
        let size = if self.tier >= 2 { 2048.0 } else { 1024.0 };
        let up = if ldir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let lview = Mat4::look_to_rh(Vec3::ZERO, -ldir, up);
        let cascade = |r: f32| {
            let center = eye + Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero() * r * 0.45;
            let c = lview.transform_point3(center);
            let texel = 2.0 * r / size;
            let (cx, cy) = ((c.x / texel).floor() * texel, (c.y / texel).floor() * texel);
            Mat4::orthographic_rh(cx - r, cx + r, cy - r, cy + r, -c.z - 500.0, -c.z + 500.0) * lview
        };
        let (lvp, lvp2) = (cascade(SHADOW_R[0]), cascade(SHADOW_R[1]));
        // Morgennebel im Tal, tagsüber Dunst, nachts dichter
        let morning = smooth(0.35, 0.05, e) * (a.cos() > 0.0) as u8 as f32;
        let fog_d = 0.006 + 0.016 * morning + 0.006 * (1.0 - day);
        let fog_base = self.valley.map_or(60.0, |v| v.spawn[1] - 12.0);

        let g = &mut self.env;
        g.vp = vp.to_cols_array_2d();
        g.ivp = vp.inverse().to_cols_array_2d();
        g.lvp = lvp.to_cols_array_2d();
        g.lvp2 = lvp2.to_cols_array_2d();
        g.fog = [fog_d, fog_base, 0.035, self.look as f32];
        g.cam = [eye.x, eye.y, eye.z, (t % 3600.0) as f32];
        g.sun = [ldir.x, ldir.y, ldir.z, strength];
        g.sun_col = [lcol.x, lcol.y, lcol.z, 1.0 + 1.2 * (1.0 - day)];
        g.sky_dir = [sun.x, sun.y, sun.z, day];
        g.zen = [zen.x, zen.y, zen.z, smooth(0.05, -0.2, e)];
        g.hor = [hor.x, hor.y, hor.z, far - 48.0];
        g.amb = [amb.x, amb.y, amb.z, dusk];
        g.gnd = [gnd.x, gnd.y, gnd.z, 0.0];
        g.par = [0.0; 4];
        // Lagerfeuer: flackerndes warmes Licht, der einzige Trost
        if let Some(v) = &self.valley {
            let tt = now as f32 / 1000.0;
            let fl = 0.8 + 0.12 * (tt * 13.0).sin() + 0.08 * (tt * 23.7).sin() + 0.05 * (tt * 41.0).sin();
            g.lpos[0] = [v.camp[0], v.camp[1] + 0.7, v.camp[2], 14.0];
            g.lcol[0] = [3.2 * fl, 1.25 * fl, 0.35 * fl, 0.0];
            g.gnd[3] = 1.0;
        }

        // Sichtbare Chunks (vorn zuerst) und Schattenwerfer
        let (pv, pl, pl2) = (planes(vp), planes(lvp), planes(lvp2));
        self.order.clear();
        self.sh.clear();
        self.sh2.clear();
        for (k, &i) in &self.slot {
            let lo = Vec3::new((k[0] * CS - 1) as f32, (k[1] * CS - 1) as f32, (k[2] * CS - 1) as f32);
            let hi = lo + Vec3::splat(CS as f32 + 2.0);
            if in_planes(&pv, lo, hi) {
                self.order.push((((lo + hi) * 0.5 - eye).length_squared(), i));
            }
            if self.tier > 0 && in_planes(&pl, lo, hi) {
                self.sh.push(i);
            }
            if self.tier > 0 && in_planes(&pl2, lo, hi) {
                self.sh2.push(i);
            }
        }
        self.order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        self.vis.clear();
        self.vis.extend(self.order.iter().map(|o| o.1));

        // Mitspieler als Würfel (Körper + Kopf)
        self.insts.clear();
        for &(id, p, yaw) in &self.others {
            let col = [(id * 97 % 200 + 40) as u8, (id * 57 % 160 + 60) as u8, (id * 31 % 200 + 40) as u8, 0];
            let base = Vec3::from(p);
            for (h, s) in [(0.7, Vec3::new(0.6, 1.4, 0.35)), (1.62, Vec3::splat(0.42))] {
                let m = Mat4::from_scale_rotation_translation(s, glam::Quat::from_rotation_y(yaw), base + Vec3::Y * h);
                self.insts.push(Inst { m: [m.row(0).to_array(), m.row(1).to_array(), m.row(2).to_array()], col });
            }
        }
        self.rebuild_flora(eye, now);
        self.quads = self.gfx.render(&mut self.env, &self.gpu, &self.vis, [&self.sh, &self.sh2], &self.insts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landen_laufen_reinfallen() {
        welt_shared::geo::test_init();
        let mut t = Terrain { seed: 20_261_203, mods: HashMap::new() };
        let s = welt_shared::geo::get().start;
        let (x, z) = (s[0] + 0.5, s[2] + 0.5);
        let h = gen::height(t.seed, x, z);
        let (mut p, mut v, mut g) = (Vec3::new(x, h + 3.0, z), Vec3::ZERO, false);
        let dt = 1.0 / 60.0;
        for _ in 0..90 {
            walk(&t, &mut p, &mut v, &mut g, Vec3::ZERO, false, dt);
        }
        assert!(g && (p.y - h).abs() < 0.3, "gelandet bei {} statt {h}", p.y);
        let s = p;
        for _ in 0..180 {
            walk(&t, &mut p, &mut v, &mut g, Vec3::X * 4.5, false, dt);
            assert!(!t.solid(p + Vec3::Y * 0.1), "im Boden bei {p}");
        }
        assert!(p.x - s.x > 6.0, "kaum bewegt: {} m", p.x - s.x);
        // Loch unter den Füßen graben: der Spieler fällt hinein
        let c = p - Vec3::Y * 1.0;
        let k = vox::key_of(c.x as i32, c.y as i32, c.z as i32);
        let mut d = gen::chunk(t.seed, k);
        vox::sphere(&mut d, [k[0] * CS, k[1] * CS, k[2] * CS], c.to_array(), 2.0, false, 0);
        t.mods.insert(k, (Vec::new(), d));
        let y0 = p.y;
        for _ in 0..60 {
            walk(&t, &mut p, &mut v, &mut g, Vec3::ZERO, false, dt);
        }
        assert!(p.y < y0 - 0.8, "nicht gefallen: {} → {}", y0, p.y);
    }
}
