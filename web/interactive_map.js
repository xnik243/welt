// Karte (Taste M): dunkle Innsbruck-Karte aus assets/map_base.webp + map_labels.json (offline gebacken, tools/geo_pipeline/karte.py).
// Ein: Spiel `g` (where_am_i, teleport), Spiel-Canvas (Zeigersperre). Aus: Überlagerung mit Zoom (Rad), Verschieben (Ziehen),
// Namen ohne Überlappung je Zoomstufe, Spielerpfeil, Ortsliste; Rechtsklick oder Listeneintrag versetzt den Spieler dorthin.
// Tuning: ZOOM_*, Zoomschwellen in `drawLabels`. Leistung: geschlossen 0 ms (kein Zeichnen, nichts geladen); offen nur neu zeichnen,
// wenn sich etwas ändert, der Pfeil 4× je Sekunde.

import { regionAt } from './region_hud.js?v=__V__';

let labelsP = null;
/// Ortsnamen einmal laden (auch für die Regions-Anzeige).
export const labels = () => (labelsP ??= fetch('assets/map_labels.json?v=__V__').then((r) => r.json()));

const ZOOM_MIN = 0.12, ZOOM_MAX = 6; // Bildpunkte je Meter
const css = `
#karte { position: fixed; inset: 0; display: none; background: rgba(6, 8, 11, .92); z-index: 5; font: 13px/1.35 system-ui, sans-serif; color: #d9d6cf; }
#karte canvas { position: absolute; inset: 0; width: 100%; height: 100%; cursor: grab; }
#karte canvas.ziehen { cursor: grabbing; }
#karte aside { position: absolute; right: 12px; top: 12px; bottom: 12px; width: 220px; overflow: auto; padding: 10px 0; background: rgba(12, 14, 18, .82); border: 1px solid rgba(255, 255, 255, .08); border-radius: 8px; }
#karte aside h2 { margin: 4px 14px 6px; font-size: 11px; font-weight: 600; letter-spacing: .04em; color: #8f8b83; }
#karte aside button { display: block; width: 100%; padding: 5px 14px; border: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
#karte aside button:hover, #karte aside button:focus-visible { background: rgba(255, 255, 255, .07); outline: none; }
#karte .fuss { position: absolute; left: 12px; bottom: 10px; font-size: 12px; color: #8f8b83; }
#karte .ich { position: absolute; left: 12px; top: 10px; font-size: 13px; }
`;

export function createMap(g, gameCanvas) {
  const root = document.createElement('div');
  root.id = 'karte';
  root.innerHTML = `<style>${css}</style><canvas></canvas><div class="ich"></div><aside></aside>
    <div class="fuss">Mausrad zoomen · ziehen verschieben · Rechtsklick: dorthin reisen · M oder Esc schließen</div>`;
  document.body.append(root);
  const cv = root.querySelector('canvas'), ctx = cv.getContext('2d'), ich = root.querySelector('.ich'), list = root.querySelector('aside');
  let open = false, img = null, L = null, cx = 0, cz = 0, s = 0.5, dirty = true, lastArrow = 0, drag = null;
  let me = [0, 0, 0, 0, 0];

  const toScreen = (x, z) => [(x - cx) * s + cv.width / 2, (z - cz) * s + cv.height / 2];
  const toWorld = (px, py) => [(px - cv.width / 2) / s + cx, (py - cv.height / 2) / s + cz];
  // Zeigerort in Canvas-Bildpunkten
  const at = (e) => {
    const r = cv.getBoundingClientRect(), dpr = cv.width / r.width;
    return [(e.clientX - r.left) * dpr, (e.clientY - r.top) * dpr];
  };

  async function load() {
    L = await labels();
    img = new Image();
    img.src = 'assets/' + L.img + '?v=__V__';
    await img.decode();
    const groups = [
      ['Wahrzeichen', L.places.filter((p) => p.kind === 'wahrzeichen')],
      ['Brücken', L.places.filter((p) => p.kind === 'bruecke')],
      ['Stadtteile', L.districts.filter((d) => d.tier === 1)],
    ];
    list.innerHTML = '';
    for (const [title, items] of groups) {
      const h = document.createElement('h2');
      h.textContent = title;
      list.append(h);
      for (const it of items.sort((a, b) => a.name.localeCompare(b.name, 'de'))) {
        const b = document.createElement('button');
        b.textContent = it.name;
        b.onclick = () => travel(it.x, it.z + (it.kind === 'wahrzeichen' ? 18 : 0));
        list.append(b);
      }
    }
    dirty = true;
  }

  function travel(x, z) {
    if (g.teleport(x, z)) close();
  }

  function resize() {
    const dpr = Math.min(devicePixelRatio || 1, 2);
    cv.width = Math.round(innerWidth * dpr);
    cv.height = Math.round(innerHeight * dpr);
    dirty = true;
  }

  // Namen: Stadtteile, Straßen (entlang der Linie gedreht), Wahrzeichen; was sich überdeckt, fällt weg (wichtiges zuerst)
  function drawLabels() {
    const placed = [];
    const free = (x, y, w, h) => {
      const r = [x - w / 2 - 4, y - h / 2 - 3, x + w / 2 + 4, y + h / 2 + 3];
      if (r[2] < 0 || r[3] < 0 || r[0] > cv.width || r[1] > cv.height) return false;
      if (placed.some((p) => r[0] < p[2] && r[2] > p[0] && r[1] < p[3] && r[3] > p[1])) return false;
      placed.push(r);
      return true;
    };
    const dpr = cv.width / innerWidth;
    const text = (t, x, y, size, color, weight = 400, angle = 0, upper = false) => {
      ctx.font = `${weight} ${size * dpr}px system-ui, sans-serif`;
      const label = upper ? t.toUpperCase() : t;
      const w = ctx.measureText(label).width, h = size * dpr;
      const bw = Math.abs(Math.cos(angle)) * w + Math.abs(Math.sin(angle)) * h, bh = Math.abs(Math.sin(angle)) * w + Math.abs(Math.cos(angle)) * h;
      if (!free(x, y, bw, bh)) return;
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(angle);
      ctx.lineWidth = 3 * dpr;
      ctx.strokeStyle = 'rgba(8, 10, 13, .85)';
      ctx.fillStyle = color;
      ctx.strokeText(label, 0, 0);
      ctx.fillText(label, 0, 0);
      ctx.restore();
    };
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    for (const p of L.places.filter((p) => p.kind === 'wahrzeichen')) {
      const [x, y] = toScreen(p.x, p.z);
      ctx.fillStyle = '#c9a86a';
      ctx.fillRect(x - 3 * dpr, y - 3 * dpr, 6 * dpr, 6 * dpr);
      text(p.name, x, y - 12 * dpr, 12, '#e3cfa2', 600);
    }
    for (const d of L.districts) {
      if (d.tier === 2 && s < 0.35) continue;
      const [x, y] = toScreen(d.x, d.z);
      text(d.name, x, y, d.tier === 1 ? 14 : 11.5, d.tier === 1 ? '#e8e4dc' : '#b9b4aa', d.tier === 1 ? 600 : 500, 0, d.tier === 1);
    }
    for (const st of L.streets) {
      if (st.tier === 1 ? s < 0.45 : s < 1.1) continue;
      // längstes Stück der Linie trägt den Namen
      let best = 0, bi = 0;
      for (let i = 0; i + 1 < st.pts.length; i++) {
        const d = Math.hypot(st.pts[i + 1][0] - st.pts[i][0], st.pts[i + 1][1] - st.pts[i][1]);
        if (d > best) [best, bi] = [d, i];
      }
      if (best * s < 60 * dpr) continue;
      const [a, b] = [st.pts[bi], st.pts[bi + 1]];
      const [x, y] = toScreen((a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
      let ang = Math.atan2(b[1] - a[1], b[0] - a[0]);
      if (ang > Math.PI / 2) ang -= Math.PI;
      if (ang < -Math.PI / 2) ang += Math.PI;
      text(st.name, x, y, st.tier === 1 ? 12 : 11, st.tier === 1 ? '#d8cfbd' : '#a8a296', st.tier === 1 ? 500 : 400, ang);
    }
    if (s > 0.7) for (const p of L.places.filter((p) => p.kind === 'bruecke')) {
      const [x, y] = toScreen(p.x, p.z);
      text(p.name, x, y, 10.5, '#9fb3c4', 400);
    }
  }

  function draw() {
    dirty = false;
    ctx.clearRect(0, 0, cv.width, cv.height);
    if (!img) return;
    const [x0, y0] = toScreen(L.x0, L.z0);
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(img, x0, y0, L.size * s, L.size * s);
    drawLabels();
    // Spielerpfeil
    const dpr = cv.width / innerWidth;
    const [px, py] = toScreen(me[0], me[2]);
    ctx.save();
    ctx.translate(px, py);
    ctx.rotate(me[3]);
    ctx.beginPath();
    ctx.moveTo(0, -11 * dpr);
    ctx.lineTo(7 * dpr, 8 * dpr);
    ctx.lineTo(0, 4 * dpr);
    ctx.lineTo(-7 * dpr, 8 * dpr);
    ctx.closePath();
    ctx.fillStyle = '#f0a65a';
    ctx.strokeStyle = 'rgba(8, 10, 13, .9)';
    ctx.lineWidth = 2 * dpr;
    ctx.stroke();
    ctx.fill();
    ctx.restore();
  }

  function openMap() {
    open = true;
    root.style.display = 'block';
    if (document.pointerLockElement) document.exitPointerLock();
    resize();
    me = g.where_am_i();
    [cx, cz] = [me[0], me[2]];
    if (!L) load().catch((e) => console.error('Karte:', e));
    dirty = true;
  }

  function close() {
    open = false;
    root.style.display = 'none';
    // Zeigersperre zurück (kann scheitern, z. B. ohne Nutzergeste: dann reicht ein Klick ins Spiel)
    try { gameCanvas.requestPointerLock()?.catch?.(() => {}); } catch { /* ohne Sperre weiter */ }
  }

  cv.addEventListener('wheel', (e) => {
    e.preventDefault();
    const [px, py] = at(e);
    const [wx, wz] = toWorld(px, py);
    s = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, s * Math.exp(-e.deltaY * 0.0015)));
    // Punkt unter dem Zeiger bleibt stehen
    cx = wx - (px - cv.width / 2) / s;
    cz = wz - (py - cv.height / 2) / s;
    dirty = true;
  }, { passive: false });
  cv.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    drag = [e.clientX, e.clientY, cx, cz];
    cv.classList.add('ziehen');
  });
  addEventListener('mousemove', (e) => {
    if (!drag) return;
    const dpr = cv.width / innerWidth;
    cx = drag[2] - (e.clientX - drag[0]) * dpr / s;
    cz = drag[3] - (e.clientY - drag[1]) * dpr / s;
    dirty = true;
  });
  addEventListener('mouseup', () => {
    drag = null;
    cv.classList.remove('ziehen');
  });
  cv.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    travel(...toWorld(...at(e)));
  });
  addEventListener('resize', () => open && resize());

  return {
    get open() { return open; },
    toggle() { (open ? close : openMap)(); },
    close() { if (open) close(); },
    /// je Bild aufrufen: tut nichts, solange die Karte zu ist
    tick(now) {
      if (!open) return;
      if (now - lastArrow > 250) {
        lastArrow = now;
        me = g.where_am_i();
        const r = L ? regionAt(L, me[0], me[2]) : { district: '', street: '' };
        ich.textContent = [r.district, r.street, `${Math.round(me[4]).toLocaleString('de-AT')} m ü. A.`].filter(Boolean).join(' · ');
        dirty = true;
      }
      if (dirty) draw();
    },
  };
}
