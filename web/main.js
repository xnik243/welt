// Hauptthread: startet Spiel (wasm), Worker und Verbindung, lädt Modelle/Texturen, leitet Eingaben weiter.
// ?stufe=0..3, ?messflug, ?look=a (stilisiert statt Texturen), ?zeit=0..1 (Tagesphase), ?ort=feuer|fluss|wald|ruine|kreis|x,z,Höhe,Ziel-x,Ziel-z (Luftbild)
import init, { start, geo_init } from './pkg/welt_client.js?v=__V__';
import { createMap } from './interactive_map.js?v=__V__';
import { createRegionHud } from './region_hud.js?v=__V__';

const canvas = document.getElementById('c');
const mitte = document.getElementById('mitte');
const text = document.getElementById('text');
const info = document.getElementById('info');
const QUELLEN = '\n\nHöhendaten: Datenquelle: Land Tirol – data.tirol.gv.at (CC BY 4.0)\nKartendaten: © OpenStreetMap contributors, ODbL (openstreetmap.org/copyright)';
const q = new URLSearchParams(location.search);
const messflug = q.has('messflug');
const tier = Math.max(0, Math.min(3, parseInt(q.get('stufe') ?? '2', 10) || 0));

const size = () => {
  const dpr = Math.min(devicePixelRatio || 1, 1.5);
  return [Math.round(innerWidth * dpr), Math.round(innerHeight * dpr)];
};
[canvas.width, canvas.height] = size();

await init();
let g;
try {
  // echtes Gelände (offline gebacken, nie live abgefragt); die Worker holen dieselbe Datei aus dem Browser-Cache
  geo_init(new Uint8Array(await (await fetch('assets/terrain.bin?v=__V__')).arrayBuffer()));
  const zeit = q.has('zeit') ? parseFloat(q.get('zeit')) : -1;
  g = await start(canvas, tier, messflug, q.get('look') === 'a' ? 1 : 0, zeit, q.get('ort') ?? '');
} catch (e) {
  text.textContent = 'Grafik nicht verfügbar: ' + e;
  throw e;
}

const karte = createMap(g, canvas);
const hud = createRegionHud(g);

// Modelle und Texturen im Hintergrund: Streifen-Bilder einmal dekodieren, je Lage und Mip-Stufe verkleinert hochladen
const opts = { premultiplyAlpha: 'none', colorSpaceConversion: 'none' };
async function lagen(url, kind, first, n, total, size) {
  const img = await createImageBitmap(await (await fetch(url)).blob(), opts);
  for (let l = 0; l < n; l++) {
    for (let m = 0, s = size; s >= 1; m++, s >>= 1) {
      const b = await createImageBitmap(img, 0, l * size, size, size, { ...opts, resizeWidth: s, resizeHeight: s, resizeQuality: 'high' });
      g.tex(kind, total, size, first + l, m, b);
      b.close();
    }
  }
  img.close();
}
if (q.get('ohne') !== 'pflanzen') (async () => {
  const [layers, nJpg, size] = g.models(new Uint8Array(await (await fetch('assets/modelle.bin?v=__V__')).arrayBuffer()));
  await Promise.all([
    lagen('assets/boden_farbe.jpg?v=__V__', 0, 0, 6, 6, 1024),
    lagen('assets/boden_norm.jpg?v=__V__', 1, 0, 6, 6, 1024),
    lagen('assets/pflanzen_a.jpg?v=__V__', 2, 0, nJpg, layers, size),
    lagen('assets/pflanzen_b.png?v=__V__', 2, nJpg, layers - nJpg, layers, size),
  ]);
})().catch((e) => console.error('Assets:', e));

// Worker: Meshing abseits des Hauptthreads; jeder meldet sich mit 'bereit'
// (gleich den nächsten Auftrag geben, nicht aufs nächste Bild warten)
const idle = [];
const give = (w) => {
  const job = g.next_job(performance.now());
  if (job) w.postMessage(job.buffer, [job.buffer]);
  else idle.push(w);
};
const nw = Math.max(2, Math.min(6, (navigator.hardwareConcurrency || 4) - 2));
for (let i = 0; i < nw; i++) {
  const w = new Worker('worker.js?v=__V__', { type: 'module' });
  w.onmessage = (e) => {
    if (e.data !== 'bereit') g.job_done(new Uint8Array(e.data), performance.now());
    give(w);
  };
}

let closed = '';
const ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/ws`);
ws.binaryType = 'arraybuffer';
ws.onmessage = (e) => g.net(new Uint8Array(e.data));
ws.onclose = () => { closed = 'Verbindung getrennt – neu laden (F5).'; };

// Eingaben
const locked = () => document.pointerLockElement === canvas;
canvas.addEventListener('click', () => { if (!messflug && !locked()) canvas.requestPointerLock(); });
document.addEventListener('pointerlockchange', () => { if (!locked()) g.clear_input(); });
addEventListener('keydown', (e) => {
  if (e.code === 'F3') {
    e.preventDefault();
    info.style.display = info.style.display === 'block' ? 'none' : 'block';
    return;
  }
  if (!messflug && (e.code === 'KeyM' || (e.code === 'Escape' && karte.open))) {
    e.preventDefault();
    if (e.code === 'KeyM') karte.toggle(); else karte.close();
    return;
  }
  if (!locked()) return;
  e.preventDefault();
  g.key(e.code, true);
});
addEventListener('keyup', (e) => g.key(e.code, false));
addEventListener('mousemove', (e) => { if (locked()) g.mouse_move(e.movementX, e.movementY); });
canvas.addEventListener('mousedown', (e) => { if (locked()) g.mouse_btn(e.button, true); });
addEventListener('mouseup', (e) => g.mouse_btn(e.button, false));
canvas.addEventListener('contextmenu', (e) => e.preventDefault());
addEventListener('resize', () => {
  const [w, h] = size();
  canvas.width = w;
  canvas.height = h;
  g.resize(w, h);
});

let cpu = 0, shown = null, over = '', done = false;
function frame(now) {
  const t0 = performance.now();
  g.frame(now, cpu);
  for (let n = idle.length; n > 0; n--) give(idle.shift());
  karte.tick(now);
  if (!messflug) hud.tick(now);
  for (let m; (m = g.take_out());) if (ws.readyState === 1) ws.send(m);
  cpu = performance.now() - t0;

  let s = closed || g.status();
  if (messflug && !done) {
    const r = g.bench_result();
    if (r) {
      done = true;
      console.log(r);
      info.style.display = 'block';
    }
  }
  if (done) s = g.bench_result();
  if (s !== shown) {
    shown = s;
    text.textContent = s;
    mitte.style.display = s ? '' : 'none';
  }
  if (info.style.display === 'block') {
    const o = g.overlay();
    if (o !== over) info.textContent = (over = o) + QUELLEN;
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
