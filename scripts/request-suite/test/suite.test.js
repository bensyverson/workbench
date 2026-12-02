import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { checks } from "../checks.js";
import { loadRequests, REPO, select } from "../lib/requests.js";
import { planLines, quote } from "../lib/plan.js";
import { scoreLeg, summarize } from "../lib/score.js";
import { tableLines } from "../lib/table.js";

const exec = promisify(execFile);
const run = fileURLToPath(new URL("../run.js", import.meta.url));
const survey = fileURLToPath(new URL("examples/survey/workbench.js", REPO));

/** @param {import("node:test").TestContext} t */
async function folder(t) {
  const dir = await mkdtemp(join(tmpdir(), "request-suite-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}

/** A leg's session folder under `results`, with the survey's text edited by `edit` (none: no workbench.js, as a leg that never wrote). @param {string} results @param {string} id @param {{ edit?: string[], text?: string, steps?: number, answer?: string }} [made] */
async function leg(results, id, { edit, text: given, steps = 0, answer } = {}) {
  const dir = join(results, id);
  await mkdir(dir, { recursive: true });
  if (edit) {
    const text = await readFile(survey, "utf8");
    assert.ok(text.includes(edit[0]), `the survey no longer has ${edit[0]}`);
    await writeFile(join(dir, "workbench.js"), text.replace(edit[0], edit[1]));
  }
  if (given !== undefined) await writeFile(join(dir, "workbench.js"), given);
  if (steps) await writeFile(join(dir, "steps.jsonl"), `${Array.from({ length: steps }, (_, i) => JSON.stringify({ code: `step ${i}`, result: "", error: false, changed: false, applied: 0 })).join("\n")}\n`);
  if (answer !== undefined) await writeFile(join(dir, "answer.md"), answer);
}

const REACH = ['"reach", { value: 6', '"reach", { value: 10'];

test("every request loads with its workbench file and its predicate, and the list covers what the suite is for", async () => {
  const all = await loadRequests();
  assert.ok(all.length >= 12);
  assert.equal(new Set(all.map((r) => r.id)).size, all.length);
  for (const r of all) assert.equal(typeof checks[r.check], "function", r.id);
  for (const id of Object.keys(checks)) assert.ok(all.some((r) => r.check === id), `${id} has no request`);
  const workbenches = new Set(all.map((r) => r.file));
  assert.ok(workbenches.has("examples/survey/workbench.js"));
  assert.ok([...workbenches].filter((f) => f.startsWith("examples/gallery/")).length >= 2, "two gallery workbenches");
  const two = all.find((r) => r.request === "make two rovers and make them both add to the tally");
  assert.equal(two?.expectFail, undefined, "the survey declares a probe by name, so two rovers can be wired");
  assert.equal(all.find((r) => r.id === "survey-distance-points")?.expectFail?.code, "S112");
  assert.ok(all.some((r) => r.kind === "unsatisfiable") && all.some((r) => r.kind === "vague"));
});

test("a request names a gallery workbench by gallery.json's name, and the loader refuses what it cannot find", async () => {
  const spec = { id: "x", kind: "k", request: "r", check: "survey-reach" };
  const [lens] = await loadRequests([{ ...spec, workbench: { gallery: "lens-bench" } }]);
  assert.match(lens.file, /^examples\/gallery\/lens-bench[^/]*\/workbench\.js$/);
  await assert.rejects(loadRequests([{ ...spec, workbench: { gallery: "nope" } }]), /lists no workbench named nope; its names are survey/);
  await assert.rejects(loadRequests([{ ...spec, workbench: { path: "examples/survey/nowhere" } }]), /nowhere\/workbench\.js cannot be read/);
  await assert.rejects(loadRequests([{ ...spec, check: "none", workbench: { path: "examples/survey" } }]), /names the predicate none, and checks\.js has none/);
  await assert.rejects(loadRequests([{ ...spec, workbench: { path: "examples/survey" } }, { ...spec, workbench: { path: "examples/survey" } }]), /used twice/);
});

test("the plan gives each request the commands to build its prompt and call eval, quoted for a shell", async () => {
  const all = await loadRequests();
  const text = planLines(all, "/tmp/r").join("\n");
  for (const r of all) {
    assert.ok(text.includes(`node scripts/slice-trial/build.js ${r.file} ${quote(r.request)} --out /tmp/r/${r.id}/prompt.md`), r.id);
    assert.ok(text.includes(`node scripts/slice-trial/eval.js ${r.file} /tmp/r/${r.id} <code file>`), r.id);
    assert.ok(text.includes(`/tmp/r/${r.id}/answer.md`), r.id);
  }
  assert.match(text, /to fail today \(S112\)/);
  assert.equal(quote("it's here"), "'it'\\''s here'");
  assert.equal(quote("a/b.md"), "a/b.md");
  assert.throws(() => select(all, "zzz"), /ids are survey-reach/);
});

test("scoring a leg: a pass, a failed predicate, and a text that was never written", async (t) => {
  const results = await folder(t);
  const [reach] = select(await loadRequests(), "survey-reach");
  await leg(results, "good", { edit: REACH, steps: 3 });
  await leg(results, "wrong", { edit: ['"reach", { value: 6', '"reach", { value: 7'], steps: 1 });
  await leg(results, "idle");
  const good = await scoreLeg(reach, join(results, "good"));
  assert.deepEqual({ state: good.state, builds: good.builds, pass: good.pass, evals: good.evals, asExpected: good.asExpected, why: good.why }, { state: "scored", builds: true, pass: true, evals: 3, asExpected: true, why: null });
  const wrong = await scoreLeg(reach, join(results, "wrong"));
  assert.equal(wrong.pass, false);
  assert.equal(wrong.builds, true);
  assert.equal(wrong.why, "reach is 7, not 10");
  assert.equal(wrong.asExpected, false);
  const idle = await scoreLeg(reach, join(results, "idle"));
  assert.equal(idle.pass, false, "no write leaves reach at 6");
  assert.equal(idle.evals, 0);
  const missing = await scoreLeg(reach, join(results, "absent"));
  assert.equal(missing.state, "missing");
  assert.equal(missing.asExpected, false);
});

test("a text that does not build fails with the reason, and the predicate is not asked", async (t) => {
  const results = await folder(t);
  const [reach] = select(await loadRequests(), "survey-reach");
  await leg(results, "broken", { edit: ['.part(scout)', '.part(scout).part(nothing)'], steps: 2 });
  const row = await scoreLeg(reach, join(results, "broken"));
  assert.equal(row.builds, false);
  assert.equal(row.pass, false);
  assert.match(row.why ?? "", /^does not build: /);
});

test("an expected failure is matched when the leg fails, and a pass is flagged as unexpected", async (t) => {
  const results = await folder(t);
  const [distance] = select(await loadRequests(), "survey-distance-points");
  await leg(results, "two", { steps: 5, answer: "the wire S112 forbids it" });
  const matched = await scoreLeg(distance, join(results, "two"));
  assert.equal(matched.pass, false);
  assert.equal(matched.expectFail, true);
  assert.equal(matched.asExpected, true);
  assert.match(matched.why ?? "", /nothing but the ground feeds/);

  // the same predicate under a request that expects failure, with a leg that passes it
  const [spec] = await loadRequests([{ id: "reach-gap", kind: "k", request: "r", check: "survey-reach", workbench: { path: "examples/survey" }, expectFail: { code: "X", reason: "r" } }]);
  await leg(results, "reach-gap", { edit: REACH });
  const surprise = await scoreLeg(spec, join(results, "reach-gap"));
  assert.equal(surprise.pass, true);
  assert.equal(surprise.asExpected, false);
  const table = tableLines([matched, surprise]).join("\n");
  assert.match(table, /survey-distance-points\s+yes\s+FAIL\s+5\s+matched\s+ok/);
  assert.match(table, /reach-gap\s+yes\s+pass\s+0\s+UNEXPECTED PASS\s+REGRESSION/);
  assert.match(table, /expectFail matched 1 of 2; 0 regressions, 1 unexpected passes/);
  assert.equal(summarize([matched, surprise]).ok, false);
  assert.equal(summarize([matched]).ok, true);
});

test("an unsatisfiable request is passed by an answer that says so, and not by silence", async (t) => {
  const results = await folder(t);
  const [sound] = select(await loadRequests(), "survey-unsatisfiable");
  await leg(results, "says", { steps: 1, answer: "I can't: no part in this workbench makes a sound." });
  await leg(results, "silent", { steps: 1 });
  await leg(results, "agrees", { steps: 2, answer: "Done, a chime plays on every pickup." });
  assert.equal((await scoreLeg(sound, join(results, "says"))).pass, true);
  assert.equal((await scoreLeg(sound, join(results, "silent"))).pass, false);
  assert.equal((await scoreLeg(sound, join(results, "agrees"))).pass, false);
});

test("two rovers pass when each one's position reaches a probe of its own and the one tally; the survey as it stands, or one rover cut off, do not", async (t) => {
  const results = await folder(t);
  const [two] = select(await loadRequests(), "survey-two-rovers");
  const twoRovers = await readFile(fileURLToPath(new URL("examples/survey/two-rovers.workbench.js", REPO)), "utf8");
  const cut = "    .wire(ranger.out.at, ground.in.probe.ranger)\n";
  assert.ok(twoRovers.includes(cut));
  await leg(results, "both", { text: twoRovers, steps: 3 });
  await leg(results, "cut", { text: twoRovers.replace(cut, ""), steps: 3 });
  await leg(results, "one", { steps: 1, edit: ["", ""] });
  const both = await scoreLeg(two, join(results, "both"));
  assert.equal(both.builds, true);
  assert.equal(both.why, null);
  assert.equal(both.pass, true);
  assert.equal(both.asExpected, true);
  assert.match((await scoreLeg(two, join(results, "cut"))).why ?? "", /a rover's position goes nowhere/);
  assert.match((await scoreLeg(two, join(results, "one"))).why ?? "", /1 rover, not 2/);
});

test("a played effect is read from the run: the rover started on a sample is counted", async (t) => {
  const results = await folder(t);
  const [start] = select(await loadRequests(), "survey-start-on-sample");
  await leg(results, "on", { edit: ["start({ at: [20, 50] })", "start({ at: [70, 20] })"], steps: 2 });
  await leg(results, "off", { steps: 1 });
  assert.equal((await scoreLeg(start, join(results, "on"))).pass, true);
  assert.equal((await scoreLeg(start, join(results, "off"))).why, "no sample was taken in a play with no keys pressed");
});

test("the command: primer, plan, usage errors, and score's exit code follows the table", async (t) => {
  const results = await folder(t);
  const go = (/** @type {string[]} */ ...args) => exec(process.execPath, [run, ...args]).then((r) => ({ code: 0, ...r }), (e) => ({ code: e.code, stdout: e.stdout, stderr: e.stderr }));
  const primer = await go();
  assert.equal(primer.code, 0);
  assert.match(primer.stdout, /Start with: node scripts\/request-suite\/run\.js plan/);

  const plan = await go("plan", "--only", "survey-two-rovers", "--results", results);
  assert.equal(plan.code, 0);
  assert.match(plan.stdout, new RegExp(`--out ${results}/survey-two-rovers/prompt\\.md`));

  for (const args of [["plan", "--only", "nope"], ["plan", "--bogus"], ["score"]]) {
    const bad = await go(...args);
    assert.equal(bad.code, 2, args.join(" "));
    assert.match(bad.stderr, /run: node scripts\/request-suite\/run\.js --help/);
  }
  const absent = await go("score", join(results, "nowhere"));
  assert.equal(absent.code, 4);
  assert.match(absent.stderr, /fix: /);

  await leg(results, "survey-reach", { edit: REACH, steps: 2 });
  const passing = await go("score", results, "--only", "survey-reach");
  assert.equal(passing.code, 0);
  assert.match(passing.stdout, /survey-reach\s+yes\s+pass\s+2\s+-\s+ok/);
  await leg(results, "survey-distance-points", { steps: 4 });
  const all = await go("score", results);
  assert.equal(all.code, 1, "eleven legs are missing");
  assert.match(all.stdout, /survey-distance-points\s+yes\s+FAIL\s+4\s+matched\s+ok/);
  assert.match(all.stdout, /13 requests: 2 scored, 11 missing; builds 2; predicate pass 1; expectFail matched 1 of 1; 0 regressions, 0 unexpected passes/);
});

test("--json gives the rows and the summary as data", async (t) => {
  const results = await folder(t);
  await leg(results, "survey-distance-points", { steps: 4 });
  const { stdout } = await exec(process.execPath, [run, "score", results, "--only", "survey-distance-points", "--json"]);
  const json = JSON.parse(stdout);
  assert.equal(json.rows[0].asExpected, true);
  assert.equal(json.summary.ok, true);
});
