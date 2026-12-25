// 毎日の朝 3 時の控えを作る。使い方: node checkpoints.mjs 始まりの日 日数 フォルダ
import fs from 'node:fs';
const { instance } = await WebAssembly.instantiate(fs.readFileSync(new URL('hakoniwa.wasm', import.meta.url)), { env: { measure: (s, f, p, n) => s * n / 3 } });
const w = instance.exports, dec = new TextDecoder();
const [from, count, folder] = [process.argv[2] | 0, process.argv[3] | 0, process.argv[4]];
const TICK = d => d * 864000 - 6 * 36000;
const months = {};
// もう控えがある日から始めるなら、それまでの島を引き継ぐ
const name = d => new Date(d * 864e5).toISOString().slice(0, 7);
let old = '';
try { old = JSON.stringify(JSON.parse(fs.readFileSync(`${folder}/${name(from)}.json`))[from] ?? '') || ''; } catch { }
if (old.length > 2) {
  const kept = JSON.parse(fs.readFileSync(`${folder}/${name(from)}.json`));
  for (const d in kept) if (d < from) (months[name(d)] ??= []).push(`"${d}":` + JSON.stringify(kept[d]));
  const data = new TextEncoder().encode(old), at = w.input(data.length);
  new Uint8Array(w.memory.buffer, at, data.length).set(data);
} else w.input(0);
w.start(from);
for (let d = from; d <= from + count; d++) {
  w.advance(TICK(d), 4e9);
  const n = w.checkpoint();
  (months[new Date(d * 864e5).toISOString().slice(0, 7)] ??= []).push(`"${d}":` + dec.decode(new Uint8Array(w.memory.buffer, w.text(), n)));
}
for (const m in months) fs.writeFileSync(`${folder}/${m}.json`, '{\n' + months[m].join(',\n') + '\n}\n');
