// Szene: Gelände (Surface Nets, Farbe je Material, Detail aus Rauschen), Himmel, Würfel-Instanzen, Wetter, Schattenkarte.

struct TO {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec3<f32>,
  @location(1) n: vec3<f32>,
  @location(2) col: vec4<f32>, // rgb Albedo linear, a Rauheit
};

// Gegenstück zu welt_shared::mesh::oct
fn oct_dec(e: u32) -> vec3<f32> {
  let f = vec2<f32>(f32(e & 255u), f32((e >> 8u) & 255u)) / 255.0 * 2.0 - 1.0;
  var n = vec3<f32>(f.x, 1.0 - abs(f.x) - abs(f.y), f.y);
  if n.y < 0.0 {
    n.x = (1.0 - abs(f.y)) * select(-1.0, 1.0, f.x >= 0.0);
    n.z = (1.0 - abs(f.x)) * select(-1.0, 1.0, f.y >= 0.0);
  }
  return normalize(n);
}

// Eckpunkt (welt_shared::mesh): p0 = x | y << 16, p1 = z | Normale << 16, in 1/1024 m ab Chunk-Ecke − 1
fn tpos(p0: u32, p1: u32, org: vec3<f32>) -> vec3<f32> {
  return org - 1.0 + vec3<f32>(f32(p0 & 0xFFFFu), f32(p0 >> 16u), f32(p1 & 0xFFFFu)) / 1024.0;
}

@vertex
fn vs_t(@location(0) p0: u32, @location(1) p1: u32, @location(2) m: u32, @location(3) org: vec3<f32>) -> TO {
  // Materialien (welt_shared::vox::mat): Luft, Gras, Erde, Fels, Sand, Schnee; sRGB + Rauheit
  var pal = array<vec4<f32>, 6>(
    vec4<f32>(0.45, 0.33, 0.22, 0.9), vec4<f32>(0.34, 0.52, 0.20, 0.85), vec4<f32>(0.45, 0.33, 0.22, 0.9),
    vec4<f32>(0.46, 0.45, 0.43, 0.7), vec4<f32>(0.80, 0.72, 0.52, 0.9), vec4<f32>(0.92, 0.94, 0.98, 0.45));
  let c = pal[min(m, 5u)];
  let p = tpos(p0, p1, org);
  var o: TO;
  o.pos = g.vp * vec4<f32>(p, 1.0);
  o.wp = p;
  o.n = oct_dec(p1 >> 16u);
  o.col = vec4<f32>(to_lin(c.rgb), c.a);
  return o;
}

@vertex
fn vs_t_shadow(@location(0) p0: u32, @location(1) p1: u32, @location(2) m: u32, @location(3) org: vec3<f32>) -> @builtin(position) vec4<f32> {
  return g.lvp * vec4<f32>(tpos(p0, p1, org), 1.0);
}

@fragment
fn fs_t(i: TO) -> @location(0) vec4<f32> {
  let ng = normalize(i.n);
  // ponytail: Farbe + zwei Rausch-Oktaven; Triplanar-Texturen (ambientCG) kommen in Phase 2
  let d = noise3(i.wp * 0.31) * 0.6 + noise3(i.wp * 1.7) * 0.4;
  let alb = i.col.rgb * (0.78 + 0.42 * d);
  let c = light_surface(alb, ng, ng, i.wp, 1.0, i.col.a, 0.0, 1.0);
  return vec4<f32>(out_scene(fog_mix(c, i.wp)), 1.0);
}

@fragment
fn fs_none() {}

struct SO { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> };

@vertex
fn vss(@builtin(vertex_index) k: u32) -> SO {
  let p = vec2<f32>(f32((k << 1u) & 2u), f32(k & 2u)) * 2.0 - 1.0;
  var o: SO;
  o.pos = vec4<f32>(p, 1.0, 1.0);
  o.ndc = p;
  return o;
}

@fragment
fn fss(i: SO) -> @location(0) vec4<f32> {
  let w = g.ivp * vec4<f32>(i.ndc, 1.0, 1.0);
  let d = normalize(w.xyz / w.w - g.cam.xyz);
  return vec4<f32>(out_scene(sky(d, true)), 1.0);
}

// ---------- Würfel-Instanzen (Figuren, Cosmetics, Begleiter, Partikel, Wolken) ----------

struct IO {
  @builtin(position) pos: vec4<f32>,
  @location(0) n: vec3<f32>,
  @location(1) col: vec4<f32>,
  @location(2) wp: vec3<f32>,
  @location(3) lp: vec3<f32>,
  @location(4) ln: vec3<f32>,
};

// Pixel-Riss beim Abbauen: gezackte Strahlen aus der Mitte, je Stufe länger (16×16-Raster der Blockseite)
fn crack(px: vec2<f32>, stage: f32) -> bool {
  let q = px - vec2<f32>(7.5, 7.5);
  let r = length(q);
  let reach = stage * 1.25;
  if r > reach { return false; }
  let a = atan2(q.y, q.x);
  for (var k = 0; k < 6; k = k + 1) {
    let fk = f32(k);
    let base = fk * 1.0472 + (h2(vec2<f32>(fk, 3.0)) - 0.5) * 0.8;
    let wob = (h2(vec2<f32>(fk, floor(r / 2.5))) - 0.5) * 0.7;
    var d = a - base - wob;
    d = d - 6.2832 * round(d / 6.2832);
    if abs(d) * max(r, 1.0) < 0.75 && r < reach * (0.55 + 0.45 * h2(vec2<f32>(fk, 9.0))) { return true; }
  }
  return false;
}

@vertex
fn vsi(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) m0: vec4<f32>, @location(3) m1: vec4<f32>, @location(4) m2: vec4<f32>, @location(5) col: vec4<f32>) -> IO {
  let q = vec4<f32>(p, 1.0);
  let w = vec3<f32>(dot(m0, q), dot(m1, q), dot(m2, q));
  var o: IO;
  o.pos = g.vp * vec4<f32>(w, 1.0);
  o.n = vec3<f32>(dot(m0.xyz, n), dot(m1.xyz, n), dot(m2.xyz, n));
  o.col = col;
  o.wp = w;
  o.lp = p;
  o.ln = n;
  return o;
}

// Schattenwurf der Instanzen; Riss- und Rahmen-Würfel werfen keinen (hinter die ferne Ebene geschoben)
@vertex
fn vsi_shadow(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) m0: vec4<f32>, @location(3) m1: vec4<f32>, @location(4) m2: vec4<f32>, @location(5) col: vec4<f32>) -> @builtin(position) vec4<f32> {
  let k = u32(col.w * 255.0 + 0.5);
  if k >= 1u && k <= 9u { return vec4<f32>(0.0, 0.0, 2.0, 1.0); }
  let q = vec4<f32>(p, 1.0);
  return g.lvp * vec4<f32>(dot(m0, q), dot(m1, q), dot(m2, q), 1.0);
}

@fragment
fn fsi(i: IO) -> @location(0) vec4<f32> {
  let fw = fwidth(i.lp);
  let k = u32(i.col.w * 255.0 + 0.5);
  if k >= 1u && k <= 9u {
    let an = abs(i.ln);
    var uv = i.lp.xy;
    var du = fw.xy;
    if an.x > 0.5 { uv = i.lp.zy; du = fw.zy; } else if an.y > 0.5 { uv = i.lp.xz; du = fw.xz; }
    if k == 9u {
      // Drahtrahmen: nur die Kanten, gut 1,5 Pixel breit
      let e = vec2<f32>(0.5, 0.5) - abs(uv);
      let wd = max(du * 1.6, vec2<f32>(0.006, 0.006));
      if e.x > wd.x && e.y > wd.y { discard; }
      return vec4<f32>(out_scene(vec3<f32>(0.0)), 1.0);
    }
    if !crack(floor((uv + vec2<f32>(0.5, 0.5)) * 16.0), f32(k)) { discard; }
    return vec4<f32>(out_scene(vec3<f32>(0.004)), 1.0);
  }
  let nn = normalize(i.n);
  let alb = to_lin(i.col.xyz);
  var c = light_surface(alb, nn, nn, i.wp, 1.0, 0.8, 0.0, 1.0);
  if i.col.w > 0.5 { c = c * 0.4 + alb * 1.4; }
  return vec4<f32>(out_scene(fog_mix(c, i.wp)), 1.0);
}

// ---------- Wetter-Partikel: ohne Vertex-Puffer, alles aus Ecke (vertex_index) + Instanz + Hash ----------

struct WO {
  @builtin(position) pos: vec4<f32>,
  @location(0) col: vec4<f32>,                  // rgb beleuchtet (linear), a Deckkraft
  @location(1) q: vec2<f32>,                    // Ecke -1..1
  @location(2) wp: vec3<f32>,
  @location(3) @interpolate(flat) kind: u32,    // 1 Regen, 2 Schnee, 3 Kirschblüten
};

@vertex
fn vs_wx(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> WO {
  var o: WO;
  o.pos = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  let kind = u32(clamp(g.wx.x + 0.5, 0.0, 3.0));
  let fi = f32(ii);
  // Instanzen über dem Stärke-Anteil (von 2048 = WX_PARTICLES) fallen auf Fläche 0 zusammen
  if kind == 0u || fi >= g.wx.y * 2048.0 { return o; }
  var cs = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
  let c = cs[vi % 6u];
  let t = g.cam.w;
  let h = vec3<f32>(h2(vec2<f32>(fi, 1.37)), h2(vec2<f32>(fi, 7.11)), h2(vec2<f32>(fi, 3.73)));
  let hk = h2(vec2<f32>(fi, 5.29));
  let bx = vec3<f32>(32.0, 24.0, 32.0);
  var seed = h * bx;
  var ax = vec3<f32>(0.0, -1.0, 0.0);
  var hs = vec2<f32>(0.05, 0.05); // halbe Breite, halbe Länge
  var alb = vec3<f32>(1.0);
  var alpha = 0.95;
  if kind == 1u {
    // Sommerregen: schräge Striche, gut 22 Blöcke/s
    let vel = vec3<f32>(3.0, -22.0, 1.5) * (0.85 + 0.3 * hk);
    seed = seed + vel * t;
    ax = normalize(vel);
    hs = vec2<f32>(0.018, 0.4);
    alb = vec3<f32>(0.62, 0.70, 0.82);
    alpha = 0.45;
  } else if kind == 2u {
    // Schnee: kleine Würfelchen, die schaukelnd sinken
    seed = seed + vec3<f32>(sin(t * 1.3 + hk * 6.28) * 0.5 + t * 0.4, -t * (1.2 + 0.6 * hk), cos(t * 1.1 + hk * 9.0) * 0.4);
    hs = vec2<f32>(0.045, 0.045);
    alb = vec3<f32>(0.95, 0.97, 1.0);
  } else {
    // Kirschblüten: rosa Plättchen im Sinus-Wind
    seed = seed + vec3<f32>(sin(t * 0.7 + h.y * 0.25 + hk * 6.28) * 1.6 + t * 1.4, -t * (0.9 + 0.4 * hk), cos(t * 0.5 + hk * 4.0) * 0.8);
    hs = vec2<f32>(0.07, 0.05);
    alb = to_lin(vec3<f32>(1.0, 0.72, 0.82));
  }
  // Kasten 32×24×32 um die Kamera, die Welt-Lage bleibt beim Gehen stehen
  let rel = fract((seed - g.cam.xyz) / bx) * bx;
  let p = g.cam.xyz - bx * 0.5 + rel;
  let e = min(rel, bx - rel);
  let fade = smoothstep(0.0, 3.0, min(e.x, min(e.y, e.z)));
  let tc = g.cam.xyz - p;
  let dist = length(tc);
  let vdir = tc / max(dist, 0.001);
  var right = cross(vec3<f32>(0.0, 1.0, 0.0), vdir);
  if dot(right, right) < 0.0001 { right = vec3<f32>(1.0, 0.0, 0.0); }
  right = normalize(right);
  var up = cross(vdir, right);
  if kind == 1u {
    right = cross(ax, vdir);
    if dot(right, right) < 0.0001 { right = vec3<f32>(1.0, 0.0, 0.0); }
    right = normalize(right);
    up = ax;
  } else {
    // drehen; Blüten flattern zusätzlich (eine Achse schrumpft)
    let a = t * (1.5 + hk) + hk * 6.28;
    let r2 = right * cos(a) + up * sin(a);
    up = up * cos(a) - right * sin(a);
    if kind == 3u { up = up * (0.35 + 0.65 * abs(sin(t * 2.3 + hk * 5.0))); }
    right = r2;
  }
  let wp = p + right * (c.x * hs.x) + up * (c.y * hs.y);
  let lit = g.amb.xyz * 1.2 + g.gnd.xyz * 0.3 + g.sun_col.xyz * max(g.sun.y, 0.0) * 0.6 + point_lights(p, vdir) * 0.5;
  o.pos = g.vp * vec4<f32>(wp, 1.0);
  o.col = vec4<f32>(alb * lit, alpha * fade * smoothstep(0.3, 1.5, dist));
  o.q = c;
  o.wp = wp;
  o.kind = kind;
  return o;
}

@fragment
fn fs_wx(i: WO) -> @location(0) vec4<f32> {
  var a = i.col.a;
  if i.kind == 1u {
    a = a * (1.0 - abs(i.q.x)) * (1.0 - i.q.y * i.q.y * 0.6);
  } else if i.kind == 3u {
    if dot(i.q, i.q) > 1.0 { discard; }
  }
  if a < 0.003 { discard; }
  return vec4<f32>(out_scene(fog_mix(i.col.rgb, i.wp)), a);
}
