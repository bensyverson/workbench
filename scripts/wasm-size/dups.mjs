// Functions the wasm holds more than once: one generic instantiated in several crates (v0 names end in the
// instantiating crate's `C<hash>_<len><crate>`). Usage: node scripts/wasm-size/dups.mjs <named.wasm> [--top N]
import { parse } from "./wasm-size.mjs";

const file = process.argv[2];
const top = process.argv.includes("--top") ? +process.argv[process.argv.indexOf("--top") + 1] : 25;
const { fns } = parse(file);
const groups = new Map();
for (const f of fns) {
  const key = f.name.replace(/C[sc][0-9A-Za-z]{10,14}_\d+[a-z_0-9]+$/, "");
  const g = groups.get(key) ?? { n: 0, bytes: 0, sizes: [] };
  g.n++;
  g.bytes += f.size;
  g.sizes.push(f.size);
  groups.set(key, g);
}
const rows = [...groups.entries()]
  .filter(([, g]) => g.n > 1)
  .map(([k, g]) => ({ k, ...g, extra: g.bytes - Math.max(...g.sizes) }))
  .sort((a, b) => b.extra - a.extra)
  .slice(0, top);
let total = 0;
for (const g of groups.values()) if (g.n > 1) total += g.bytes - Math.max(...g.sizes);
console.log(`bytes held beyond the largest copy of each repeated name: ${total}`);
for (const r of rows) console.log(`${String(r.extra).padStart(8)} x${r.n}  ${r.k.slice(0, 150)}`);
