// A leg's record: the line diff a massage is measured by, the record a finished leg leaves (the hand-in, the final
// check, the metrics from a transcript and the checker's log), and a massage checked in a fresh leg of the same form.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";
import { lineDiff, recordLeg, massageOf, checkerRuns } from "../record.js";
import { leg, reference } from "../leg-fixture.js";

test("lineDiff counts the lines added and removed", () => {
  assert.deepEqual(lineDiff("a\nb\nc\n", "a\nb\nc\n"), { added: 0, removed: 0, before: 3, after: 3 });
  assert.deepEqual(lineDiff("a\nb\nc\n", "a\nx\nc\nd\n"), { added: 2, removed: 1, before: 3, after: 4 });
  assert.deepEqual(lineDiff("a\nb\n", "b\n"), { added: 0, removed: 1, before: 2, after: 1 });
});

test("a leg that did not finish is recorded with its violations, its cost and time, and what it read outside its folder", async () => {
  const wrong = (/** @type {string} */ t) => t.replace('"row", [3, 1]', '"row", [1, 3]');
  const dir = await leg("dialect", { text: wrong });
  const to = mkdtempSync(join(tmpdir(), "workbench-trial-record-"));
  try {
    const lines = [
      { type: "assistant", message: { content: [{ type: "tool_use", id: "1", name: "Read", input: { file_path: `${dir}/task.md` } }, { type: "tool_use", id: "2", name: "Bash", input: { command: "cat /Users/someone/elsewhere/notes.md" } }] } },
      { type: "result", subtype: "success", num_turns: 7, total_cost_usd: 0.42, duration_ms: 61000, duration_api_ms: 50000, usage: { input_tokens: 10, output_tokens: 20 }, result: "Difficulty 2. The layout." },
    ];
    writeFileSync(join(dir, "transcript.jsonl"), lines.map((l) => JSON.stringify(l)).join("\n") + "\n");
    writeFileSync(join(dir, "wall.txt"), "1000\n1090\n");
    writeFileSync(join(dir, "log.jsonl"), [{ time: "t1", ok: false, codes: ["B003"], problem: null }, { time: "t2", ok: false, codes: ["T341"], problem: null }].map((l) => JSON.stringify(l)).join("\n") + "\n");
    assert.deepEqual(checkerRuns(dir).map((r) => r.codes), [["B003"], ["T341"]]);
    const m = await recordLeg(dir, "dialect", "haiku", to);
    assert.deepEqual({ form: m.form, model: m.model, finished: m.finished, violations: m.violations, wallSeconds: m.wallSeconds, cost: m.cost, turns: m.turns, checkerRuns: m.checkerRuns, firstCleanRun: m.firstCleanRun, outside: m.outside },
      { form: "dialect", model: "haiku", finished: false, violations: ["T341"], wallSeconds: 90, cost: 0.42, turns: 7, checkerRuns: 2, firstCleanRun: null, outside: ["/Users/someone/elsewhere/notes.md"] });
    assert.equal(m.lines, reference("dialect").trimEnd().split("\n").length);
    for (const f of ["workbench.js", "REPORT.md", "log.jsonl", "wall.txt", "check.txt", "metrics.json", "REPLY.md", "transcript.jsonl.gz"]) assert.ok(existsSync(join(to, f)), f);
    assert.match(readFileSync(join(to, "check.txt"), "utf8"), /^workbench\.js:0: T341 the page shows [\s\S]*\n1 violations\n$/);
    assert.match(readFileSync(join(to, "REPLY.md"), "utf8"), /Difficulty 2\. The layout\./);
    assert.equal(gunzipSync(readFileSync(join(to, "transcript.jsonl.gz"))).toString("utf8").split("\n").length, 3);
    await assert.rejects(recordLeg(dir, "dialect", "haiku", to), /already holds a record/);

    // the integrator's repair: one line changed, checked in a fresh leg of the record's form
    const fixed = join(to, "fixed.js");
    writeFileSync(fixed, reference("dialect"));
    assert.deepEqual(await massageOf(to, fixed), { form: "dialect", added: 1, removed: 1, before: m.lines, after: m.lines, clean: true, violations: [] });
    assert.deepEqual(JSON.parse(readFileSync(join(to, "massage.json"), "utf8")).clean, true);
    // a repair that is itself wrong says so
    writeFileSync(fixed, wrong(reference("dialect")).replace("scale: 20", "scale: 10"));
    assert.deepEqual((await massageOf(to, fixed)).violations, ["T341", "T342"]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
    rmSync(to, { recursive: true, force: true });
  }
});

test("a leg with no transcript still records its hand-in and its final check", async () => {
  const dir = await leg("glue");
  const to = mkdtempSync(join(tmpdir(), "workbench-trial-record-"));
  try {
    const m = await recordLeg(dir, "glue", "sonnet", to);
    assert.deepEqual({ finished: m.finished, violations: m.violations, cost: m.cost, wallSeconds: m.wallSeconds, checkerRuns: m.checkerRuns }, { finished: true, violations: [], cost: null, wallSeconds: null, checkerRuns: 0 });
    assert.match(readFileSync(join(to, "check.txt"), "utf8"), /no violations\n$/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
    rmSync(to, { recursive: true, force: true });
  }
});
