// Szene: Gelände (Surface Nets, Triplanar-Texturen je Material), Pflanzen, Fluss, Himmel, Würfel-Instanzen, Wetter, Schattenkarte.

struct TO {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec3<f32>,
  @location(1) n: vec3<f32>,
  @location(2) w0: vec4<f32>, // Anteile Gras, Erde, Fels, Matsch
  @location(3) w1: vec3<f32>, // Anteile Schnee, Waldboden, Pflaster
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
  // Materialien (welt_shared::vox::mat): 1 Gras, 2 Erde, 3 Fels, 4 Matsch/Sand, 5 Schnee, 6 Waldboden, 7 Pflaster; Luft zählt als Erde
  var k = min(m, 7u);
  if k == 0u { k = 2u; }
  let p = tpos(p0, p1, org);
  var o: TO;
  o.pos = g.vp * vec4<f32>(p, 1.0);
  o.wp = p;
  o.n = oct_dec(p1 >> 16u);
  o.w0 = vec4<f32>(f32(k == 1u), f32(k == 2u), f32(k == 3u), f32(k == 4u));
  o.w1 = vec3<f32>(f32(k == 5u), f32(k == 6u), f32(k == 7u));
  return o;
}

@vertex
fn vs_t_shadow(@location(0) p0: u32, @location(1) p1: u32, @location(2) m: u32, @location(3) org: vec3<f32>) -> @builtin(position) vec4<f32> {
  return g.lvp * vec4<f32>(tpos(p0, p1, org), 1.0);
}

// Look A: stilisierte Farben (sRGB) je Material: nasses dunkles Gras, Erde, kalter Fels, Matsch, schmutziger Schnee, Waldboden, Pflaster
fn pal_a(k: u32) -> vec3<f32> {
  var p = array<vec3<f32>, 7>(vec3<f32>(0.27, 0.31, 0.21), vec3<f32>(0.25, 0.21, 0.17), vec3<f32>(0.38, 0.39, 0.41),
    vec3<f32>(0.29, 0.26, 0.22), vec3<f32>(0.60, 0.61, 0.63), vec3<f32>(0.21, 0.20, 0.15), vec3<f32>(0.33, 0.33, 0.34));
  return p[k];
}

// Verwittertes Pflaster: versetzte Reihen, dunkle Fugen, jeder Stein etwas anders, stellenweise ausgebrochen (x Helligkeit, y Höhe)
fn cobble(p: vec2<f32>) -> vec2<f32> {
  var q = p / vec2<f32>(0.5, 0.3);
  q.x = q.x + 0.5 * floor(q.y);
  let id = floor(q);
  let f = abs(fract(q) - 0.5) * 2.0;
  let joint = smoothstep(0.7, 0.95, max(f.x, f.y));
  let v = h2(id);
  let gone = step(0.93, h2(id + 17.0));
  return vec2<f32>(mix(0.75 + 0.4 * v, 0.3, max(joint, gone * 0.7)), mix(0.9, 0.15, max(joint, gone)));
}

@fragment
fn fs_t(i: TO) -> @location(0) vec4<f32> {
  let ng = normalize(i.n);
  var ws = array<f32, 7>(i.w0.x, i.w0.y, i.w0.z, i.w0.w, i.w1.x, i.w1.y, i.w1.z);
  // Rauheit je Material: Matsch, Schnee und Pflaster nass glänzend
  var rough = array<f32, 7>(0.9, 0.92, 0.75, 0.42, 0.5, 0.9, 0.55);
  // Kachelgröße in m und Stimmung je Material (Tönung, Sättigung); Pflaster nimmt die Fels-Textur (Lage 2)
  var tile = array<f32, 7>(2.5, 3.0, 7.0, 3.0, 4.0, 3.0, 2.0);
  var tint = array<vec4<f32>, 7>(vec4<f32>(0.72, 0.8, 0.66, 0.5), vec4<f32>(0.46, 0.43, 0.4, 0.75), vec4<f32>(0.82, 0.86, 0.9, 0.7),
    vec4<f32>(0.72, 0.7, 0.66, 0.8), vec4<f32>(1.25, 1.28, 1.33, 0.6), vec4<f32>(0.7, 0.7, 0.62, 0.65), vec4<f32>(0.62, 0.63, 0.66, 0.5));
  let macro_v = 0.8 + 0.28 * noise3(i.wp * 0.045) + 0.12 * noise3(i.wp * 0.21);
  var alb = vec3<f32>(0.0);
  var nn = vec3<f32>(0.0);
  var r = 0.0;
  var wsum = 0.0;
  if g.fog.w > 0.5 {
    // Look A: Farbe + Rauschen, flache Normale
    for (var k = 0u; k < 7u; k = k + 1u) {
      alb = alb + to_lin(pal_a(k)) * ws[k];
      r = r + rough[k] * ws[k];
    }
    let d = noise3(i.wp * 0.31) * 0.6 + noise3(i.wp * 1.7) * 0.4;
    alb = alb * (0.8 + 0.35 * d) * macro_v;
    nn = ng;
  } else {
    // Look B: Triplanar je beteiligtem Material, nach Höhe gemischt (Steine ragen aus dem Gras), Normalen „whiteout“
    var bw = pow(abs(ng), vec3<f32>(4.0));
    bw = bw / (bw.x + bw.y + bw.z);
    let dx = dpdx(i.wp);
    let dy = dpdy(i.wp);
    for (var k = 0u; k < 7u; k = k + 1u) {
      if ws[k] < 0.01 { continue; }
      let sc = 1.0 / tile[k];
      let ly = select(k, 2u, k == 6u);
      var c = vec3<f32>(0.0);
      var h = 0.0;
      var n = vec3<f32>(0.0);
      if bw.x > 0.02 {
        let a = textureSampleGrad(t_boden, s_rep, i.wp.zy * sc, ly, dx.zy * sc, dy.zy * sc);
        let b = textureSampleGrad(t_bnorm, s_rep, i.wp.zy * sc, ly, dx.zy * sc, dy.zy * sc);
        let t = vec3<f32>(b.xy * 2.0 - 1.0, 1.0);
        c = c + a.rgb * bw.x; h = h + b.z * bw.x;
        n = n + vec3<f32>(abs(t.z) * ng.x, t.y + ng.y, t.x + ng.z) * bw.x;
      }
      if bw.y > 0.02 {
        let a = textureSampleGrad(t_boden, s_rep, i.wp.xz * sc, ly, dx.xz * sc, dy.xz * sc);
        let b = textureSampleGrad(t_bnorm, s_rep, i.wp.xz * sc, ly, dx.xz * sc, dy.xz * sc);
        let t = vec3<f32>(b.xy * 2.0 - 1.0, 1.0);
        c = c + a.rgb * bw.y; h = h + b.z * bw.y;
        n = n + vec3<f32>(t.x + ng.x, abs(t.z) * ng.y, t.y + ng.z) * bw.y;
      }
      if bw.z > 0.02 {
        let a = textureSampleGrad(t_boden, s_rep, i.wp.xy * sc, ly, dx.xy * sc, dy.xy * sc);
        let b = textureSampleGrad(t_bnorm, s_rep, i.wp.xy * sc, ly, dx.xy * sc, dy.xy * sc);
        let t = vec3<f32>(b.xy * 2.0 - 1.0, 1.0);
        c = c + a.rgb * bw.z; h = h + b.z * bw.z;
        n = n + vec3<f32>(t.x + ng.x, t.y + ng.y, abs(t.z) * ng.z) * bw.z;
      }
      let tn = tint[k];
      c = mix(vec3<f32>(luma(c)), c, tn.w) * tn.rgb;
      if k == 6u {
        let cb = cobble(i.wp.xz);
        c = c * cb.x;
        h = h * cb.y + 0.1;
      }
      let w = ws[k] * pow(0.08 + h, 3.0);
      alb = alb + c * w;
      nn = nn + n * w;
      r = r + rough[k] * w;
      wsum = wsum + w;
    }
    alb = alb / max(wsum, 1e-4) * macro_v;
    r = r / max(wsum, 1e-4);
    nn = normalize(nn + ng * 0.0001);
  }
  let c = light_surface(alb, nn, ng, i.wp, 1.0, r, 0.0, 1.0);
  return vec4<f32>(out_scene(fog_mix(c, i.wp)), 1.0);
}

// ---------- Pflanzen, Steine, Quader (Modelle aus web/assets/modelle.bin, Instanzen aus welt_shared::flora) ----------

struct PO {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec3<f32>,
  @location(1) n: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) col: vec4<f32>, // rgb Farbe × Tönung, a Verdeckung
  @location(4) @interpolate(flat) layer: u32, // Lage | 2 << 8 = Fels aus den Bodentexturen
  @location(5) @interpolate(flat) fade: f32,  // Bäume: Ausblenden zum Impostor 0..1 (Raster-Dither)
};

fn yrot(p: vec3<f32>, a: f32) -> vec3<f32> {
  let c = cos(a);
  let s = sin(a);
  return vec3<f32>(p.x * c + p.z * s, p.y, -p.x * s + p.z * c);
}

// Wind: großräumige Böen wandern übers Land, dazu Schwingen; k = Biegsamkeit (oben 1, Fuß 0)
fn wind(base: vec3<f32>, lp: vec3<f32>, k: f32, leaf: bool) -> vec3<f32> {
  let t = g.cam.w;
  let gust = noise3(vec3<f32>(base.x * 0.012 + t * 0.23, t * 0.04, base.z * 0.012 + t * 0.15));
  let sway = sin(t * 1.6 + base.x * 0.37 + base.z * 0.21) * 0.4 + 0.6;
  var o = vec3<f32>(0.8, 0.0, 0.55) * k * (0.15 + gust * gust * 1.6) * sway * (0.08 + 0.045 * lp.y);
  if leaf { o = o + vec3<f32>(sin(t * 7.0 + dot(lp, vec3<f32>(3.1, 1.7, 2.3))), 0.0, cos(t * 6.3 + dot(lp, vec3<f32>(1.3, 2.9, 0.7)))) * 0.03 * k * (0.3 + gust); }
  return o;
}

struct PIn {
  @location(0) p: vec3<f32>,
  @location(1) n: vec4<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) col: vec4<f32>,
  @location(4) x: vec4<u32>,   // Lage, maskiert, Wind 0..255, Quader
  @location(5) ip: vec4<f32>,  // Fußpunkt, Drehung
  @location(6) isc: vec3<f32>, // Größe
  @location(7) im: u32,        // Modell | Tönung << 16
};

// Neigung um die Längsachse (Bögen, Dachplatten, Rampen): Byte 31 der Instanz als i8, ±127 = ±90°
fn roll_of(im: u32) -> f32 {
  return f32(bitcast<i32>(im) >> 24u) * (1.5708 / 127.0);
}

fn zrot(p: vec3<f32>, a: f32) -> vec3<f32> {
  let c = cos(a);
  let s = sin(a);
  return vec3<f32>(p.x * c - p.y * s, p.x * s + p.y * c, p.z);
}

fn plant_world(v: PIn) -> vec3<f32> {
  var lp = v.p * v.isc;
  let r = roll_of(v.im);
  if r != 0.0 { lp = zrot(lp, r); }
  var w = v.ip.xyz + yrot(lp, v.ip.w);
  let k = f32(v.x.z) / 255.0;
  if k > 0.0 { w = w + wind(v.ip.xyz, lp, k, v.x.y == 1u); }
  return w;
}

@vertex
fn vsp(v: PIn) -> PO {
  var o: PO;
  let w = plant_world(v);
  o.pos = g.vp * vec4<f32>(w, 1.0);
  o.wp = w;
  o.n = yrot(zrot(v.n.xyz / v.isc, roll_of(v.im)), v.ip.w);
  o.layer = v.x.x | (v.x.w << 8u);
  if v.x.w >= 1u {
    // Quader: Textur nach Weltmaß (2 m je Kachel) auf der passenden Fläche
    let lp = v.p * v.isc;
    let an = abs(v.n.xyz);
    var uv = lp.xy;
    if an.x > 0.5 { uv = lp.zy; } else if an.y > 0.5 { uv = lp.xz; }
    o.uv = uv * select(0.5, 0.3, v.x.w == 2u) + v.ip.xz * 0.37;
  } else {
    o.uv = v.uv;
  }
  // Tönung: Laub mal welk-bräunlich, mal dunkler; Verdeckung unten am Stamm und in Grasbüscheln
  let tn = f32((v.im >> 16u) & 255u) / 255.0;
  var c = v.col.rgb;
  if v.x.y == 1u || v.x.z > 0u { c = mix(c, c * vec3<f32>(1.25, 0.95, 0.55), tn * tn * 0.8) * (0.8 + 0.3 * tn); }
  if v.x.w >= 1u {
    // Quader (Ruinen, Bauwerke): Palette | Helligkeit << 3 (welt_shared::innsbruck_ruins::tint), 128 = neutral
    let t = (v.im >> 16u) & 255u;
    var pal = array<vec3<f32>, 8>(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(1.12, 1.0, 0.8), vec3<f32>(1.1, 0.92, 0.88), vec3<f32>(0.92, 1.02, 0.94),
      vec3<f32>(0.9, 0.96, 1.08), vec3<f32>(0.62, 0.62, 0.64), vec3<f32>(1.25, 1.25, 1.28), vec3<f32>(1.45, 1.12, 0.55));
    c = c * pal[t & 7u] * (0.75 + 0.5 * f32(t >> 3u) / 31.0);
  }
  let k = f32(v.x.z) / 255.0;
  o.col = vec4<f32>(c, select(1.0, 0.45 + 0.55 * sqrt(k), v.x.z > 0u));
  // Bäume (Modelle 0..19) gehen ab g.lod.x in den Impostor über
  o.fade = select(0.0, smoothstep(g.lod.x - g.lod.y, g.lod.x + g.lod.y, distance(v.ip.xyz, g.cam.xyz)), (v.im & 0xFFFFu) < 20u);
  return o;
}

fn plant_shade(i: PO, a: vec4<f32>, front: bool, leaf: bool) -> vec4<f32> {
  var alb = a.rgb * i.col.rgb;
  // MegaKit ist bunt: kräftig entsättigen und abkühlen
  alb = mix(vec3<f32>(luma(alb)), alb, 0.55) * vec3<f32>(0.85, 0.9, 0.92);
  var n = normalize(i.n);
  if !front { n = -n; }
  var c: vec3<f32>;
  if leaf {
    // Blätter: weiche Normale nach oben, etwas Licht scheint durch
    n = normalize(n + vec3<f32>(0.0, 0.7, 0.0));
    c = light_surface(alb, n, n, i.wp, i.col.a, 0.85, 0.0, 1.0);
    c = c + alb * g.sun_col.xyz * max(dot(-normalize(i.n), g.sun.xyz), 0.0) * 0.25 * shadow_at(i.wp, g.sun.xyz, 0.5);
  } else {
    c = light_surface(alb, n, n, i.wp, i.col.a, 0.8, 0.0, 1.0);
  }
  return vec4<f32>(out_scene(fog_mix(c, i.wp)), 1.0);
}

@fragment
fn fsp(i: PO, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  if bayer(i.pos.xy) < i.fade { discard; }
  let a = textureSample(t_pfl, s_rep, i.uv, i.layer & 255u);
  let r = textureSample(t_boden, s_rep, i.uv, 2u);
  return plant_shade(i, select(a, r * vec4<f32>(0.9, 0.92, 0.95, 1.0), (i.layer >> 8u) == 2u), ff, false);
}

// Maske mit Mip-Ausgleich: ferne Blätter werden sonst durchsichtig
fn leaf_alpha(uv: vec2<f32>, layer: u32) -> vec4<f32> {
  let a = textureSample(t_pfl, s_rep, uv, layer);
  let sz = vec2<f32>(textureDimensions(t_pfl));
  let ddx = dpdx(uv * sz);
  let ddy = dpdy(uv * sz);
  let mip = max(0.0, 0.5 * log2(max(dot(ddx, ddx), dot(ddy, ddy))));
  return vec4<f32>(a.rgb, a.a * (1.0 + mip * 0.25));
}

@fragment
fn fsp_leaf(i: PO, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  if bayer(i.pos.xy) < i.fade { discard; }
  let a = leaf_alpha(i.uv, i.layer & 255u);
  if a.a < 0.5 { discard; }
  return plant_shade(i, a, ff, true);
}

struct PSO {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) @interpolate(flat) layer: u32,
};

@vertex
fn vsp_shadow(v: PIn) -> PSO {
  var o: PSO;
  o.pos = g.lvp * vec4<f32>(plant_world(v), 1.0);
  o.uv = v.uv;
  o.layer = v.x.x & 255u;
  return o;
}

@fragment
fn fsp_shadow(i: PSO) {
  if leaf_alpha(i.uv, i.layer).a < 0.5 { discard; }
}

// ---------- Lagerfeuer: Flammenzungen und Funken als Billboards am ersten Punktlicht, additiv ----------

struct FiO {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) @interpolate(flat) k: f32,
};

@vertex
fn vs_fire(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> FiO {
  var corner = array<vec2<f32>, 6>(vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
  let q = corner[vi];
  let c = g.lpos[0].xyz - vec3<f32>(0.0, 0.62, 0.0);
  let fi = f32(ii);
  let t = g.cam.w;
  var center: vec3<f32>;
  var size: vec2<f32>;
  if ii < 6u {
    let a = fi * 2.4;
    center = c + vec3<f32>(cos(a), 0.0, sin(a)) * 0.13 * f32(ii > 0u);
    size = vec2<f32>(0.3 - 0.03 * f32(ii > 0u), (0.75 + 0.2 * sin(t * 3.1 + fi * 1.3)) * select(0.8, 1.25, ii == 0u));
  } else {
    let life = fract(t * 0.5 + fi * 0.137);
    let a = fi * 1.7 + t * 0.4;
    center = c + vec3<f32>(cos(a) * 0.25 * life + sin(t * 1.3 + fi) * 0.15 * life, 0.25 + life * 2.6, sin(a) * 0.25 * life);
    size = vec2<f32>(0.022, 0.044) * (1.0 - life);
  }
  let toc = normalize(g.cam.xyz - center);
  let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), toc));
  let wp = center + right * q.x * size.x + vec3<f32>(0.0, q.y * size.y, 0.0);
  var o: FiO;
  o.pos = g.vp * vec4<f32>(wp, 1.0);
  o.uv = q;
  o.k = fi;
  return o;
}

@fragment
fn fs_fire(i: FiO) -> @location(0) vec4<f32> {
  let t = g.cam.w;
  var e = vec3<f32>(0.0);
  if i.k >= 6.0 {
    let d = length(vec2<f32>(i.uv.x, i.uv.y * 2.0 - 1.0));
    e = vec3<f32>(5.0, 1.8, 0.35) * smoothstep(1.0, 0.2, d);
  } else {
    let y = i.uv.y;
    let n = noise3(vec3<f32>(i.uv.x * 2.0, y * 2.5 - t * 2.8, i.k * 3.7 + t * 0.3)) - 0.5;
    let x = abs(i.uv.x + n * 0.9 * y);
    let w = 0.85 * pow(1.0 - y, 0.7) * (0.75 + 0.25 * sin(y * 7.0 - t * 9.0 + i.k));
    let inside = smoothstep(w, w * 0.35, x);
    let hot = inside * pow(1.0 - y, 1.3);
    e = mix(vec3<f32>(1.0, 0.22, 0.03), vec3<f32>(1.0, 0.72, 0.32), hot) * hot * 7.0;
  }
  return vec4<f32>(out_scene(e), 1.0);
}

// ---------- Flusswasser (Vierecke aus welt_shared::mesh::water) ----------

struct WaO {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec3<f32>,
  @location(1) d: vec3<f32>, // Tiefe, Fließrichtung xz
};

@vertex
fn vsw(@location(0) p: vec3<f32>, @location(1) d: vec3<f32>) -> WaO {
  var o: WaO;
  o.pos = g.vp * vec4<f32>(p, 1.0);
  o.wp = p;
  o.d = d;
  return o;
}

fn ripples(q: vec2<f32>, f: vec2<f32>, t: f32) -> f32 {
  return noise3(vec3<f32>(q * 0.45 - f * t * 0.9, t * 0.05)) * 0.6 + noise3(vec3<f32>(q * 1.3 - f * t * 1.7 + vec2<f32>(3.1, 1.7), t * 0.11)) * 0.4;
}

@fragment
fn fsw(i: WaO) -> @location(0) vec4<f32> {
  let t = g.cam.w;
  // Strömung in m/s (Inn ~1,6, Sill ~2,4; Teiche 0: ruhig, nur langsames Kräuseln)
  let fl = i.d.yz;
  let sp = min(length(fl), 2.5);
  let f = fl * (min(sp, 2.5) / max(length(fl), 0.0001)) * 0.8;
  let e = 0.2;
  let h0 = ripples(i.wp.xz, f, t);
  let hx = ripples(i.wp.xz + vec2<f32>(e, 0.0), f, t);
  let hz = ripples(i.wp.xz + vec2<f32>(0.0, e), f, t);
  let n = normalize(vec3<f32>(-(hx - h0) / e * 0.35, 1.0, -(hz - h0) / e * 0.35));
  let v = normalize(g.cam.xyz - i.wp);
  let fres = 0.02 + 0.98 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
  let depth = i.d.x;
  // trübes, kaltes Wasser: dunkler Körper, Himmel spiegelt sich, Gischt an flachen Stellen
  let lit = g.amb.xyz + g.sun_col.xyz * max(g.sun.y, 0.0) * 0.5;
  var c = mix(vec3<f32>(0.045, 0.05, 0.045), vec3<f32>(0.012, 0.022, 0.026), smoothstep(0.2, 1.6, depth)) * lit * 3.0;
  c = mix(c, sky(reflect(-v, n), false), fres);
  let hv = normalize(g.sun.xyz + v);
  c = c + g.sun_col.xyz * pow(max(dot(n, hv), 0.0), 220.0) * 2.5 * shadow_at(i.wp, vec3<f32>(0.0, 1.0, 0.0), 1.0) * step(0.0, g.sun.y);
  let foam = smoothstep(0.45, 0.05, depth) * smoothstep(0.55, 0.75, h0 + 0.2 * sp) * smoothstep(0.3, 1.2, sp);
  c = mix(c, lit * 0.55, foam);
  let a = clamp(0.6 + depth * 0.3 + fres * 0.3, 0.0, 0.96) * smoothstep(0.0, 0.12, depth);
  return vec4<f32>(out_scene(fog_mix(c, i.wp)), a);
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
