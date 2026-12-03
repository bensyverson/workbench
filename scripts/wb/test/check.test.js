// `wb check`, `show` and `help` through the binary: on a glue, a package folder, an example and a package with no
// runtime.

import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { duoDir, SECOND_PUSH, GLUE } from "./fixture.js";
import { chimeDir } from "./family-fixture.js";
import { sequencer, silent, packageDir, EXAMPLE } from "./check-fixture.js";

const WB = fileURLToPath(new URL("../wb.js", import.meta.url));

/** @param {string[]} args @param {string} cwd @returns {Promise<{ status: number, stdout: string, stderr: string }>} */
const wb = (args, cwd = process.cwd()) => new Promise((resolve) => {
  execFile(process.execPath, [WB, ...args], { cwd, timeout: 30_000 }, (error, stdout, stderr) => resolve({ status: error ? Number(/** @type {any} */ (error).code) : 0, stdout, stderr }));
});

const TEST = (/** @type {number} */ beat) => [{ name: "steps-by-four", example: EXAMPLE, inputs: [], expect: [{ at: 1, state: { beat } }] }];

describe("wb check", { concurrency: true }, () => {
  test("a clean glue exits 0, and says what each package had and what was not run", async () => {
    const dir = await duoDir();
    const r = await wb(["check", "duo.js"], dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /^package  +keys +0 examples, 0 refusals, no tests$/m);
    assert.match(r.stdout, /^played {4}duo\.js: 4 s, seed 0, no inputs$/m);
    assert.match(r.stdout, /^not run {3}lead\.view\.face +custom element/m);
    assert.match(r.stdout, /\nchecked duo\.js: 0 errors, 3 views not run; no input was sent\n$/);
    rmSync(dir, { recursive: true });
  });

  test("a faulty glue exits 1, and so does one that does not build", async () => {
    const dir = await duoDir({ keys: [SECOND_PUSH] });
    const r = await wb(["check", "duo.js"], dir);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stdout, /^keys\/keys\.runtime\.js:7: N002 seq at T=5\/4:/m);
    assert.match(r.stdout, /^stopped {3}duo\.js: seq at T=5\/4 {2}N002$/m);
    assert.match(r.stdout, /\nchecked duo\.js: 1 error, 3 views not run; no input was sent\n$/);
    writeFileSync(join(dir, "duo.js"), GLUE.replace("lead.in.note", "lead.in.nothing"));
    const unbuilt = await wb(["check", "duo.js"], dir);
    assert.equal(unbuilt.status, 1, unbuilt.stderr);
    assert.match(unbuilt.stdout, /^duo\.js:\d+: B003 /m);
    assert.match(unbuilt.stdout, /^not played duo\.js: it does not build$/m);
    rmSync(dir, { recursive: true });
  });

  test("a package folder's examples are played, so a fault only a run shows is found", async () => {
    const dir = packageDir("keys", await sequencer({ edits: [SECOND_PUSH] }));
    const r = await wb(["check", "keys"], dir);
    assert.equal(r.status, 1, r.stdout + r.stderr);
    assert.match(r.stdout, /^keys\/keys\.runtime\.js:7: N002 .* \[playing keys\/examples\/loop\.js\]\n {2}fix: /m);
    assert.match(r.stdout, /^package  +keys +1 example, 0 refusals, no tests$/m);
    assert.match(r.stdout, /^played {4}keys\/examples\/loop\.js: 4 s/m);
    rmSync(dir, { recursive: true });
  });

  test("a failing test is a row with its file and a remedy; a passing one is counted", async () => {
    const dir = packageDir("keys", await sequencer({ tests: TEST(99) }));
    const r = await wb(["check", "keys"], dir);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stdout, /^keys\/wb-package\.json: H006 .*beat: expected 99, got 5\n {2}fix: .*"steps-by-four"/m);
    assert.match(r.stdout, /^package  +keys +1 example, 0 refusals, 0 of 1 test passed$/m);
    const good = packageDir("keys", await sequencer({ tests: TEST(5) }));
    const ok = await wb(["check", "keys"], good);
    assert.equal(ok.status, 0, ok.stdout);
    assert.match(ok.stdout, /1 of 1 test passed$/m);
    rmSync(dir, { recursive: true });
    rmSync(good, { recursive: true });
  });

  test("an example that is refused is K012 and is not played; a file the manifest does not list is K005", async () => {
    const dir = packageDir("keys", await sequencer({ example: `import { keys } from "../keys.grammar.js";\n\nexport default ($) => keys("loop").nothing();\n` }));
    const r = await wb(["check", "keys"], dir);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stdout, /K012/);
    assert.match(r.stdout, /^not played keys\/examples\/loop\.js: it does not build$/m);
    writeFileSync(join(dir, "keys", "stray.js"), "export const x = 1;\n");
    const stray = await wb(["check", "keys"], dir);
    assert.equal(stray.status, 1);
    assert.match(stray.stdout, /K005/);
    rmSync(dir, { recursive: true });
  });

  test("<package>/<example file> checks the package and plays that example", async () => {
    const dir = packageDir("keys", await sequencer());
    const r = await wb(["check", `keys/${EXAMPLE}`, "--for", "1", "--json"], dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    const { ok, result } = JSON.parse(r.stdout);
    assert.equal(ok, true);
    assert.equal(result.target, `keys/${EXAMPLE}`);
    assert.deepEqual(result.plays.map((/** @type {any} */ p) => [p.of, p.played.seconds]), [[`keys/${EXAMPLE}`, 1]]);
    assert.deepEqual(result.packages, [{ name: "keys", runtime: true, examples: 1, refusals: 0, tests: { declared: 0, passed: 0 } }]);
    const not = await wb(["check", "keys/keys.dialect.js"], dir);
    assert.equal(not.status, 2);
    assert.match(not.stderr, /is not one of keys's examples: examples\/loop\.js/);
    rmSync(dir, { recursive: true });
  });

  test("a package with no runtime passes, and says it was not played", async () => {
    const dir = packageDir("keys", await silent());
    const r = await wb(["check", "keys"], dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /^package  +keys +1 example, 0 refusals, no tests, no runtime: not played$/m);
    assert.doesNotMatch(r.stdout, /^played/m);
    rmSync(dir, { recursive: true });
  });

  test("a target that cannot be read is exit 4", async () => {
    const r = await wb(["check", "nothing.js"]);
    assert.equal(r.status, 4);
    assert.match(r.stderr, /^wb: source_unreadable: /);
  });
});

describe("wb show", { concurrency: true }, () => {
  test("a glue: each part's ports with seams, params, Controls and views by their addresses, and the wires", async () => {
    const dir = await duoDir();
    const r = await wb(["show", "duo.js"], dir);
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /^part +lead +voice 0\.2\.0$/m);
    assert.match(r.stdout, /^ +in +lead\.in\.note +Event<\{ pitch: f64, level: f64/m);
    assert.match(r.stdout, /^ +out +seq\.out\.played +Event</m);
    assert.match(r.stdout, /^ +param +lead\.param\.cutoff +1200 \(20 to 2000\)$/m);
    assert.match(r.stdout, /^ +view +seq\.view\.roll +custom element$/m);
    assert.match(r.stdout, /^control +page\.out\.lead\.depth /m);
    assert.match(r.stdout, /^wire +seq\.out\.played → lead\.in\.note/m);
    rmSync(dir, { recursive: true });
  });

  test("a `to` family is shown member by member, each by the address --tap takes", async () => {
    const dir = await chimeDir();
    const r = await wb(["show", "chime.js"], dir);
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /^ +out +peal\.out\.play\.low\.note +Event<\{ pitch: f64 \}>/m);
    assert.match(r.stdout, /^ +out +low\.out\.pitch +f64/m);
    rmSync(dir, { recursive: true });
  });

  test("a package folder: its reference and its examples; a package with no runtime too", async () => {
    for (const files of [await sequencer(), await silent()]) {
      const dir = packageDir("keys", files);
      const r = await wb(["show", "keys"], dir);
      assert.equal(r.status, 0, r.stdout + r.stderr);
      assert.match(r.stdout, /^# keys 0\.1\.0$/m);
      assert.match(r.stdout, /^- `played`/m);
      assert.match(r.stdout, /^example {3}keys\/examples\/loop\.js$/m);
      rmSync(dir, { recursive: true });
    }
  });

  test("what does not build is exit 4, with why and the packages' references to wire by", async () => {
    const dir = await duoDir();
    writeFileSync(join(dir, "duo.js"), GLUE.replace("lead.in.note", "lead.in.nothing"));
    const r = await wb(["show", "duo.js"], dir);
    assert.equal(r.status, 4);
    assert.match(r.stdout, /^duo\.js:\d+: B003 /m);
    assert.match(r.stdout, /^# voice 0\.2\.0$/m);
    assert.match(r.stderr, /^wb: does_not_build: /);
    rmSync(dir, { recursive: true });
  });
});

describe("wb help", { concurrency: true }, () => {
  test("a code says what it means", async () => {
    const r = await wb(["help", "N002"]);
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /^N002 {2}\S/);
    assert.equal((await wb(["help", "n002"])).stdout, r.stdout);
    for (const code of ["S111", "K012", "H006", "W001", "L003", "D001"]) assert.equal((await wb(["help", code])).status, 0, code);
  });

  test("a topic, a verb, and the list of them", async () => {
    const list = await wb(["help"]);
    assert.equal(list.status, 0);
    for (const topic of ["targets", "exit-codes", "workbench", "codes"]) {
      assert.ok(list.stdout.includes(topic), topic);
      assert.equal((await wb(["help", topic])).status, 0, topic);
    }
    assert.equal((await wb(["help", "check"])).stdout, (await wb(["check", "--help"])).stdout);
  });

  test("what there is no help for is exit 2 listing what there is", async () => {
    for (const what of ["nothing", "Z999"]) {
      const r = await wb(["help", what]);
      assert.equal(r.status, 2, what);
      assert.match(r.stderr, /targets, exit-codes, workbench, codes/);
    }
  });
});
