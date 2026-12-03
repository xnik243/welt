// Meshing-Worker: bekommt einen Spalten-Auftrag (bincode), schickt die Gitter zurück (Puffer werden übergeben, nicht kopiert).
import init, { mesh_job, geo_init } from './pkg/welt_worker.js?v=__V__';
const [, geo] = await Promise.all([init(), fetch('assets/terrain.bin?v=__V__').then((r) => r.arrayBuffer())]);
geo_init(new Uint8Array(geo));
onmessage = (e) => {
  const out = mesh_job(new Uint8Array(e.data));
  postMessage(out.buffer, [out.buffer]);
};
postMessage('bereit');
