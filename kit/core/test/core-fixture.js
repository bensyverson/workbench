// @ts-nocheck: reaches into the examples' loaded records.
// What the Core's tests share (no test here): a Core with no page, frames ticked by hand, on the living examples
// (examples/survey and examples/lens, neither a founding one).
import assert from "node:assert/strict";
import { createCore } from "../core.js";
import { createSession } from "../../page/host/session.js";
import { headless } from "../../page/host/view-check.js";
import { hashText } from "../../package/hash.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "../../page/host/test/examples-fixture.js";

export const GOOD = surveyGlue();
export const BROKEN = GOOD.replace(".part(log)", ".part(nope)");
export const EDITED = GOOD.replace('"reach", { value: 6', '"reach", { value: 7');
/** A shape the run cannot take as an edit, so it needs a new run. */
export const UNWIRED = GOOD.replace("    .wire(ground.out.left, log.in.left)\n", "");

export const settle = async () => { for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 0)); };

/** A core whose frames are ticked by hand, with every run it made and every notice it gave. */
export function bench(o = {}) {
  const h = headless();
  const made = [], notices = [];
  const core = createCore({
    env, requestFrame: h.requestFrame,
    createSession: (loaded, options) => { const session = createSession(loaded, options); made.push({ session, options }); return session; },
    ...o,
  });
  core.subscribe((change) => notices.push(change));
  return { core, h, made, notices, listed: (source) => core.diagnostics().filter((d) => d.source === source) };
}
export const survey = (text = GOOD) => ({ packages: surveyPackages(), glue: { path: SURVEY.glue, text } });
export async function opened(text = GOOD, o = {}) {
  const b = bench(o);
  b.core.add(survey(text));
  await b.core.open();
  return b;
}

// the rover starts at x = 20 and drives 30 m a second: from 0.5 s to 1 s it reaches 36
const EAST = { up: false, down: false, left: false, right: true };
export const test_ = (name, x) => ({ name, example: "examples/scout.js", inputs: [{ T: 0.5, in: "drive", value: EAST }], expect: [{ at: 1, state: { x } }] });
/** The rover package with these tests, its manifest changed by `change`. */
export function rover(tests, change = (m) => m) {
  const files = surveyPackages(["rover"]).rover;
  const manifest = change({ ...JSON.parse(String(files["wb-package.json"])), tests });
  const kept = Object.entries(files).filter(([path]) => !(path.endsWith(".js") && !(path in manifest.files)));
  return { ...Object.fromEntries(kept), "wb-package.json": JSON.stringify(manifest, null, 2) };
}

/** The rover's start moved: a record the rover builds anew, so its init runs again on an edit in place. */
export const MOVED = GOOD.replace("at: [20, 50]", "at: [25, 50]");
/**
 * The survey with a rover whose init throws for a start at `globalThis.roverFuse`, which a test sets: an edit the run
 * cannot rebuild by, though its text builds.
 */
export async function fused() {
  const packages = surveyPackages();
  const runtime = String(packages.rover["rover.runtime.js"]).replace("init: (record) => {", 'init: (record) => {\n    if (record.start.at[0] === globalThis.roverFuse) throw new Error("the fuse blew");');
  assert.notEqual(runtime, String(packages.rover["rover.runtime.js"]));
  const manifest = JSON.parse(String(packages.rover["wb-package.json"]));
  manifest.files["rover.runtime.js"] = await hashText(runtime);
  return { glue: { path: SURVEY.glue, text: GOOD }, packages: { ...packages, rover: { ...packages.rover, "rover.runtime.js": runtime, "wb-package.json": JSON.stringify(manifest, null, 2) } } };
}

/** Whether the run in front is still heard: a step of it is a frame notice. */
export function heard(core) {
  const seen = [];
  const off = core.subscribe((change) => seen.push(change));
  core.run.step();
  off();
  assert.ok(seen.includes("frame"), seen.join());
}

/** Everything that must not move when a write is refused. */
export const kept = ({ core }) => ({ text: core.text, canUndo: core.canUndo, canRedo: core.canRedo, run: core.run, source: core.loaded.source, load: core.loaded.diagnostics.map((d) => d.text) });
/** What `b` lists that it did not at `before`. */
export const added = (b, before) => b.core.diagnostics().filter((d) => !before.some((x) => x.text === d.text)).map((d) => [d.source, d.severity]);
