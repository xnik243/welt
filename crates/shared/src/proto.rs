//! Nachrichten zwischen Browser und Server (bincode).
use crate::vox::Key;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum C2S {
    /// Ort der Füße und Blickrichtung.
    Pos { p: [f32; 3], yaw: f32 },
    /// Kugel-Werkzeug: graben oder aufschütten.
    Edit { p: [f32; 3], r: f32, add: bool },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum S2C {
    /// Nach dem Verbinden: eigene Nummer, Seed, Startort, alle geänderten Chunks (Daten folgen nach Nähe) und die Gelände-Prüfsumme (gen::fingerprint).
    Hello { id: u32, seed: u32, spawn: [f32; 3], mods: Vec<Key>, geo: u64 },
    /// Daten eines geänderten Chunks (vox::rle).
    Chunk { k: Key, rle: Vec<u8> },
    /// Alle anderen Spieler: Nummer, Füße, Blickrichtung.
    Players(Vec<(u32, [f32; 3], f32)>),
    Kick(String),
}

pub fn enc<T: Serialize>(m: &T) -> Vec<u8> {
    bincode::serialize(m).unwrap_or_default()
}

pub fn dec<'a, T: Deserialize<'a>>(b: &'a [u8]) -> Option<T> {
    bincode::deserialize(b).ok()
}
