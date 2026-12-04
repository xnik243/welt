// Regions-Anzeige: beim Betreten eines Stadtteils oder einer neuen Straße erscheint oben mittig kurz „ALTSTADT · Maria-Theresien-Straße · 575 m“.
// Ein: Spiel `g` (where_am_i), Ortsnamen (map_labels.json über interactive_map.labels). Aus: ein Textfeld, das ein- und ausblendet.
// Tuning: STREET_M (wie nah eine Straße sein muss), SHOW_MS, CHECK_MS. Leistung: Prüfung alle CHECK_MS (~9 000 Strecken, < 0,2 ms), sonst nichts.
import { labels } from './interactive_map.js?v=__V__';

const STREET_M = 22, SHOW_MS = 4200, CHECK_MS = 500;

/// Nächster Stadtteil und (falls nah genug) nächste Straße an (x, z).
export function regionAt(L, x, z) {
  let d = null, dd = Infinity;
  for (const p of L.districts) {
    const e = Math.hypot(p.x - x, p.z - z) * (p.tier === 1 ? 1 : 1.25);
    if (e < dd) [d, dd] = [p, e];
  }
  let st = null, sd = STREET_M;
  for (const s of L.streets) {
    for (let i = 0; i + 1 < s.pts.length; i++) {
      const [a, b] = [s.pts[i], s.pts[i + 1]];
      const vx = b[0] - a[0], vz = b[1] - a[1], l2 = vx * vx + vz * vz || 1;
      const t = Math.max(0, Math.min(1, ((x - a[0]) * vx + (z - a[1]) * vz) / l2));
      const e = Math.hypot(x - a[0] - vx * t, z - a[1] - vz * t);
      if (e < sd) [st, sd] = [s.name, e];
    }
  }
  return { district: d && dd < 1800 ? d.name : '', street: st ?? '' };
}

export function createRegionHud(g) {
  const el = document.createElement('div');
  el.style.cssText = 'position:fixed;left:50%;top:9vh;transform:translateX(-50%);pointer-events:none;font:600 15px/1.3 system-ui,sans-serif;'
    + 'letter-spacing:.06em;color:#e6e1d6;text-shadow:0 1px 3px #000,0 0 12px rgba(0,0,0,.7);opacity:0;transition:opacity .9s ease;white-space:nowrap';
  document.body.append(el);
  let L = null, last = 0, key = '', hideAt = 0;
  labels().then((l) => (L = l)).catch((e) => console.error('Ortsnamen:', e));
  return {
    tick(now) {
      if (hideAt && now > hideAt) {
        el.style.opacity = '0';
        hideAt = 0;
      }
      if (!L || now - last < CHECK_MS) return;
      last = now;
      const me = g.where_am_i();
      const r = regionAt(L, me[0], me[2]);
      const k = r.district + '|' + r.street;
      if (k === key) return;
      key = k;
      el.textContent = [r.district.toUpperCase(), r.street, `${Math.round(me[4]).toLocaleString('de-AT')} m`].filter(Boolean).join(' · ');
      el.style.opacity = '1';
      hideAt = now + SHOW_MS;
    },
  };
}
