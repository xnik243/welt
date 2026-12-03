#!/bin/sh
# Server stoppen, alles bauen, Server im Hintergrund starten (Log: /tmp/welt-server.log)
cd "$(dirname "$0")/.."
taskkill //F //IM welt-server.exe >/dev/null 2>&1
./build.sh 2>&1 | grep -E "^(error|warning)|-->" | head -20
(nohup target/release/welt-server.exe > /tmp/welt-server.log 2>&1 &)
sleep 2
