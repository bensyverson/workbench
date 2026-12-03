// `wb run --input` through the binary: its bytes and exit status.

import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { duoDir } from "./fixture.js";
import { deskDir } from "./input-fixture.js";

const WB = fileURLToPath(new URL("../wb.js", import.meta.url));
const PLAYGROUND = fileURLToPath(new URL("../../../examples/gallery/playground", import.meta.url));

/** @param {string[]} args @param {string} cwd @returns {Promise<{ status: number, stdout: string, stderr: string }>} */
const wb = (args, cwd) => new Promise((resolve) => {
  execFile(process.execPath, [WB, ...args], { cwd, timeout: 30_000 }, (error, stdout, stderr) => resolve({ status: error ? Number(/** @type {any} */ (error).code) : 0, stdout, stderr }));
});

describe("wb run --input", { concurrency: true }, () => {
  test("every --input takes effect, in either spelling, and the last row counts them", async () => {
    const dir = await deskDir();
    const r = await wb(["run", "desk.js", "--input", '0:page.out.notes.say={"value":"hi"}', '--input=0:notes.in.poke={"by":7}', "--state"], dir);
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /^notes\.said +"hi"$/m);
    assert.match(r.stdout, /^notes\.pokes +7$/m);
    assert.match(r.stdout, /seed 0, 2 inputs: 0 errors\n$/);
    rmSync(dir, { recursive: true });
  });

  test("a second --state adds a part", async () => {
    const dir = await duoDir();
    const r = await wb(["run", "duo.js", "--state=seq", "--state=lead", "--for", "0.5"], dir);
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /^seq\.beat /m);
    assert.match(r.stdout, /^lead\.notes /m);
    rmSync(dir, { recursive: true });
  });

  test("a refused input is exit 2 with its remedy, in rows and in --json; a flag with no value too", async () => {
    const dir = await deskDir();
    const r = await wb(["run", "desk.js", "--input", '0:notes.in.pok={"by":1}'], dir);
    assert.equal(r.status, 2);
    assert.equal(r.stdout, "");
    assert.match(r.stderr, /^wb: bad_request: --input 0:notes\.in\.pok=\{"by":1\}: .*Did you mean 'poke'\?.*\nremedy: /);
    const json = await wb(["run", "desk.js", "--input", "0:notes.in.poke=3", "--json"], dir);
    assert.equal(json.status, 2);
    assert.equal(JSON.parse(json.stdout).error.code, "bad_request");
    const bare = await wb(["run", "desk.js", "--input"], dir);
    assert.equal(bare.status, 2);
    assert.match(bare.stderr, /--input takes '<T>:/);
    for (const form of [/\.in\.<input>/, /\.param\.<name>/, /\.arg\.<address>/, /page\.out\.<control>/]) assert.match(bare.stderr, form);
    const checked = await wb(["check", "desk.js", "--input", "0:notes.in.poke={}"], dir);
    assert.equal(checked.status, 2);
    assert.match(checked.stderr, /check has no flag --input/);
    rmSync(dir, { recursive: true });
  });

  test("the playground's source is typed into and what it computes read back", async () => {
    const r = await wb(["run", "workbench.js", "--input", '0:page.out.lp.source={"value":"(1+2)*3"}', "--tap", "lp.out.result", "--tap", "lp.out.parsed", "--json"], PLAYGROUND);
    assert.equal(r.status, 0, r.stderr);
    const { result } = JSON.parse(r.stdout);
    assert.equal(result.played.inputs, 1);
    assert.deepEqual(result.read.taps.map((/** @type {any} */ t) => [t.address, t.value]), [["lp.out.result", "9"], ["lp.out.parsed", true]]);
  });

  test("wb run --help teaches the flag, and the primer no longer says no input can be sent", async () => {
    const help = await wb(["run", "--help"], process.cwd());
    for (const text of ["--input '<T>:<part>.in.<input>=<json>'", "page.out.<control>"]) assert.ok(help.stdout.includes(text), text);
    assert.doesNotMatch(help.stdout, /sends no input/);
  });
});
