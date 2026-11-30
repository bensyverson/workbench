// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// A glue's rebuild, which the one judge relies on: a glue has no params, so no part it builds reads one at build time,
// its host build answers the same record whatever params it is handed, and a wired Control's commit on a glue part's
// param is answered by the run alone. The page's own build call for such a commit, gone since 2026-11-29, could refuse
// nothing there.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadWorkbench } from "../../../core/load.js";
import { headless } from "../view-check.js";
import { createSession } from "../session.js";
import { needsRebuild } from "../../../define/params.js";
import { partKey } from "../../../build/index.js";
import { hashText, MANIFEST_PATH } from "../../../package/index.js";
import { voicePackage } from "./voice-fixture.js";
import { env, survey } from "./examples-fixture.js";

const errors = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);

/** A synth voice in a glue, its wired Control `depth` writing its value to the glue part's param `voices`. */
async function glued() {
  const files = await voicePackage();
  const ui = String(files["voice.ui.js"]).replace(`depth: { kind: "number", min: 0, max: 10, value: 0, label: "Depth" }`, `depth: { kind: "number", min: 0, max: 16, value: 0, label: "Depth", to: "param.voices" }`);
  assert.notEqual(ui, files["voice.ui.js"], "the fixture's depth Control is where this test expects it");
  const manifest = JSON.parse(String(files[MANIFEST_PATH]));
  manifest.files["voice.ui.js"] = await hashText(ui);
  const text = `import { workbench, page } from "kit/workbench";
import { voice } from "voice";
export default () => {
  const lead = voice("lead").param("voices", { value: 2, min: 1, max: 12 }).param("cutoff", { value: 440, min: 20, max: 2000 });
  return workbench("choir").part(lead).wire(page.out.depth, lead.in.depth).show(lead);
};
`;
  const loaded = await loadWorkbench({ packages: { voice: { ...files, "voice.ui.js": ui, [MANIFEST_PATH]: `${JSON.stringify(manifest, null, 2)}\n` } }, glue: { path: "workbench.js", text } }, env);
  assert.deepEqual(errors(loaded), []);
  return loaded;
}

test("no part a glue builds reads a param at build time, and a glue's rebuild gives the same record whatever params it is handed", async () => {
  for (const loaded of [await glued(), await survey()]) {
    for (const part of loaded.composed.parts.filter((p) => p.name !== "page")) {
      const names = Object.keys(part.record.params ?? {});
      assert.equal(needsRebuild(part.record, names), false, `${part.name}: ${names}`);
      const wild = Object.fromEntries(names.map((n) => [n, -12345]));
      const key = (record) => partKey({ package: null, record });
      assert.equal(key(loaded.rebuild(part.name, wild)), key(loaded.rebuild(part.name, {})), part.name);
      assert.equal(key(loaded.rebuild(part.name, wild)), key(part.record), part.name);
    }
  }
});

test("a wired Control's commit on a glue part's param is answered by the run alone: no build is called, a value the param takes is committed and one it does not is not", async () => {
  const loaded = await glued();
  let calls = 0;
  const rebuild = loaded.rebuild;
  loaded.rebuild = (...args) => { calls++; return rebuild(...args); };
  const h = headless(), commits = [];
  const session = createSession(loaded, { requestFrame: h.requestFrame, onCommit: (c) => commits.push(c), onStage: () => {}, onProblem: () => {} });
  session.page.unlock?.(); session.start(); h.frames(3); session.pause();
  const depth = session.page.controls().map((c) => c.name).find((n) => n.endsWith("depth"));
  assert.deepEqual(session.control(depth, { value: 4 }, { phase: "commit" }), []);
  assert.deepEqual(commits, [{ part: "lead", to: "param.voices", value: 4 }]);
  // 14 is inside the Control's own range (0 to 16) and outside the param's (1 to 12)
  assert.deepEqual(session.control(depth, { value: 14 }, { phase: "commit" }), []);
  assert.equal(commits.length, 1);
  assert.equal(session.page.diagnostics.filter((d) => d.code === "H012").length, 1);
  assert.equal(calls, 0, "no build");
  session.stop();
});
