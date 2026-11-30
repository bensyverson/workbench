// The wb command, driven as an agent drives it: its bytes and its exit status, on copies in a temporary folder.

import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile, spawn } from "node:child_process";
import { mkdtempSync, writeFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { duoDir, SECOND_PUSH } from "./fixture.js";

const WB = fileURLToPath(new URL("../wb.js", import.meta.url));

/**
 * @param {string[]} args @param {string} [cwd]
 * @returns {Promise<{ status: number, stdout: string, stderr: string }>}
 */
const wb = (args, cwd = tmpdir()) => new Promise((resolve) => {
  execFile(process.execPath, [WB, ...args], { cwd, timeout: 30_000 }, (error, stdout, stderr) => resolve({ status: error ? Number(/** @type {any} */ (error).code) : 0, stdout, stderr }));
});

describe("wb", { concurrency: true }, () => {
  test("a bare wb is a primer: what it is, the verbs by class, the first command; no other verb is listed", async () => {
    const r = await wb([]);
    assert.equal(r.status, 0);
    assert.equal(r.stderr, "");
    assert.match(r.stdout, /^wb: /);
    assert.match(r.stdout, /^Help\b/m);
    assert.match(r.stdout, /^Act\b/m);
    assert.match(r.stdout, /wb run <glue>\.js/);
    for (const verb of ["wb show <target>", "wb check <target>", "wb help <topic or CODE>"]) assert.ok(r.stdout.includes(verb), verb);
    assert.doesNotMatch(r.stdout, /\bwb (why|test|fuzz|replay|shot|recipes|version)\b/);
    assert.equal((await wb(["--help"])).stdout, r.stdout);
  });

  test("wb run --help needs no target, and gives the flags, one example and the exit codes", async () => {
    const r = await wb(["run", "--help"]);
    assert.equal(r.status, 0);
    for (const text of ["--for <seconds>", "--seed <n>", "--json", "--wall-guard <seconds>", "wb run duo.js", "Exit"]) assert.ok(r.stdout.includes(text), text);
    assert.doesNotMatch(r.stdout, /--browser|--inputs|--trace|--record/);
    assert.equal((await wb(["run", "missing.js", "--help"])).stdout, r.stdout);
  });

  test("a second push past max prints N002 and exits 1, and nothing is written", async () => {
    const dir = await duoDir({ keys: [SECOND_PUSH] });
    const before = readdirSync(dir, { recursive: true });
    const r = await wb(["run", "duo.js"], dir);
    assert.equal(r.status, 1, r.stderr);
    assert.equal(r.stderr, "");
    assert.match(r.stdout, /^keys\/keys\.runtime\.js:7: N002 seq at T=5\/4: part 'seq': events\.played: 2 records.*\n  fix: push at most 1 a step, or raise events\.out\.played in the runtime$/m);
    assert.match(r.stdout, /^stopped {3}seq {4}at T=5\/4 {2}N002$/m);
    assert.match(r.stdout, /\nplayed 4 s, seed 0, no inputs: 1 error, 3 views not run\n$/);
    assert.deepEqual(readdirSync(dir, { recursive: true }), before);
    rmSync(dir, { recursive: true });
  });

  test("--json is the envelope on one line; --for and --seed are what it played", async () => {
    const dir = await duoDir({ keys: [SECOND_PUSH] });
    const r = await wb(["run", join(dir, "duo.js"), "--json", "--for", "1", "--seed=7"]);
    assert.equal(r.status, 0, r.stderr);
    assert.equal(r.stdout.trimEnd().split("\n").length, 1);
    const out = JSON.parse(r.stdout);
    assert.equal(out.ok, true);
    assert.deepEqual(out.result.played, { seconds: 1, of: 1, seed: 7, inputs: 0, cut: null });
    assert.deepEqual(out.result.diagnostics, []);
    assert.deepEqual(out.warnings, []);
    rmSync(dir, { recursive: true });
  });

  test("a package that logs writes to stderr, not into the rows", async () => {
    const dir = await duoDir({ keys: [["keys.runtime.js", "init: (record) => (", "init: (record) => (console.log(\"from the package\"), process.stdout.write(\"and this\\n\"), "]] });
    const r = await wb(["run", "duo.js", "--json", "--for", "0.5"], dir);
    assert.doesNotThrow(() => JSON.parse(r.stdout), r.stdout);
    assert.match(r.stderr, /from the package/);
    rmSync(dir, { recursive: true });
  });

  test("a composition that does not build is exit 4: its diagnostics as rows, the error and remedy on stderr", async () => {
    const dir = await duoDir();
    writeFileSync(join(dir, "bad.js"), `import { workbench } from "kit/workbench";\nimport { tuba } from "tuba";\nexport default () => { const t = tuba("t"); return workbench("x").part(t).show(t); };\n`);
    const r = await wb(["run", "bad.js"], dir);
    assert.equal(r.status, 4);
    assert.match(r.stdout, /there is no package folder tuba beside it/);
    assert.match(r.stdout, /\nnot played: the workbench did not build \(\d+ errors?\)\n$/);
    assert.match(r.stderr, /^wb: does_not_build: .*\nremedy: .*\n$/);
    rmSync(dir, { recursive: true });
  });

  test("a target that cannot be read is exit 4, with --json as the envelope's error too", async () => {
    const dir = mkdtempSync(join(tmpdir(), "wb-none-"));
    const r = await wb(["run", "nothing.js", "--json"], dir);
    assert.equal(r.status, 4);
    assert.match(r.stderr, /^wb: source_unreadable: nothing\.js does not exist\nremedy: .*\n$/);
    const out = JSON.parse(r.stdout);
    assert.equal(out.ok, false);
    assert.equal(out.error.code, "source_unreadable");
    assert.equal(out.error.exit, 4);
    const folder = await wb(["run", "."], dir);
    assert.equal(folder.status, 4);
    assert.match(folder.stderr, /^wb: source_unreadable: \. is a folder, and a target is a glue file\nremedy: .*\n$/);
    rmSync(dir, { recursive: true });
  });

  test("a bad invocation is exit 2 and says what to run", async () => {
    for (const [args, why] of /** @type {Array<[string[], RegExp]>} */ ([
      [["frobnicate"], /there is no verb "frobnicate"/],
      [["run"], /run takes one target/],
      [["run", "a.js", "b.js"], /run takes one target/],
      [["run", "a.js", "--browser"], /run has no flag --browser/],
      [["run", "a.js", "--for"], /--for takes a value/],
      [["run", "a.js", "--for", "0"], /--for takes seconds above 0/],
      [["run", "a.js", "--seed", "-1"], /--seed takes a whole number, 0 or more/],
      [["run", "a.js", "--wall-guard", "4000"], /--wall-guard takes seconds above 0, at most 3600/],
    ])) {
      const r = await wb(args);
      assert.equal(r.status, 2, args.join(" "));
      assert.equal(r.stdout, "", args.join(" "));
      assert.match(r.stderr, why);
      assert.match(r.stderr, /^wb: bad_request: .*\nremedy: wb( run)? --help\n$/);
    }
  });

  test("a play past --wall-guard is exit 3 with the report so far", async () => {
    const dir = await duoDir();
    const r = await wb(["run", "duo.js", "--for", "100000", "--wall-guard", "0.4"], dir);
    assert.equal(r.status, 3, r.stderr);
    assert.match(r.stdout, /\nplayed [\d.]+ s of 100000 s \(cut by the wall guard\)/);
    assert.match(r.stderr, /^wb: wall_guard: .*\nremedy: .*\n$/);
    rmSync(dir, { recursive: true });
  });

  for (const [what, thrown, message] of [
    ["a rejection nothing handles", `Promise.reject(new Error("async boom"));`, "unhandled: async boom"],
    ["a throw from a microtask", `queueMicrotask(() => { throw new Error("micro boom"); });`, "micro boom"],
    ["a throw from a timer", `setTimeout(() => { throw new Error("timer boom"); }, 0);`, "timer boom"],
  ]) {
    test(`${what} is an error beside the report, exit 1, never a clean run or wb's own fault`, async () => {
      const dir = await duoDir({ keys: [["keys.runtime.js", "step: (s, { events }) => {", `step: (s, { events }) => {\n    if (s.beat === 0) ${thrown}`]] });
      const r = await wb(["run", "duo.js", "--for", "0.5"], dir);
      assert.equal(r.status, 1, r.stdout + r.stderr);
      assert.match(r.stdout, new RegExp(`^LOAD ${message}$`, "m"));
      assert.match(r.stdout, /\nplayed 0\.5 s, seed 0, no inputs: 1 error, 3 views not run\n$/);
      rmSync(dir, { recursive: true });
    });
  }

  test("a reader that closes the pipe gets no stack trace, and the status stands", async () => {
    const dir = await duoDir();
    const r = await new Promise((resolve) => {
      const child = spawn(process.execPath, [WB, "run", "duo.js", "--for", "0.5"], { cwd: dir, timeout: 30_000 });
      let stderr = "";
      child.stderr.on("data", (chunk) => { stderr += chunk; });
      child.stdout.destroy();
      child.on("close", (status) => resolve({ status, stderr }));
    });
    assert.deepEqual(r, { status: 0, stderr: "" });
    rmSync(dir, { recursive: true });
  });
});
