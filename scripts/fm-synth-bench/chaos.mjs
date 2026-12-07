// Why the `hat` preset is the one that cannot match the JS renderer sample for sample: its operator feeds back on itself
// at 3.5 (past 1, where a phase error grows each sample). This renders each preset with every feedback raised by one part
// in 2^52 (a single unit in the last place of the number) and prints the first frame where the output differs from the
// unperturbed render, so a preset whose first difference is early is one a one-ulp difference in sin, exp or pow would
// also change:  node scripts/fm-synth-bench/chaos.mjs
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { JS_DIR, loadPresets, renderable } from "./presets.mjs";

const { renderAll } = await import(pathToFileURL(join(JS_DIR, "render.js")).href);

for (const [name, p] of Object.entries(loadPresets())) {
  const base = renderable(p);
  const nudged = { ...base, ops: base.ops.map((o) => ({ ...o, feedback: o.feedback * (1 + 2 ** -52) })) };
  if (base.ops.every((o) => o.feedback === 0)) {
    console.log(`${name}: no feedback`);
    continue;
  }
  const a = renderAll(base, base.phrase).samples;
  const b = renderAll(nudged, nudged.phrase).samples;
  let first = -1;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) { first = i; break; }
  console.log(`${name}: max feedback ${Math.max(...base.ops.map((o) => o.feedback))}, first different frame ${first < 0 ? "none (identical)" : `${first} (${(first / base.settings.sampleRate).toFixed(3)} s)`}`);
}
