// The Lens Bench trial's checker in render mode (leaf X7ckxu, for the rerun of the Lens leg on a view as a pure render
// function): everything view mode checks, and that every view is a render view (T116), that a native input inside a
// view is bound (T117), that each view's render passes the kit's render check on the snapshots of a run (W codes), and
// that the kit's generated fuzzer finds nothing in the examples or the glue (T118). On the render reference leg
// (fixtures/render-leg) and copies of it with one thing broken each.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { checkLeg, MODES } from "../checker/leg.js";
import { main, EXIT } from "../check.js";

const at = (/** @type {string} */ p) => fileURLToPath(new URL(p, import.meta.url));
const RENDER_LEG = at("../fixtures/render-leg");
const VIEW_LEG = at("../fixtures/view-leg");
const HASH = at("../../pkg/hash.js");

/** A copy of the render reference leg with `from` replaced by `to` in one file, rehashed. @param {string} file @param {string} from @param {string} to */
function broken(file, from, to) {
  const dir = mkdtempSync(join(tmpdir(), "lens-trial-render-"));
  cpSync(RENDER_LEG, dir, { recursive: true });
  const p = join(dir, file);
  const text = readFileSync(p, "utf8");
  assert.ok(text.includes(from), `${file} holds ${from}`);
  writeFileSync(p, text.replace(from, to));
  execFileSync(process.execPath, [HASH, join(dir, "optic")]);
  return dir;
}
/** The error diagnostics of a render-mode check; a copy is removed afterward. @param {string} dir */
async function errors(dir) {
  const kept = [RENDER_LEG, VIEW_LEG].includes(dir);
  try { return (await checkLeg(dir, { mode: "render" })).diagnostics.filter((d) => d.severity === "error"); } finally { if (!kept) rmSync(dir, { recursive: true, force: true }); }
}

test("the render reference leg checks clean in render mode: its views are render views, one binds native inputs, and the fuzzer finds nothing", async () => {
  assert.deepEqual(MODES, ["draw", "view", "render"]);
  const r = await checkLeg(RENDER_LEG, { mode: "render" });
  assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
  assert.equal(r.measured.mode, "render");
  const dg = /** @type {any} */ (r.measured["examples/double-gauss.js"]);
  assert.deepEqual(dg.views, ["section", "panel"]);
  assert.equal(dg.drag.changed, true);
  assert.deepEqual(dg.render.bound, ["panel: field", "panel: aperture"]);
  assert.equal(dg.render.fuzz.failure, null);
  assert.ok(dg.render.fuzz.interactions >= 100 && dg.render.fuzz.renders > 200, JSON.stringify(dg.render.fuzz));
  assert.equal(/** @type {any} */ (r.measured.glue).render.fuzz.failure, null);
  assert.ok(r.notes.some((n) => /fuzzed \d+ interactions \(seed 1\), \d+ renders checked/.test(n)), r.notes.join("\n"));
});

test("T116 and T117: a view that is a custom element, and no native input bound inside any view", async () => {
  const found = await errors(VIEW_LEG);
  assert.deepEqual(found.map((d) => d.code), ["T116", "T117"]);
  assert.match(found[0].message, /the view 'section' is a custom element/);
  assert.match(found[0].fix, /render: "\.\/<file>\.js"/);
  assert.match(found[1].message, /no view's markup binds a native input/);
});

test("T118: a render that throws for a state only an interaction reaches is found by the fuzzer, with the seed and the prefix", async () => {
  const found = await errors(broken("optic/optic-panel.js", "const { state } = snapshot;", 'const { state } = snapshot;\n  if (state.field > 19) throw new Error("planted: a wide field");'));
  assert.ok(found.length >= 1 && found.every((d) => d.code === "T118"), found.map((d) => `${d.code} ${d.message}`).join("\n"));
  assert.match(found[0].message, /fuzz failed \(seed 1\) after interaction \d+: W001 .*panel's render threw.*planted: a wide field/s);
  assert.match(found[0].message, /shortest prefix that reproduces it/);
  assert.match(found[0].fix, /guard/);
});

test("W009 fails a leg whose in-view input the host would refuse on every event: a select bound to a number Control, a button out of range (review EPJBZJ)", async () => {
  // T117 counts the input as bound and the fuzzer's events come from the declarations, so only the render check reads what the markup sends
  // (issue wBZMvp) the W009 message is the host's own refusal of a value the select can send, not the check's reading of the types
  const select = await errors(broken("optic/optic-panel.js", '<input type="number" min="1" max="16" step="0.1" wb-control="aperture" value="${Number(state.fnum)}"/>', '<select wb-control="aperture" value="${Number(state.fnum)}"><option value="2">2</option></select>'));
  assert.ok(select.some((d) => d.code === "W009" && /<select wb-control="aperture"> can send \{"value":"[^"]*"\}, which the host refuses: N012 .*'value' is "[^"]*", not a f64/.test(d.message) && d.file === "optic/optic-panel.js"), select.map((d) => `${d.file} ${d.code} ${d.message}`).join("\n"));
  const button = await errors(broken("optic/optic-panel.js", "<span>EFL", `<button wb-control="aperture" wb-value='{"value": 99}'>open</button><span>EFL`));
  assert.ok(button.some((d) => d.code === "W009" && /sends \{"value":99\}, which the host refuses/.test(d.message)), button.map((d) => `${d.code} ${d.message}`).join("\n"));
});

test("the render check's own codes fail a leg when it loads: markup that is not well formed, and an enabled Grip with no handle", async () => {
  const open = await errors(broken("optic/optic-panel.js", "</form>", ""));
  assert.ok(open.some((d) => d.code === "W003" && /panel's markup is not well formed/.test(d.message) && d.file === "optic/optic-panel.js"), open.map((d) => `${d.file} ${d.code} ${d.message}`).join("\n"));
  const bare = await errors(broken("optic/optic-section.js", "${handles}", ""));
  assert.ok(bare.some((d) => d.code === "W004" && /the Grip radius \[0\] is enabled/.test(d.message)), bare.map((d) => `${d.code} ${d.message}`).join("\n"));
});

test("the CLI takes --mode render, and its primer says what the render check and the fuzzer do", async () => {
  /** @type {string[]} */
  const lines = [];
  const log = console.log;
  console.log = (/** @type {unknown} */ m) => { lines.push(String(m)); };
  try { assert.equal(await main(["--mode", "render", "--help"]), EXIT.ok); } finally { console.log = log; }
  assert.match(lines.join("\n"), /calls each view's render on the snapshots/);
  assert.match(lines.join("\n"), /W… kit\/view's render check/);
});
