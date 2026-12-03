// Ferne Bäume als Impostor (crates/client/src/tree_impostors.rs): senkrechtes Viereck zur Kamera, Silhouette je Art prozedural,
// Licht wie die Pflanzen (light_surface) und derselbe Nebel. Einblenden per Raster-Dither gegen das Modell (g.lod.x/y).

struct ImO {
  @builtin(position) pos: vec4<f32>,
  @location(0) wp: vec3<f32>,
  @location(1) uv: vec2<f32>,                    // x −1..1 quer, y 0..1 von unten
  @location(2) @interpolate(flat) k: vec4<f32>,  // x Art (0 Laub, 1 Kiefer, 2 knorrig, 3 tot), y Tönung, z Einblendung 0..1, w Zufall
  @location(3) @interpolate(flat) side: vec3<f32>,
};

@vertex
fn vs_imp(@builtin(vertex_index) vi: u32, @location(5) ip: vec4<f32>, @location(6) isc: vec3<f32>, @location(7) im: u32) -> ImO {
  var cs = array<vec2<f32>, 6>(vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
  let c = cs[vi];
  let to = g.cam.xyz - ip.xyz;
  let lxz = max(length(to.xz), 0.001);
  let side = vec3<f32>(-to.z / lxz, 0.0, to.x / lxz);
  let wp = ip.xyz + side * (c.x * isc.x) + vec3<f32>(0.0, c.y * isc.y, 0.0);
  var o: ImO;
  o.pos = g.vp * vec4<f32>(wp, 1.0);
  o.wp = wp;
  o.uv = c;
  let m = im & 0xFFFFu;
  o.k = vec4<f32>(f32(m / 5u), f32((im >> 16u) & 255u) / 255.0, smoothstep(g.lod.x - g.lod.y, g.lod.x + g.lod.y, length(to)), fract(ip.w * 3.7 + f32(m) * 0.31));
  o.side = side;
  return o;
}

@fragment
fn fs_imp(i: ImO) -> @location(0) vec4<f32> {
  if bayer(i.pos.xy) > i.k.z { discard; }
  let x = i.uv.x;
  let y = i.uv.y;
  let kind = u32(i.k.x + 0.5);
  let rz = i.k.w * 17.0;
  let n = noise3(vec3<f32>(x * 3.5 + rz, y * 7.0, rz)) * 0.65 + noise3(vec3<f32>(x * 9.0, y * 15.0 + rz, rz * 1.3)) * 0.35 - 0.5;
  var crown = false;
  let trunk = abs(x + n * 0.06) < 0.06 + 0.03 * (1.0 - y) && y < 0.45;
  if kind == 1u {
    // Kiefer/Fichte: Kegel mit Astetagen
    let w = (1.0 - y) * (0.72 + 0.28 * fract(y * 7.0 + i.k.w)) + n * 0.22;
    crown = abs(x) < w && y > 0.1;
  } else if kind == 3u {
    // tot: Stamm und ein paar kahle Äste
    let br = abs(x - (n * 0.9 + 0.25 * sign(n)) * (y - 0.4)) < 0.035 && y > 0.4 && y < 0.95;
    crown = br || (abs(x + n * 0.05) < 0.05 && y < 0.9);
  } else {
    // Laub (knorrig flacher und tiefer): Ellipse mit ausgefranstem Rand
    let cy = select(0.62, 0.5, kind == 2u);
    let ry = select(0.37, 0.32, kind == 2u);
    let lobe = 0.12 * sin(atan2(y - cy, x) * 5.0 + rz);
    crown = length(vec2<f32>(x / 0.95, (y - cy) / ry)) + n * 0.6 + lobe < 1.0;
  }
  if !(crown || trunk) { discard; }
  // kalte, dunkle Kronen (wie der Farb-Pass der Modelle), Stamm grau-braun; Tönung wie bei den Modellen: mal welk, mal dunkler
  var leaf = vec3<f32>(0.07, 0.085, 0.05);
  if kind == 1u { leaf = vec3<f32>(0.035, 0.055, 0.045); }
  if kind == 3u { leaf = vec3<f32>(0.05, 0.045, 0.04); }
  let tn = i.k.y;
  leaf = mix(leaf, leaf * vec3<f32>(1.25, 0.95, 0.55), tn * tn * 0.8) * (0.8 + 0.3 * tn) * (0.85 + 0.3 * (n + 0.5));
  let alb = select(leaf, vec3<f32>(0.05, 0.045, 0.04), trunk && !crown);
  // runde Krone vortäuschen: Normale zur Seite gekippt, unten verdeckt
  let toc = normalize(g.cam.xyz - i.wp);
  let nn = normalize(i.side * x * 0.8 + vec3<f32>(0.0, 0.45 + 0.4 * y, 0.0) + toc * 0.55);
  let c = light_surface(alb, nn, nn, i.wp, 0.5 + 0.5 * y, 0.9, 0.0, 1.0);
  return vec4<f32>(out_scene(fog_mix(c, i.wp)), 1.0);
}
