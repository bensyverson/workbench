// `wb run --state`, `--tap` and `--at` through the binary: its bytes and exit status.

import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { duoDir, SECOND_PUSH } from "./fixture.js";
import { chimeDir } from "./family-fixture.js";

const WB = fileURLToPath(new URL("../wb.js", import.meta.url));

/** @param {string[]} args @param {string} cwd @returns {Promise<{ status: number, stdout: string, stderr: string }>} */
const wb = (args, cwd) => new Promise((resolve) => {
  execFile(process.execPath, [WB, ...args], { cwd, timeout: 30_000 }, (error, stdout, stderr) => resolve({ status: error ? Number(/** @type {any} */ (error).code) : 0, stdout, stderr }));
});

describe("wb run reads", { concurrency: true }, () => {
  test("--state and --tap print what the run did, and the status is still the play's", async () => {
    const dir = await duoDir({ keys: [SECOND_PUSH] });
    const r = await wb(["run", "duo.js", "--state", "--tap", "seq.out.played", "--at=1/2"], dir);
    assert.equal(r.status, 1, r.stderr);
    assert.match(r.stdout, /^read {6}at T=1\/2/m);
    assert.match(r.stdout, /^seq\.beat +3$/m);
    assert.match(r.stdout, /^lead\.notes +3$/m);
    assert.match(r.stdout, /^seq\.out\.played {2}T=0 {4}\{"key":60,"velocity":0\.9\}$/m);
    assert.match(r.stdout, /\nplayed 4 s, seed 0, no inputs: 1 error, 3 views not run\n$/);
    rmSync(dir, { recursive: true });
  });

  test("--state=<part> narrows to the part, --tap repeats, a family member is an address, and --json has it all", async () => {
    const dir = await chimeDir();
    const r = await wb(["run", "chime.js", "--state=low", "--tap", "peal.out.play.low.note", "--tap=low.out.pitch", "--for", "0.5", "--json"], dir);
    assert.equal(r.status, 0, r.stderr);
    const { result } = JSON.parse(r.stdout);
    assert.equal(result.read.at, "1/2");
    assert.deepEqual(result.read.state.map((/** @type {any} */ s) => [s.part, s.state.notes, s.text]), [["low", 3, "pitch 60\nnotes 3"]]);
    assert.deepEqual(result.read.taps.map((/** @type {any} */ t) => [t.address, t.kind, t.records?.length ?? t.value]), [["peal.out.play.low.note", "event", 3], ["low.out.pitch", "value", 60]]);
    rmSync(dir, { recursive: true });
  });

  test("a part or output there is not, and --at with nothing to read, are exit 2 saying what there is", async () => {
    const dir = await duoDir();
    const part = await wb(["run", "duo.js", "--state=nobody"], dir);
    assert.equal(part.status, 2);
    assert.equal(part.stdout, "");
    assert.match(part.stderr, /^wb: bad_request: .*no part "nobody": its parts are lead, seq\nremedy: /);
    const out = await wb(["run", "duo.js", "--tap", "seq.out.nothing", "--json"], dir);
    assert.equal(out.status, 2);
    assert.equal(JSON.parse(out.stdout).error.code, "bad_request");
    for (const [args, why] of /** @type {[string[], RegExp][]} */ ([
      [["--at", "1"], /--at says when --state and --tap read/],
      [["--tap"], /--tap takes <part>\.out\.<output>/],
      [["--state="], /--state=<part>/],
      [["--state", "seq"], /--state=<part>/],
    ])) {
      const r = await wb(["run", "duo.js", ...args], dir);
      assert.equal(r.status, 2, args.join(" "));
      assert.match(r.stderr, why, args.join(" "));
    }
    rmSync(dir, { recursive: true });
  });

  test("wb run --help teaches the flags", async () => {
    const r = await wb(["run", "--help"], process.cwd());
    for (const text of ["--state[=<part>]", "--tap <part>.out.<output>", "--at <T>"]) assert.ok(r.stdout.includes(text), text);
  });
});
