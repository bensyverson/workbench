// Node-wasm timings through the same driver the page uses (UTF-16 in, frame out, frame decoded).
// Run: node spike/editor/bench-node.mjs [path to the large file]   (default: generated here)
import { readFileSync } from "node:fs";
const here = (f) => new URL(f, import.meta.url);
const load = (f, name) => new Function(readFileSync(here(f), "utf8") + `; return ${name};`)();
const generateLarge = load("./corpus.js", "generateLarge");
const makeCoreDriver = load("./core-driver.js", "makeCoreDriver");
const readFrame = load("./core-driver.js", "readFrame");

const { instance } = await WebAssembly.instantiate(readFileSync(here("./editor.wasm")), {});
const optics = readFileSync(here("./optics.bench"), "utf8");
const files = { "optics (347 lines)": optics, "generated 10,000 lines": generateLarge(optics, 10000) };
const pct = (a, p) => a.slice().sort((x, y) => x - y)[Math.min(a.length - 1, Math.floor((a.length * p) / 100))];
const ms = (n) => n.toFixed(3);

for (const [name, text] of Object.entries(files)) {
  for (const [policyName, policy, window] of [["always, whole-file frame", 0, [0, 0]], ["always, window of 80 lines", 0, [4000, 4080]], ["debounce, window of 80 lines", 2, [4000, 4080]]]) {
    const d = makeCoreDriver(instance);
    d.setPolicy(policy);
    let t = performance.now();
    d.setText(text, 0);
    const load = performance.now() - t;
    d.setWindow(...window);
    console.log(`${name}, ${text.length} chars, ${policyName}: load ${ms(load)} ms`);
    for (const [at, where] of [[text.length >> 1, "middle"], [text.length, "end"]]) {
      const times = [], decode = [];
      let now = 1e6, off = at;
      for (let i = 0; i < 200; i++) {
        now += policy === 2 ? 30 : 400;
        t = performance.now();
        const buf = d.edit(off, off, "x", now);
        const t1 = performance.now();
        readFrame(buf);
        decode.push(performance.now() - t1);
        times.push(t1 - t);
        off++;
      }
      console.log(`  insert at ${where}: edit+reparse+frame median ${ms(pct(times, 50))} ms, p95 ${ms(pct(times, 95))} ms; frame decode median ${ms(pct(decode, 50))} ms`);
    }
    let paste = "";
    while (paste.length < 1_000_000) paste += text;
    paste = paste.slice(0, 1_000_000);
    t = performance.now();
    const buf = d.edit(text.length >> 1, text.length >> 1, paste, 2e7);
    console.log(`  1 MB paste at the middle: ${ms(performance.now() - t)} ms (frame ${buf.byteLength} bytes)`);
    t = performance.now();
    d.undo(2e7 + 1);
    console.log(`  undo of that paste: ${ms(performance.now() - t)} ms`);
  }
}
