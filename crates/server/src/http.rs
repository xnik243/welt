//! HTTP und WebSocket: Dateien der Oberfläche und die Spielverbindung.
use crate::App;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use welt_shared::proto::{self, C2S, S2C};

const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

pub fn router(app: App) -> Router {
    Router::new()
        .route("/", get(|s: State<App>, q: RawQuery| page(s, Path(String::new()), q)))
        .route("/ws", get(ws))
        .route("/{*path}", get(page))
        .with_state(app)
}

/// WebSockets nur von der eigenen Seite.
fn same_origin(h: &HeaderMap) -> bool {
    let Some(o) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else { return true };
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    o.split_once("://").is_some_and(|(_, rest)| rest == host)
}

// ponytail: keine Konten; der Server lauscht nur auf 127.0.0.1. Anmeldung kommt, bevor Freunde mitspielen (Phase 6).
async fn ws(State(app): State<App>, h: HeaderMap, up: WebSocketUpgrade) -> Response {
    if !same_origin(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    up.max_message_size(1024).on_upgrade(move |sock| client(app, sock))
}

async fn client(app: App, sock: WebSocket) {
    let (mut sink, mut stream) = sock.split();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Bytes>(1024);
    let joined = app.game.lock().unwrap().join(tx);
    let Some(id) = joined else {
        let _ = sink.send(Message::Binary(Bytes::from(proto::enc(&S2C::Kick("Die Welt ist voll.".into()))))).await;
        return;
    };
    let writer = tokio::spawn(async move {
        while let Some(b) = rx.recv().await {
            if sink.send(Message::Binary(b)).await.is_err() {
                break;
            }
        }
        let _ = sink.close().await;
    });
    while let Some(Ok(msg)) = stream.next().await {
        match msg {
            Message::Binary(b) => {
                if let Some(m) = proto::dec::<C2S>(&b) {
                    app.game.lock().unwrap().handle(id, m);
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    app.game.lock().unwrap().leave(id);
    writer.abort();
}

async fn page(State(app): State<App>, Path(path): Path<String>, RawQuery(q): RawQuery) -> Response {
    let file = if path.is_empty() { "index.html" } else { path.as_str() };
    if file.contains("..") || file.starts_with('/') || !file.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-/".contains(&c)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let ext = file.rsplit('.').next().unwrap_or("");
    let ct = match ext {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "ktx2" => "image/ktx2",
        "glb" => "model/gltf-binary",
        "bin" => "application/octet-stream",
        "json" => "application/json",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let Ok(mut data) = tokio::fs::read(std::path::Path::new(&app.cfg.web).join(file)).await else { return StatusCode::NOT_FOUND.into_response() };
    if matches!(ext, "html" | "js") && !file.starts_with("pkg/") {
        data = String::from_utf8_lossy(&data).replace("__V__", &app.ver).into_bytes();
    }
    let cache = if q.is_some_and(|q| q.contains("v=")) { "public, max-age=31536000, immutable" } else { "no-cache" };
    let mut res = (StatusCode::OK, data).into_response();
    let hm = res.headers_mut();
    hm.insert(header::CONTENT_TYPE, HeaderValue::from_static(ct));
    hm.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    hm.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    hm.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    if ext == "html" {
        hm.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP));
    }
    res
}
