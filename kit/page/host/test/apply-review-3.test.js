// @ts-nocheck: page and run objects are generated, which TypeScript cannot follow here.
// Probes from the independent review of a08c57c on the host's side (session.setParam reads the run's note of a param
// input it logged and did not apply), with 55dc6b8 and bef68aa. Each test is a finding's reproduction or a check that
// held; a skipped one is a finding filed and not fixed, and its skip reason names it. The run's own probes are
// kit/run/test/apply-review-3.test.js. The fixture is a synth voice, neither a game nor a shader.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset } from "../load.js";
import { headless } from "../view-check.js";
import { createSession } from "../session.js";
import { hashText, MANIFEST_PATH } from "../../../package/index.js";
import { voicePackage } from "./voice-fixture.js";

const kit = (p) => new URL(`../../../${p}`, import.meta.url).href;
const env = {
  urls: { define: kit("define/index.js"), compose: kit("compose/index.js") },
  makeUrl: (text) => `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`,
  importUrl: (url) => import(url),
};
const errors = (loaded) => loaded.diagnostics.filter((d) => d.severity === "error").map((d) => `${d.code} ${d.message}`);

/**
 * A synth voice whose example reads `voices` and `cutoff` at build time (the spread it declares is five times the
 * voices): the Program refuses seven voices, and three above a cutoff of 500. Eleven voices build (the spread's max is 100 plus the voices, so the record's key changes with them)
 * and do not start: the runtime's init throws on a max of 111.
 */
async function patch() {
  const files = await voicePackage();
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
  const loaded = await loadPreset({ packages: { voice: { ...files, "voice.runtime.js": runtime, "examples/01.js": example, [MANIFEST_PATH]: `${JSON.stringify(manifest, null, 2)}\n` } }, package: "voice", example: "examples/01.js" }, env);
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
  assert.deepEqual(b.session.viewEvent(part, "wb-param", detail).map((d) => d.code), ["N017"], "behind a waiting input: the run's note");
  waiting(b, part, "cutoff", 460);
  assert.deepEqual(b.session.setParam(part, "voices", 11).map((d) => d.code), ["N017"]);
  assert.deepEqual([b.run.params(part).voices, b.run.params(part).cutoff, b.session.snapshot().parts.find((p) => p.part === part).params.voices], [2, 460, 2], "$ and the snapshot the panels read hold the build's value");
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
test("review 3-10: a Control's commit on a param, behind a waiting input of the part, that the run does not apply is not handed to the editor's write", { skip: "to file (review of a08c57c, finding B): kit/page's preview takes a param input the run logged and did not apply for one in force" }, async () => {
  const b = started(await patch());
  const part = "lead";
  b.session.pause();
  assert.deepEqual(b.session.setParam(part, "voices", 3), [], "three voices build at the cutoff of 440");
  const name = b.session.page.controls().map((c) => c.name).find((n) => n.endsWith("cutoff"));
  // with nothing waiting the run refuses before it logs, and the page skips the commit (H012): the sound half
  assert.deepEqual(b.session.control(name, { value: 600 }, { phase: "commit" }), []);
  assert.deepEqual([b.run.params(part).cutoff, b.commits.length], [440, 0], "refused when logged: not committed");
  // behind a waiting input the run logs it, does not apply it and notes N017
  waiting(b, part, "voices", 3);
  const notes = b.run.diagnostics.length;
  b.session.control(name, { value: 600 }, { phase: "commit" });
  assert.equal(b.run.params(part).cutoff, 440, "the run did not apply it");
  assert.deepEqual(b.run.diagnostics.slice(notes).map((d) => [d.code, d.param]), [["N017", "cutoff"]], "and noted it");
  assert.deepEqual(b.commits, [], "a value the run did not apply is never handed to the editor's write");
  b.session.stop();
});
