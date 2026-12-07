// Loads the JS FM synth's presets (examples/gallery/fm-synth/fm/examples/*.js) as plain patch data, without the kit: each
// preset file's `fm(...)` chain is run against a recorder. Shared by convert.mjs (the Bench entry file) and golden.mjs
// (the JS renderer's reference output).
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
export const JS_DIR = join(here, "../../examples/gallery/fm-synth/fm");

// A chain that records its calls as a patch, in the shape renderPatch reads (fm/patch.js patchOfRecord).
function recorder(name) {
  const patch = { name, settings: null, envs: {}, ops: [], mods: [], heard: [], phrase: [], comments: [] };
  const chain = {
    settings(s) { patch.settings = s; return chain; },
    env(n, e) { patch.envs[n] = e; return chain; },
    op(n, shape, env) { patch.ops.push({ name: n, ...shape, env }); return chain; },
    mod(from, to, amount) { patch.mods.push({ from, to, amount }); return chain; },
    heard(n) { patch.heard.push(n); return chain; },
    phrase(list) { patch.phrase = list; return chain; },
  };
  return { chain, patch };
}

// The comment lines above `export default`, which tell what the preset is for.
function commentOf(text) {
  return text.split("\n").filter((l) => l.startsWith("//")).map((l) => l.replace(/^\/\/ ?/, ""));
}

export function loadPresets() {
  const out = {};
  for (const file of readdirSync(join(JS_DIR, "examples")).sort()) {
    if (!file.endsWith(".js")) continue;
    const text = readFileSync(join(JS_DIR, "examples", file), "utf8");
    const body = text
      .replace(/^import .*$/m, "")
      .replace("export default ($) =>", "return ($) =>");
    let patch;
    const make = new Function("fm", body)((name) => {
      const r = recorder(name);
      patch = r.patch;
      return r.chain;
    });
    make({});
    patch.comments = commentOf(text);
    out[patch.name] = patch;
  }
  return out;
}

// The patch as the JS renderer wants it (fm/patch.js's patch shape): operators with their envelope inlined.
export function renderable(patch) {
  return {
    name: patch.name,
    settings: patch.settings,
    ops: patch.ops.map((o) => ({ ...o, heard: patch.heard.includes(o.name), env: { ...patch.envs[o.env] } })),
    mods: patch.mods,
    phrase: patch.phrase,
  };
}
