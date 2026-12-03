// Meshing-Worker: bekommt einen Spalten-Auftrag (bincode), schickt die Gitter zurück (Puffer werden übergeben, nicht kopiert).
import init, { mesh_job } from './pkg/welt_worker.js?v=__V__';
await init();
onmessage = (e) => {
  const out = mesh_job(new Uint8Array(e.data));
  postMessage(out.buffer, [out.buffer]);
};
postMessage('bereit');
