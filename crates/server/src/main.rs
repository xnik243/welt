use campus_server::{start, Config};

#[tokio::main]
async fn main() {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    // CAMPUS_LH "lokal": keine Lernhelfer-Anmeldung, Name aus Cookie `lh` (siehe http::auth).
    let cfg = Config { port: env("CAMPUS_PORT", "8095").parse().unwrap_or(8095), db: env("CAMPUS_DB", "welt.db"), web: env("CAMPUS_WEB", "web"), lh: env("CAMPUS_LH", "lokal") };
    let (app, addr) = match start(cfg).await {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Start fehlgeschlagen: {e}");
            std::process::exit(1);
        }
    };
    println!("Campus läuft auf {addr}");
    #[cfg(unix)]
    let term = async { tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("Signal").recv().await };
    #[cfg(not(unix))]
    let term = std::future::pending::<Option<()>>();
    tokio::select! { _ = term => {}, _ = tokio::signal::ctrl_c() => {} }
    let saved = app.game.lock().unwrap().save();
    match saved {
        Ok(n) => println!("Beendet, {n} Stücke gesichert."),
        Err(e) => eprintln!("Sichern beim Beenden: {}", e.1),
    }
}
