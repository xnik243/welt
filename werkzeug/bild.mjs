// node werkzeug/bild.mjs <port> <wartezeit ms> <ziel.jpg>  (CLIP=x,y,b,h für einen Ausschnitt); Chrome vorher mit --remote-debugging-port starten, siehe messflug.sh
import { writeFileSync } from 'node:fs';
const [port, wait, out] = process.argv.slice(2);
await new Promise(r => setTimeout(r, 2000));
const page = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find(t => t.type === 'page');
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise(r => ws.onopen = r);
let id = 0; const pend = new Map();
ws.onmessage = e => { const m = JSON.parse(e.data); pend.get(m.id)?.(m.result); };
const call = (method, params = {}) => new Promise(r => { pend.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
await new Promise(r => setTimeout(r, +wait));
const clip = process.env.CLIP ? (([x, y, width, height]) => ({ x, y, width, height, scale: 0.5 }))(process.env.CLIP.split(',').map(Number)) : undefined;
const { data } = await call('Page.captureScreenshot', { format: 'jpeg', quality: 80, clip });
writeFileSync(out, Buffer.from(data, 'base64'));
const { result } = await call('Runtime.evaluate', { expression: "document.getElementById('text').textContent" });
console.log('Status:', JSON.stringify(result.value));
process.exit(0);
