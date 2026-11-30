// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// Probes from the fresh verification of cc416e0 on the host's side: every sender of a param input the host commits by
// (session.setParam, a part-local Control's commit, a wired Control's commit) is asked with a value whose record builds
// and does not start, with nothing waiting and behind a waiting input of the part, and then, for over-blocking, with
// values the run takes. The fixture is a synth voice, as in apply-review-3.test.js; neither a game nor a shader. No
// fixture has a Grip on a build-time param (examples/render/pins has one on the run-time `tilt`), so a Grip's release,
// which goes through the same page.js `preview` as a Control's commit, is not driven here.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset } from "../../../core/load.js";
import { headless } from "../view-check.js";
import { createSession } from "../session.js";
import { hashText, MANIFEST_PATH } from "../../../package/index.js";
import { voicePackage } from "./voice-fixture.js";
import { renderDiagnostics } from "../view-check.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), workbench: kit("workbench/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
  renderCheck: renderDiagnostics,
};
const errors = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);

/**
 * A synth voice whose example reads `voices` and `cutoff` at build time: seven voices do not build; the spread's max is
 * 100 plus the voices, plus 100 more at a cutoff of 1234, and a max of 111 or over does not start (eleven voices, or a
 * cutoff of 1234). With `wired`, the wired Control `depth` writes `param.voices`.
 */
async function patch(o = {}) {
  const files = await voicePackage();
  const ui = o.wired ? String(files["voice.ui.js"]).replace(`depth: { kind: "number", min: 0, max: 10, value: 0, label: "Depth" }`, `depth: { kind: "number", min: 0, max: 16, value: 0, label: "Depth", to: "param.voices" }`) : files["voice.ui.js"];
  if (o.wired) assert.notEqual(ui, files["voice.ui.js"], "the fixture's depth Control is where this probe expects it");
  const example = `import { voice } from "../voice.grammar.js";
const spreadOf = (n) => {
  if (n === 7) throw new Error("seven voices do not divide the spread");
  return n * 5;
};
export default ($) => voice("lead")
  .param("voices", { value: 2, min: 1, max: 16 })
  .param("cutoff", { value: 440, min: 20, max: 2000 })
  .param("spread", { value: spreadOf($.voices), min: 0, max: 100 + $.voices + ($.cutoff === 1234 ? 100 : 0) });
`;
  const runtime = String(files["voice.runtime.js"]).replace(`init: () => ({ depth: 0, sent: 0, tag: "" })`, `init: (r) => { if (r.params.spread && r.params.spread.max >= 111) throw new Error("that spread does not start"); return { depth: 0, sent: 0, tag: "" }; }`);
  assert.notEqual(runtime, files["voice.runtime.js"], "the fixture's init is where this probe expects it");
  const manifest = JSON.parse(String(files[MANIFEST_PATH]));
  manifest.examples = ["examples/01.js"];
  manifest.files["examples/01.js"] = await hashText(example);
  manifest.files["voice.runtime.js"] = await hashText(runtime);
  manifest.files["voice.ui.js"] = await hashText(ui);
  const loaded = await loadPreset({ packages: { voice: { ...files, "voice.ui.js": ui, "voice.runtime.js": runtime, "examples/01.js": example, [MANIFEST_PATH]: `${JSON.stringify(manifest, null, 2)}\n` } }, package: "voice", example: "examples/01.js" }, env);
  assert.deepEqual(errors(loaded), []);
  return loaded;
}
function started(loaded) {
  const h = headless();
  const commits = [];
  const session = createSession(loaded, { requestFrame: h.requestFrame, onCommit: (c) => commits.push(c), onStage: () => {}, onProblem: () => {} });
  session.page.unlock?.(); session.start(); h.frames(3);
  session.pause();
  return { session, h, commits, run: session.page.run, part: "lead" };
}
/** A param input of the part stamped where the host stamps its next one waits in the log (the paused run, stepped). */
function waiting(b, name, value) {
  b.session.step();
  b.run.input({ kind: "param", part: b.part, name, value, T: (Math.floor(b.run.seconds * 1000) + 1) / 1000 });
  assert.equal(b.run.log.inputs.at(-1).name, name, "waiting");
}
const control = (b, suffix) => b.session.page.controls().map((c) => c.name).find((n) => n.endsWith(suffix));
const heldValues = (b) => [b.run.params(b.part).voices, b.run.params(b.part).cutoff, b.session.snapshot().parts.find((p) => p.part === b.part).params.cutoff];

// A cutoff of 1234 builds (a spread whose max is over 111) and does not start. The sender, then whether another input
// of the part waits first.
const SENDERS = {
  "session.setParam": (b) => b.session.setParam(b.part, "cutoff", 1234).map((d) => d.code),
  "a part-local Control's commit": (b) => b.session.control(control(b, "cutoff"), { value: 1234 }, { phase: "commit" }),
  "a part-local Control's preview": (b) => b.session.control(control(b, "cutoff"), { value: 1234 }, { phase: "preview" }),
};
for (const [what, send] of Object.entries(SENDERS)) {
  for (const behind of [false, true]) {
    test(`verify4 5: ${what}, with a value whose record builds and does not start, ${behind ? "behind a waiting input of the part" : "with nothing waiting"}: not reported applied, never committed, never in $; the next legitimate value is taken and committed`, async () => {
      const b = started(await patch());
      if (behind) waiting(b, "voices", 5);
      const before = heldValues(b);
      const said = send(b);
      if (what === "session.setParam") assert.deepEqual(said, ["N017"], "refused to its caller");
      assert.deepEqual(b.commits, [], "nothing handed to the editor's write");
      assert.deepEqual(heldValues(b).slice(1), before.slice(1), "$ and the snapshot hold the build's cutoff");
      assert.equal(b.run.params(b.part).cutoff, 440);
      assert.equal(b.run.state(b.part) !== null, true, "the part still runs");
      const noted = b.run.diagnostics.filter((d) => d.severity === "error");
      assert.ok(noted.every((d) => d.code === "N017"), JSON.stringify(noted.map((d) => d.code)));
      // over-blocking: right after the refusal, the same param, another param and a Control's own commit all apply
      assert.deepEqual(b.session.setParam(b.part, "cutoff", 600), [], "the same param, a value the run takes");
      assert.equal(b.run.params(b.part).cutoff, 600);
      assert.deepEqual(b.session.setParam(b.part, "voices", 4), [], "another param");
      assert.equal(b.run.params(b.part).voices, 4);
      if (behind) waiting(b, "voices", 6);
      const notes = b.run.diagnostics.length;
      assert.deepEqual(b.session.control(control(b, "cutoff"), { value: 700 }, { phase: "commit" }), []);
      assert.equal(b.run.params(b.part).cutoff, 700);
      assert.deepEqual(b.commits.at(-1), { part: b.part, to: "param.cutoff", value: 700 }, "a value the run took is committed");
      assert.deepEqual(b.run.diagnostics.slice(notes), [], "no note");
      b.session.stop();
    });
  }
}

for (const behind of [false, true]) {
  test(`verify4 5: a wired Control's commit, with a value whose record builds and does not start, ${behind ? "behind a waiting input of the part" : "with nothing waiting"}: not committed; a value that starts is, after it`, async () => {
    const b = started(await patch({ wired: true }));
    const name = control(b, "depth");
    if (behind) waiting(b, "cutoff", 450);
    // the one judge, asked of the settled run: the same answer with an input waiting (until 2026-11-29, null there)
    assert.equal(b.run.refusal({ kind: "param", part: b.part, name: "voices", value: 11 })?.diagnostics[0].code ?? null, "N017");
    assert.deepEqual(b.session.control(name, { value: 11 }, { phase: "commit" }), []);
    assert.deepEqual(b.commits, [], `behind: ${behind}`);
    assert.deepEqual(b.session.control(name, { value: 7 }, { phase: "commit" }), []);
    assert.deepEqual(b.commits, [], `seven do not build, behind: ${behind}`);
    assert.deepEqual(b.session.control(name, { value: 4 }, { phase: "commit" }), []);
    assert.deepEqual(b.commits, [{ part: b.part, to: "param.voices", value: 4 }], `behind: ${behind}`);
    assert.ok(b.session.page.diagnostics.filter((d) => d.code === "H012").length >= 1, "a refusal is said");
    b.session.stop();
  });
}

test("verify4 5: a wired Control's commit of a value the run takes behind a waiting input of the part, one whose waiting input is itself refused when it applies, is committed and noted nowhere", async () => {
  const b = started(await patch({ wired: true }));
  const name = control(b, "depth");
  // the waiting input does not start (eleven voices): it will be noted when it applies, and must not stop this one
  waiting(b, "cutoff", 450);
  b.run.input({ kind: "param", part: b.part, name: "voices", value: 11, T: b.run.log.inputs.at(-1).T });
  assert.deepEqual(b.session.control(name, { value: 5 }, { phase: "commit" }), []);
  assert.deepEqual(b.commits, [{ part: b.part, to: "param.voices", value: 5 }]);
  b.session.stop();
});

test("verify4 5: setParam reports as applied exactly what the run holds, over a sweep of values and waiting inputs; and what it refuses the run does not hold", async () => {
  const b = started(await patch());
  const values = [3, 7, 11, 4, 4, 16, 1, 11, 5];
  for (const [k, v] of values.entries()) {
    if (k % 3 === 1) waiting(b, "cutoff", 400 + k);
    const said = b.session.setParam(b.part, "voices", v);
    const held = b.run.params(b.part).voices;
    if (said.length) assert.notEqual(held, v, `refused ${v} but the run holds it`);
    else assert.equal(held, v, `reported ${v} applied but the run holds ${held}`);
    assert.deepEqual(said.map((d) => d.code).filter((c) => c !== "N017"), [], String(v));
    // the part is never running under a build made without $
    assert.equal(b.run.params(b.part).voices, held);
  }
  assert.deepEqual(b.commits, [], "setParam commits nothing itself");
  b.session.stop();
});

// The judging-an-edit draft's H rows: what a view's judge answers, its event does, with an input waiting or not.
for (const behind of [false, true]) {
  test(`judge H: session.viewJudge and session.viewEvent agree on a wb-param ${behind ? "behind a waiting input of the part" : "with nothing waiting"}, and the question changes nothing`, async () => {
    for (const [value, codes] of [[11, ["N017"]], [7, ["N017"]], [5, []]]) {
      const b = started(await patch());
      if (behind) waiting(b, "cutoff", 450);
      const detail = { param: "voices", value, phase: "commit" };
      const before = JSON.stringify([b.run.record(), b.run.params(b.part), b.run.diagnostics, b.run.jumps]);
      assert.deepEqual(b.session.viewJudge(b.part, "wb-param", detail).map((d) => d.code), codes, `the judge, ${value}`);
      assert.equal(JSON.stringify([b.run.record(), b.run.params(b.part), b.run.diagnostics, b.run.jumps]), before, "asked, not moved");
      assert.deepEqual(b.session.viewEvent(b.part, "wb-param", detail).map((d) => d.code), codes, `the event, ${value}`);
      assert.deepEqual(b.commits, codes.length ? [] : [{ part: b.part, to: "param.voices", value }]);
      b.session.stop();
    }
  });
}
