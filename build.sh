#!/bin/sh
# Baut Server (release) und Browser-Teile (wasm) nach web/pkg. Start: target/release/welt-server(.exe), dann http://127.0.0.1:8095
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")"
cargo build --release -p welt-server
cargo build --release --target wasm32-unknown-unknown -p welt-client -p welt-worker
rm -rf web/pkg
for c in welt_client welt_worker; do
  wasm-bindgen --target web --no-typescript --out-dir web/pkg "target/wasm32-unknown-unknown/release/$c.wasm"
done
