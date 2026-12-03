use welt_server::{start, Config};

#[tokio::main]
async fn main() {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    let cfg = Config { port: env("WELT_PORT", "8095").parse().unwrap_or(8095), db: env("WELT_DB", "welt.db"), web: env("WELT_WEB", "web") };
    let (app, addr) = match start(cfg).await {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Start fehlgeschlagen: {e}");
            std::process::exit(1);
        }
    };
    println!("Welt läuft auf http://{addr}");
    #[cfg(unix)]
    let term = async { tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("Signal").recv().await };
    #[cfg(not(unix))]
    let term = std::future::pending::<Option<()>>();
    tokio::select! { _ = term => {}, _ = tokio::signal::ctrl_c() => {} }
    let saved = app.game.lock().unwrap().save();
    match saved {
        Ok(n) => println!("Beendet, {n} Chunks gesichert."),
        Err(e) => eprintln!("Sichern beim Beenden: {e}"),
    }
}
