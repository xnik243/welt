#!/bin/sh
# Messflug im kopflosen Chrome (läuft auch, wenn kein Fenster sichtbar ist). Server muss laufen. Aufruf: werkzeug/messflug.sh [stufe]
# Bild statt Messung: Chrome mit --remote-debugging-port=9333 "http://127.0.0.1:8095/" starten, dann node werkzeug/bild.mjs 9333 15000 ziel.jpg
D="${TMPDIR:-/tmp}/welt-chrome"; mkdir -p "$D"
timeout 120 "/c/Program Files/Google/Chrome/Application/chrome.exe" --headless=new --enable-unsafe-webgpu --enable-logging=stderr --v=0 \
  --no-first-run --user-data-dir="$D" --window-size=1920,1080 "http://127.0.0.1:8095/?messflug&stufe=${1:-2}" 2> "$D/log.txt"
grep -aoE '"Messflug[^"]*"' "$D/log.txt" || echo "kein Ergebnis, siehe $D/log.txt"
