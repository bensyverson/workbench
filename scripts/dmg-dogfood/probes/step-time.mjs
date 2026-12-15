// What one 60th of a second costs the page's run worker while a `dmg` Program plays: the core opened as the page opens
// it (editor core and run worker, two wasm instances, hooks compiled), then `--frames` calls of `liveframe`, each
// 1000/60 ms later than the last, so each makes one step and its view. README.md beside it.
// `node scripts/dmg-dogfood/probes/step-time.mjs --wasm <wb_wasm.wasm> <program.bench>:<package folder> ...`
// @ts-nocheck
import { readFileSync, readdirSync } from "node:fs";
import { basename } from "node:path";
import { encodeOpen, readFrame, REQUEST } from "../../../web/abi.js";
import { coreImports } from "../../../web/compiled.js";
import { requestsOf } from "../../../web/dom.js";
import { makeCore } from "../../../web/host.js";

const argv = process.argv.slice(2);
const take = (name, dflt) => {
  const i = argv.indexOf(name);
  return i < 0 ? dflt : argv.splice(i, 2)[1];
};
const wasm = take("--wasm", undefined);
const FRAMES = Number(take("--frames", "600"));
if (!wasm || !argv.length) throw new Error("usage: step-time.mjs --wasm <wb_wasm.wasm> [--frames <n>] <program>:<package folder> ...");

// Modules built after the core's own are the compiled hooks.
let built = 0;
const Module = WebAssembly.Module;
WebAssembly.Module = new Proxy(Module, { construct: (target, args) => (built++, Reflect.construct(target, args)) });

function instance(bytes) {
  const box = { x: null };
  const inst = new WebAssembly.Instance(new Module(bytes), coreImports(() => box.x));
  box.x = inst.exports;
  return makeCore(inst.exports);
}

const send = (core, op, ...args) => core.run(op, args).buf;
const enc = new TextEncoder();
const bytes = readFileSync(wasm);

for (const spec of argv) {
  const [program, folder] = spec.split(":");
  const files = readdirSync(folder)
    .filter((f) => f.endsWith(".bench") || f.endsWith(".json"))
    .map((f) => ({ path: f, bytes: enc.encode(readFileSync(`${folder}/${f}`, "utf8")) }));
  const editor = instance(bytes);
  const runner = instance(bytes);
  send(editor, "init");
  const loaded = send(editor, "loadTexts", encodeOpen({ program: { name: basename(program), text: readFileSync(program, "utf8") }, packages: [{ label: basename(folder), files }] }), 0);
  const ticked = send(editor, "tick", 400);
  if (!(ticked instanceof ArrayBuffer)) throw new Error(`${program}: load answered ${loaded?.byteLength ?? loaded}, tick ${ticked}; panic: ${editor.panic?.()}`);
  const tick = readFrame(ticked);
  const run = requestsOf(tick).find((r) => r.kind === REQUEST.RUN);
  if (!run) throw new Error(`${program}: the editor core asked for no run`);
  built = 0;
  const report = send(runner, "runjob", tick.blob.slice(run.a, run.a + run.b));
  send(editor, "report", report);
  send(runner, "liveshow", 0);
  const times = [];
  let drawn = 0;
  for (let i = 1; i <= FRAMES; i++) {
    const t = performance.now();
    const out = send(runner, "liveframe", (i * 1000) / 60);
    times.push(performance.now() - t);
    // A call that changed nothing answers 0, not a frame.
    if (out instanceof ArrayBuffer && readFrame(out).patches.length) drawn++;
  }
  times.sort((a, b) => a - b);
  const at = (q) => times[Math.min(times.length - 1, Math.floor(q * times.length))].toFixed(2);
  console.log(`${program}: median ${at(0.5)} ms, p95 ${at(0.95)} ms, min ${at(0)} ms per frame; ${drawn}/${FRAMES} frames drew; ${built} compiled modules`);
}
