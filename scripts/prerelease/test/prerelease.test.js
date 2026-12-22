// The prerelease runner: which parts it runs, what the release tier changes, and that parts run at once.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { JOBS, LOW_PRIORITY, plan, report, runJobs } from "../prerelease.js";

test("the prerelease tier runs all three parts and leaves sweeps sampled, even if the caller asked for full", () => {
  const { jobs, env } = plan({ release: false, only: null, env: { WB_SWEEP: "full", PATH: "/bin" } });
  assert.deepEqual(
    jobs.map((j) => j.name),
    ["js", "rust", "doc"],
  );
  assert.equal(env.WB_SWEEP, undefined);
  assert.equal(env.PATH, "/bin");
});

test("the release tier asks every sweep for its full form", () => {
  assert.equal(plan({ release: true, only: null, env: {} }).env.WB_SWEEP, "full");
});

test("--only picks one part, and an unknown part is an error", () => {
  assert.deepEqual(plan({ release: false, only: "rust", env: {} }).jobs, [JOBS[1]]);
  assert.throws(() => plan({ release: false, only: "nope", env: {} }), /no such part/);
});

test("the rust part runs only the prerelease tests", () => {
  assert.ok(JOBS.find((j) => j.name === "rust")?.args.includes("--prerelease"));
});

test("runJobs runs the parts at once and keeps each one's output and exit code", async () => {
  const sh = (/** @type {string} */ name, /** @type {string} */ script) => ({ name, cmd: "/bin/sh", args: ["-c", script] });
  const started = Date.now();
  const outcomes = await runJobs([sh("a", "sleep 1; echo hi"), sh("b", "sleep 1; echo bad >&2; exit 3")], {}, "/");
  assert.ok(Date.now() - started < 1900, "the parts ran one after another");
  assert.deepEqual(
    outcomes.map((o) => [o.job.name, o.code, o.output]),
    [
      ["a", 0, "hi\n"],
      ["b", 3, "bad\n"],
    ],
  );
});

test("report prints a failing part's output and fails the run; a run of no parts is not a pass", () => {
  const job = { name: "rust", cmd: "x", args: [] };
  const bad = report([{ job, code: 1, output: "boom\n", seconds: 2 }], 3);
  assert.equal(bad.ok, false);
  assert.match(bad.text, /---- rust \(exit 1\) ----\nboom\n/);
  assert.match(bad.text, /prerelease: FAILED in 3\.0s/);
  assert.equal(report([{ job, code: 0, output: "", seconds: 1 }], 1).ok, true);
  assert.equal(report([], 0).ok, false);
});

test("emit writes the whole report to a pipe before the process ends, and exits with the verdict", async () => {
  const mod = new URL("../prerelease.js", import.meta.url).href;
  const file = join(mkdtempSync(join(tmpdir(), "emit-test-")), "emit.mjs");
  writeFileSync(file, `import { emit } from ${JSON.stringify(mod)};\nemit("x".repeat(5_000_000) + "\\n", false);\n`);
  const child = spawn(process.execPath, [file]);
  let bytes = 0;
  child.stdout.on("data", (d) => (bytes += d.length));
  const code = await new Promise((resolve) => child.on("close", resolve));
  assert.equal(code, 1);
  assert.equal(bytes, 5_000_001);
});

test("runJobs kills a part that runs past its time limit and says which one", async () => {
  const sh = (/** @type {string} */ name, /** @type {string} */ script) => ({ name, cmd: "/bin/sh", args: ["-c", script] });
  const started = Date.now();
  const outcomes = await runJobs([sh("slow", "sleep 300")], {}, "/", 1);
  assert.ok(Date.now() - started < 20_000);
  assert.equal(outcomes[0].code, 124);
  assert.match(outcomes[0].output, /timed out: slow after 1 s/);
});

test("runJobs runs a part and its children at low priority, so the machine stays usable", async () => {
  const sh = { name: "nice", cmd: "/bin/sh", args: ["-c", "sleep 0.2; sh -c 'ps -o nice= -p $$'"] };
  const outcomes = await runJobs([sh], { PATH: process.env.PATH }, "/");
  assert.equal(Number(outcomes[0].output), LOW_PRIORITY, outcomes[0].output);
});

test("the rust part limits how many test binaries run at once", () => {
  const rust = JOBS.find((j) => j.name === "rust");
  assert.match(rust?.args.join(" ") ?? "", /--prerelease --jobs [1-9]/);
});
