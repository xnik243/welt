// Fernsicht-Gelände (crates/client/src/far_terrain.rs): grobes Netz bis zum Horizont, Farbe und Nebel über dasselbe fs_t wie die Voxel.
// In Voxel-Reichweite (g.lod.z) tief unter das Voxel-Gelände gedrückt, am Rand 1,5 m darunter: nie Flimmern, nie Durchscheinen.
@vertex
fn vs_far(@location(0) p: vec3<f32>, @location(1) nm: u32) -> TO {
  var q = p;
  let d = length(q.xz - g.cam.xz);
  q.y = q.y - 1.5 - 40.0 * (1.0 - smoothstep(g.lod.z - 96.0, g.lod.z - 16.0, d));
  let k = min((nm >> 16u) & 255u, 7u);
  var o: TO;
  o.pos = g.vp * vec4<f32>(q, 1.0);
  o.wp = q;
  o.n = oct_dec(nm & 0xFFFFu);
  o.w0 = vec4<f32>(f32(k == 1u), f32(k == 2u), f32(k == 3u), f32(k == 4u));
  o.w1 = vec3<f32>(f32(k == 5u), f32(k == 6u), f32(k == 7u));
  return o;
}
