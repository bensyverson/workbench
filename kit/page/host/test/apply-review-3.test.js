// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// Probes from the independent review of a08c57c on the host's side (session.setParam reads the run's note of a param
// input it logged and did not apply), with 55dc6b8 and bef68aa. Each test is a finding's reproduction or a check that
// held; a skipped one is a finding filed and not fixed, and its skip reason names it. The run's own probes are
// kit/run/test/apply-review-3.test.js. The fixture is a synth voice, neither a game nor a shader.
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
 * A synth voice whose example reads `voices` and `cutoff` at build time (the spread it declares is five times the
 * voices): the Program refuses seven voices, and three above a cutoff of 500. Eleven voices build (the spread's max is 100 plus the voices, so the record's key changes with them)
 * and do not start: the runtime's init throws on a max of 111.
 */
async function patch(o = {}) {
  const files = await voicePackage();
  // with `wired`, the wired Control `depth` also writes its value back to the build-time param `voices`
  const ui = o.wired ? String(files["voice.ui.js"]).replace(`depth: { kind: "number", min: 0, max: 10, value: 0, label: "Depth" }`, `depth: { kind: "number", min: 0, max: 16, value: 0, label: "Depth", to: "param.voices" }`) : files["voice.ui.js"];
  if (o.wired) assert.notEqual(ui, files["voice.ui.js"], "the fixture's depth Control is where this probe expects it");
  const example = `import { voice } from "../voice.grammar.js";
const spreadOf = (n, cutoff) => {
  if (n === 7) throw new Error("seven voices do not divide the spread");
  if (n === 3 && cutoff > 500) throw new Error("three voices need a cutoff of 500 or less");
  return n * 5;
};
export default ($) => voice("lead")
  .param("voices", { value: 2, min: 1, max: 16 })
  .param("cutoff", { value: 440, min: 20, max: 2000 })
  .param("spread", { value: spreadOf($.voices, $.cutoff), min: 0, max: 100 + $.voices });
`;
  const runtime = String(files["voice.runtime.js"]).replace(`init: () => ({ depth: 0, sent: 0, tag: "" })`, `init: (r) => { if (r.params.spread && r.params.spread.max === 111) throw new Error("eleven voices do not start"); return { depth: 0, sent: 0, tag: "" }; }`);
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
  const commits = [], staged = [];
  const session = createSession(loaded, { requestFrame: h.requestFrame, onCommit: (c) => commits.push(c), onStage: (r) => staged.push(...r), onProblem: () => {} });
  session.page.unlock?.(); session.start(); h.frames(3);
  return { session, h, commits, staged, run: session.page.run };
}
/** Paused and stepped, a param input of the part stamped where the host stamps its next one waits in the log. */
function waiting(b, part, name, value) {
  b.session.step();
  b.run.input({ kind: "param", part, name, value, T: (Math.floor(b.run.seconds * 1000) + 1) / 1000 });
  assert.equal(b.run.log.inputs.at(-1).name, name, "waiting");
}

test("review 3-9 (held): a param whose record builds and does not start is refused by the judge, the event and setParam alike, with nothing waiting and behind a waiting input, and $ and the commits are as they were", async () => {
  const b = started(await patch());
  const part = "lead";
  b.session.pause();
  const detail = { param: "voices", value: 11, phase: "commit" };
  assert.deepEqual(b.session.viewJudge(part, "wb-param", detail).map((d) => d.code), ["N017"], "the judge");
  assert.deepEqual(b.session.viewEvent(part, "wb-param", detail).map((d) => d.code), ["N017"], "the event");
  assert.deepEqual(b.session.setParam(part, "voices", 11).map((d) => d.code), ["N017"], "setParam");
  assert.equal(b.run.diagnostics.filter((d) => d.code === "N017").length, 0, "refused before it was logged: no note");
  waiting(b, part, "cutoff", 450);
  assert.deepEqual(b.session.viewEvent(part, "wb-param", detail).map((d) => d.code), ["N017"], "behind a waiting input: refused by the question asked of the settled run");
  waiting(b, part, "cutoff", 460);
  assert.deepEqual(b.session.setParam(part, "voices", 11).map((d) => d.code), ["N017"]);
  // a refused call moves nothing (2026-11-29, judging an edit): the cutoff of 460 still waits, and the 450 before it was applied by the step
  assert.deepEqual([b.run.params(part).voices, b.run.params(part).cutoff, b.session.snapshot().parts.find((p) => p.part === part).params.voices], [2, 450, 2], "$ and the snapshot the panels read hold the build's value");
  assert.deepEqual(b.commits, []);
  // what must still work: a run-time-free value that builds and starts, an applied one reported as taken, behind a waiting input too
  assert.deepEqual(b.session.setParam(part, "voices", 4), []);
  waiting(b, part, "cutoff", 470);
  assert.deepEqual(b.session.viewEvent(part, "wb-param", { param: "voices", value: 5, phase: "commit" }), []);
  assert.deepEqual([b.run.params(part).voices, b.run.params(part).cutoff], [5, 470]);
  assert.deepEqual(b.commits, [{ part, to: "param.voices", value: 5 }]);
  // a value the run already holds, sent again, is taken and says nothing
  assert.deepEqual(b.session.setParam(part, "voices", 5), []);
  b.session.stop();
});

// FINDING B. a08c57c taught session.setParam to read the run's note of an input it logged and did not apply. The
// page's own senders of a param input do not: kit/page's preview (page.js, `logNow({ kind: "param", … })`) answers
// "logged" whenever the call returns, so a part-local Control's commit on `param.<name>` (and a Grip's release, which
// goes through the same function) behind a waiting input of the part hands a value the run did not apply to
// onCommit, which the editor writes into the text. The same trigger as issue 8hm9AK's finding 6 (a param wire's
// input after Step), on the other path.
test("review 3-10: a Control's commit on a param, behind a waiting input of the part, that the run does not apply is not handed to the editor's write", async () => {
  const b = started(await patch());
  const part = "lead";
  b.session.pause();
  assert.deepEqual(b.session.setParam(part, "voices", 3), [], "three voices build at the cutoff of 440");
  const name = b.session.page.controls().map((c) => c.name).find((n) => n.endsWith("cutoff"));
  // with nothing waiting the run refuses before it logs, and the page skips the commit (H012): the sound half
  assert.deepEqual(b.session.control(name, { value: 600 }, { phase: "commit" }), []);
  assert.deepEqual([b.run.params(part).cutoff, b.commits.length], [440, 0], "refused when logged: not committed");
  // behind a waiting input the run judges it on the state it would apply under, and refuses it before it is logged
  // (2026-11-29, judging an edit: until then it was logged, not applied and noted)
  waiting(b, part, "voices", 3);
  const notes = b.run.diagnostics.length, logged = b.run.log.inputs.length;
  b.session.control(name, { value: 600 }, { phase: "commit" });
  assert.equal(b.run.params(part).cutoff, 440, "the run did not apply it");
  assert.deepEqual([b.run.diagnostics.length, b.run.log.inputs.length], [notes, logged], "nothing logged, nothing noted");
  assert.deepEqual(b.commits, [], "a value the run did not apply is never handed to the editor's write");
  b.session.stop();
});

// FINDING B, the half suspected by trace: a wired Control's commit on a param logs no param input (the Control's own
// record goes down its wire), so the page checks the value itself before it hands the commit over (PREVIEW.CHECK). It
// called the host's build and never started the record, so a value whose record builds and does not start was
// handed to the editor's write, where the run answers N017 for the same value.
test("17VQjR B: a wired Control's commit on a build-time param whose record builds and does not start is not handed to the editor's write, and one that starts is", async () => {
  const b = started(await patch({ wired: true }));
  const part = "lead";
  b.session.pause();
  const name = b.session.page.controls().map((c) => c.name).find((n) => n.endsWith("depth"));
  assert.equal(b.run.refusal({ kind: "param", part, name: "voices", value: 11 })?.diagnostics[0].code, "N017", "the run's own answer for the value");
  assert.deepEqual(b.session.control(name, { value: 11 }, { phase: "commit" }), []);
  assert.deepEqual(b.commits, [], "eleven voices build and do not start");
  assert.deepEqual(b.session.page.diagnostics.filter((d) => d.code === "H012").map((d) => /does not start/.test(d.message)), [true], "said once, with the run's reason");
  assert.deepEqual(b.session.control(name, { value: 7 }, { phase: "commit" }), []);
  assert.deepEqual(b.commits, [], "seven voices do not build");
  // what must still work: a value that builds and starts commits, and the Control's own record still plays
  assert.deepEqual(b.session.control(name, { value: 4 }, { phase: "commit" }), []);
  assert.deepEqual(b.commits, [{ part, to: "param.voices", value: 4 }]);
  assert.equal(b.run.log.inputs.filter((e) => e.kind === "control").length, 3, "each record was logged as the page's input");
  assert.deepEqual(b.run.diagnostics.filter((d) => d.severity === "error"), [], "the run notes nothing: the check logs no param input");
  b.session.stop();
});

// FINDING D. What setParam answers is about its own input. One call can apply other inputs that waited in the log, and
// each of those is noted. Since 2026-11-29 (judging an edit) the run refuses an edit it would not apply before it logs
// it, and the refused call applies nothing, so what waited is noted by the next call that is taken; setParam's reading
// of the run's note is for a run made from a log (kit/page/test/set-param-note.test.js).
test("17VQjR D: setParam answers about its own input alone: not another param's note at the same stamp, and not the same param's at an earlier one", async () => {
  const part = "lead";
  /** The stamp the host's next input takes, and one inside the millisecond before it. */
  const stamps = (b) => { const next = (Math.floor(b.run.seconds * 1000) + 1) / 1000; return { next, before: b.run.seconds + (next - b.run.seconds) / 2 }; };
  // another param's note at the same stamp: eleven voices, logged behind a waiting input, do not start
  {
    const b = started(await patch());
    b.session.pause();
    assert.deepEqual(b.session.setParam(part, "voices", 3), []);
    b.session.step();
    const { next } = stamps(b);
    b.run.input({ kind: "param", part, name: "cutoff", value: 450, T: next });
    b.run.input({ kind: "param", part, name: "voices", value: 11, T: next });
    const notes = b.run.diagnostics.length;
    const said = b.session.setParam(part, "cutoff", 600);
    assert.deepEqual(said.map((d) => [d.code, /does not build with 600/.test(d.message)]), [["N017", true]], "its own refusal only");
    assert.deepEqual([b.run.diagnostics.length, b.run.params(part).voices, b.run.params(part).cutoff], [notes, 3, 440], "the refused call applied nothing");
    assert.deepEqual(b.session.setParam(part, "cutoff", 460), [], "taken: the note is another param's");
    assert.deepEqual(b.run.diagnostics.slice(notes).map((d) => [d.code, d.param]), [["N017", "voices"]]);
    assert.deepEqual([b.run.params(part).voices, b.run.params(part).cutoff], [3, 460]);
    b.session.stop();
  }
  // the same param's note at an earlier stamp: a cutoff of 600, logged behind a waiting input, does not build
  {
    const b = started(await patch());
    b.session.pause();
    assert.deepEqual(b.session.setParam(part, "voices", 3), []);
    b.session.step();
    const { before } = stamps(b);
    b.run.input({ kind: "param", part, name: "cutoff", value: 450, T: before });
    b.run.input({ kind: "param", part, name: "cutoff", value: 600, T: before });
    const notes = b.run.diagnostics.length;
    const said = b.session.setParam(part, "cutoff", 700);
    assert.deepEqual(said.map((d) => [d.code, /does not build with 700/.test(d.message)]), [["N017", true]], "its own refusal only");
    assert.deepEqual([b.run.diagnostics.length, b.run.params(part).cutoff], [notes, 440], "the refused call applied nothing");
    assert.deepEqual(b.session.setParam(part, "cutoff", 460), [], "taken: the note is the same param's, at an earlier stamp");
    assert.deepEqual(b.run.diagnostics.slice(notes).map((d) => [d.code, d.param]), [["N017", "cutoff"]]);
    assert.equal(b.run.params(part).cutoff, 460);
    b.session.stop();
  }
});
