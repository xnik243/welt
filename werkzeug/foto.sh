#!/bin/sh
# Ein Bild im kopflosen Chrome: werkzeug/foto.sh "<Adresszusatz>" ziel.jpg [Wartezeit ms]. Server muss laufen.
# Beispiel: werkzeug/foto.sh "ort=feuer&zeit=0.6" abnahme/phase2/nacht.jpg 20000
D="${TMPDIR:-/tmp}/welt-foto"; mkdir -p "$D"
"/c/Program Files/Google/Chrome/Application/chrome.exe" --headless=new --enable-unsafe-webgpu --enable-logging=stderr --v=0 --remote-debugging-port=9334 \
  --no-first-run --user-data-dir="$D" --window-size=1920,1080 "http://127.0.0.1:8095/?$1" 2> "$D/log.txt" &
C=$!
node "$(dirname "$0")/bild.mjs" 9334 "${3:-20000}" "$2"
kill $C 2>/dev/null; wait $C 2>/dev/null; sleep 2
grep -aE "CONSOLE.*(rror|Assets|panicked|Geodaten)|Uncaught" "$D/log.txt" | cut -c1-300 | head -8
