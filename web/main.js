// Hauptthread: startet Spiel (wasm), Worker und Verbindung, leitet Eingaben weiter. ?stufe=0..3, ?messflug
import init, { start } from './pkg/welt_client.js?v=__V__';

const canvas = document.getElementById('c');
const mitte = document.getElementById('mitte');
const text = document.getElementById('text');
const info = document.getElementById('info');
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
  g = await start(canvas, tier, messflug);
} catch (e) {
  text.textContent = 'Grafik nicht verfügbar: ' + e;
  throw e;
}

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
    if (o !== over) info.textContent = over = o;
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
