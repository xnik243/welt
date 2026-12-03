//! Welt-Server: verteilt Seed und geänderte Chunks, gleicht Spieler ab, speichert Änderungen in SQLite.
pub mod game;
pub mod http;

use game::Game;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub db: String,
    pub web: String,
}

pub struct AppState {
    pub game: Mutex<Game>,
    pub cfg: Config,
    pub ver: String,
}
pub type App = Arc<AppState>;

/// Startet Dienst, Takt (20 Hz) und Speichern (alle 30 s).
pub async fn start(cfg: Config) -> Result<(App, SocketAddr), String> {
    welt_shared::geo::load_file(&format!("{}/assets/terrain.bin", cfg.web))?;
    let game = Game::open(&cfg.db).map_err(|e| format!("Datenbank: {e}"))?;
    let ver = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).to_string();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", cfg.port)).await.map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let app: App = Arc::new(AppState { game: Mutex::new(game), cfg, ver });
    let a = app.clone();
    tokio::spawn(async move {
        let mut t = tokio::time::interval(Duration::from_millis(50));
        t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        for n in 1u64.. {
            t.tick().await;
            let mut g = a.game.lock().unwrap();
            g.tick();
            if n % 600 == 0 {
                if let Err(e) = g.save() {
                    eprintln!("Speichern: {e}");
                }
            }
        }
    });
    let router = http::router(app.clone());
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    Ok((app, addr))
}
