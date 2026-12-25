// 開いた時刻がちがっても同じ島になるか。前の日から見続けた島と、その日の控えから始めた島を比べる。
import fs from 'node:fs';
const mod = new WebAssembly.Module(fs.readFileSync('site/hakoniwa.wasm')), dec = new TextDecoder();
const days = Object.assign({}, ...fs.readdirSync('site/days').map(f => JSON.parse(fs.readFileSync('site/days/' + f))));
function at(day, tick, step) {
  const w = new WebAssembly.Instance(mod, { env: { measure: (s, f, p, n) => s * n / 3 } }).exports;
  const data = new TextEncoder().encode(JSON.stringify(days[day])), p = w.input(data.length);
  new Uint8Array(w.memory.buffer, p, data.length).set(data); w.start(day);
  while (w.advance(tick, step) > 0) w.draw(.5);
  const n = w.status(); const s = dec.decode(new Uint8Array(w.memory.buffer, w.text(), n));
  const a = w.sound(32000 * 4) >>> 1, pcm = new Int16Array(w.memory.buffer).subarray(a, a + 256000);
  return [s, pcm.reduce((m, v) => Math.max(m, Math.abs(v)), 0)];
}
let ok = 0;
for (const d of [20816, 20850, 20900, 21100, 21500, 21900]) for (const h of [5, 12.4, 20]) {
  const t = d * 864000 + Math.round((h - 9) * 36000);
  const a = at(d, t, 1000), b = at(d - 1, t, 777), c = at(d - 3, t, 50000);
  if (a[0] !== b[0] || a[0] !== c[0]) console.log('違う', d, h); else ok++;
  if (h == 12.4) console.log(d, JSON.parse(a[0]).weather, '音の大きさ', a[1]);
}
console.log('一致', ok, '/ 18');
