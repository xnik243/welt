//! Spielzustand: geänderte Chunks (alles andere rechnet jeder aus dem Seed), Spieler, Speichern.
use axum::body::Bytes;
use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::Sender;
use welt_shared::gen;
use welt_shared::proto::{self, C2S, S2C};
use welt_shared::vox::{self, mat, Key, Vox, CS, WX, WY};

pub const MAX_PLAYERS: usize = 10;
const SEED: u32 = 20_261_203;
/// Geänderte Chunks je Spieler und Takt nach dem Verbinden (nächste zuerst).
const SEND_PER_TICK: usize = 8;

pub struct Player {
    tx: Sender<Bytes>,
    p: [f32; 3],
    yaw: f32,
    /// Noch zu schickende geänderte Chunks, nächster zuletzt.
    queue: Vec<Key>,
    last_edit: Instant,
}

pub struct Game {
    db: Connection,
    pub seed: u32,
    pub spawn: [f32; 3],
    // ponytail: alle geänderten Chunks roh im Speicher (64 KB je Chunk); bei vielen Tausend als RLE halten
    mods: HashMap<Key, Vec<Vox>>,
    dirty: HashSet<Key>,
    players: HashMap<u32, Player>,
    next: u32,
}

fn send(tx: &Sender<Bytes>, m: &S2C) {
    let _ = tx.try_send(Bytes::from(proto::enc(m)));
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

fn center(k: Key) -> [f32; 3] {
    [(k[0] * CS + CS / 2) as f32, (k[1] * CS + CS / 2) as f32, (k[2] * CS + CS / 2) as f32]
}

/// Startort: flache Wiese im inneren Kartendrittel, von der aus möglichst hohe Berge in 350–700 m zu sehen sind.
fn find_spawn(seed: u32) -> [f32; 3] {
    let c = (WX * CS / 2) as f32;
    let mut best = (f32::MAX, [c, 0.0, c]);
    for i in -16..=16 {
        for j in -16..=16 {
            let (x, z) = (c + i as f32 * 64.0, c + j as f32 * 64.0);
            let h = gen::height(seed, x, z);
            let slope = (gen::height(seed, x + 2.0, z) - h).abs() + (gen::height(seed, x, z + 2.0) - h).abs();
            let view = (0..16).map(|a| (a as f32 * 0.3927, 350.0 + (a % 2) as f32 * 350.0)).map(|(w, r)| gen::height(seed, x + r * w.cos(), z + r * w.sin())).fold(h, f32::max) - h;
            let score = slope * 20.0 + (h - 60.0).abs() * 0.3 + ((i * i + j * j) as f32).sqrt() * 0.5 - view.min(150.0) * 0.5;
            if score < best.0 {
                best = (score, [x + 0.5, h + 1.0, z + 0.5]);
            }
        }
    }
    best.1
}

impl Game {
    pub fn open(path: &str) -> rusqlite::Result<Game> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "pragma journal_mode = wal;
             create table if not exists meta(k text primary key, v integer not null);
             create table if not exists chunks(x integer, y integer, z integer, data blob not null, primary key(x, y, z)) without rowid;",
        )?;
        let seed = match db.query_row("select v from meta where k = 'seed'", [], |r| r.get::<_, i64>(0)) {
            Ok(s) => s as u32,
            Err(_) => {
                db.execute("insert into meta values ('seed', ?)", [SEED as i64])?;
                SEED
            }
        };
        let mut mods = HashMap::new();
        {
            let mut st = db.prepare("select x, y, z, data from chunks")?;
            let rows = st.query_map([], |r| Ok(([r.get(0)?, r.get(1)?, r.get(2)?], r.get::<_, Vec<u8>>(3)?)))?;
            for row in rows {
                let (k, b): (Key, Vec<u8>) = row?;
                match vox::unrle(&b) {
                    Some(v) => drop(mods.insert(k, v)),
                    None => eprintln!("Chunk {k:?} unlesbar, übersprungen"),
                }
            }
        }
        Ok(Game { db, seed, spawn: find_spawn(seed), mods, dirty: HashSet::new(), players: HashMap::new(), next: 0 })
    }

    /// Neuer Spieler; None, wenn die Welt voll ist.
    pub fn join(&mut self, tx: Sender<Bytes>) -> Option<u32> {
        if self.players.len() >= MAX_PLAYERS {
            return None;
        }
        self.next += 1;
        let id = self.next;
        let mut queue: Vec<Key> = self.mods.keys().copied().collect();
        // jeder Spieler im eigenen Abstand um den Startort, nicht ineinander
        let a = id as f32 * 2.4;
        let (x, z) = (self.spawn[0] + 3.0 * a.cos(), self.spawn[2] + 3.0 * a.sin());
        let s = [x, gen::height(self.seed, x, z) + 1.0, z];
        queue.sort_by(|a, b| d2(center(*b), s).total_cmp(&d2(center(*a), s)));
        send(&tx, &S2C::Hello { id, seed: self.seed, spawn: s, mods: self.mods.keys().copied().collect() });
        self.players.insert(id, Player { tx, p: s, yaw: 0.0, queue, last_edit: Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now) });
        Some(id)
    }

    pub fn leave(&mut self, id: u32) {
        self.players.remove(&id);
    }

    pub fn handle(&mut self, id: u32, m: C2S) {
        let Some(pl) = self.players.get_mut(&id) else { return };
        match m {
            C2S::Pos { p, yaw } => {
                if p.iter().all(|v| v.is_finite()) && yaw.is_finite() {
                    let lim = [(WX * CS) as f32, (WY * CS) as f32, (WX * CS) as f32];
                    pl.p = [p[0].clamp(0.0, lim[0]), p[1].clamp(-16.0, lim[1] + 64.0), p[2].clamp(0.0, lim[2])];
                    pl.yaw = yaw;
                }
            }
            C2S::Edit { p, r, add } => {
                // Reichweite und Takt grob begrenzen; Werkzeug-Größe fest im Rahmen
                if !p.iter().all(|v| v.is_finite()) || !(0.5..=3.0).contains(&r) || d2(p, pl.p) > 12.0 * 12.0 || pl.last_edit.elapsed() < Duration::from_millis(60) {
                    return;
                }
                pl.last_edit = Instant::now();
                self.edit(p, r, add);
            }
        }
    }

    fn edit(&mut self, c: [f32; 3], r: f32, add: bool) {
        let lo = |a: usize| ((c[a] - r - 2.0).floor() as i32).div_euclid(CS);
        let hi = |a: usize| ((c[a] + r + 2.0).ceil() as i32).div_euclid(CS);
        for ky in lo(1)..=hi(1) {
            for kz in lo(2)..=hi(2) {
                for kx in lo(0)..=hi(0) {
                    let k = [kx, ky, kz];
                    if !vox::in_world(k) {
                        continue;
                    }
                    let fresh = !self.mods.contains_key(&k);
                    let seed = self.seed;
                    let data = self.mods.entry(k).or_insert_with(|| gen::chunk(seed, k));
                    if vox::sphere(data, [kx * CS, ky * CS, kz * CS], c, r, add, mat::DIRT) {
                        self.dirty.insert(k);
                        let msg = Bytes::from(proto::enc(&S2C::Chunk { k, rle: vox::rle(data) }));
                        for p in self.players.values() {
                            let _ = p.tx.try_send(msg.clone());
                        }
                    } else if fresh {
                        self.mods.remove(&k);
                    }
                }
            }
        }
    }

    /// 20 Hz: Spielerorte verteilen, ausstehende Chunks nachschicken.
    pub fn tick(&mut self) {
        let list: Vec<(u32, [f32; 3], f32)> = self.players.iter().map(|(&id, p)| (id, p.p, p.yaw)).collect();
        for (&id, p) in self.players.iter_mut() {
            for _ in 0..SEND_PER_TICK {
                let Some(k) = p.queue.pop() else { break };
                if let Some(d) = self.mods.get(&k) {
                    send(&p.tx, &S2C::Chunk { k, rle: vox::rle(d) });
                }
            }
            if list.len() > 1 {
                send(&p.tx, &S2C::Players(list.iter().filter(|e| e.0 != id).copied().collect()));
            }
        }
    }

    /// Geänderte Chunks schreiben; Rückgabe: Anzahl.
    // ponytail: schreibt unter der Spiel-Sperre; bei Hunderten Chunks je Lauf in einen eigenen Thread verlagern
    pub fn save(&mut self) -> rusqlite::Result<usize> {
        if self.dirty.is_empty() {
            return Ok(0);
        }
        let tx = self.db.transaction()?;
        {
            let mut st = tx.prepare_cached("insert or replace into chunks values (?, ?, ?, ?)")?;
            for k in &self.dirty {
                if let Some(d) = self.mods.get(k) {
                    st.execute(params![k[0], k[1], k[2], vox::rle(d)])?;
                }
            }
        }
        tx.commit()?;
        let n = self.dirty.len();
        self.dirty.clear();
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graben_verteilen_speichern_laden() {
        let path = std::env::temp_dir().join(format!("welt-test-{}.db", std::process::id()));
        let path = path.to_str().unwrap();
        let mut g = Game::open(path).unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::channel(64);
        let id = g.join(tx).unwrap();
        let hello: S2C = proto::dec(&rx.try_recv().unwrap()).unwrap();
        assert!(matches!(hello, S2C::Hello { mods, .. } if mods.is_empty()));
        let s = g.spawn;
        g.handle(id, C2S::Edit { p: [s[0], s[1] - 1.0, s[2]], r: 2.0, add: false });
        let S2C::Chunk { rle, .. } = proto::dec(&rx.try_recv().unwrap()).unwrap() else { panic!("kein Chunk") };
        assert!(vox::unrle(&rle).is_some());
        // zu weit weg: nichts
        g.handle(id, C2S::Edit { p: [s[0] + 50.0, s[1], s[2]], r: 2.0, add: false });
        let n = g.save().unwrap();
        assert!(n >= 1);
        drop(g);
        let g = Game::open(path).unwrap();
        assert_eq!(g.mods.len(), n);
        drop(g);
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{path}{ext}"));
        }
    }
}

