// wb reads the files each package's manifest lists, and no others, as the page fetches them: so an unlisted file
// changes nothing, and a listed file that is a link is read where the dev server (scripts/serve) would serve it.

import { describe, test } from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { duoDir, GLUE } from "./fixture.js";

const WB = fileURLToPath(new URL("../wb.js", import.meta.url));

/** @param {string} cwd @returns {Promise<{ status: number, stdout: string, stderr: string }>} */
const run = (cwd) => new Promise((resolve) => {
  execFile(process.execPath, [WB, "run", "duo.js", "--for", "0.5"], { cwd, timeout: 30_000 }, (error, stdout, stderr) => resolve({ status: error ? Number(/** @type {any} */ (error).code) : 0, stdout, stderr }));
});

const CLEAN = /played 0\.5 s, seed 0, no inputs: 0 errors, 3 views not run\n$/;

describe("wb reads what the manifest lists", { concurrency: true }, () => {
  test("a package folder the file only re-exports is read, as one it imports is", async () => {
    const dir = await duoDir({ glue: `${GLUE}export * as tallied from "tally";\n` });
    cpSync(fileURLToPath(new URL("../../../examples/survey/tally", import.meta.url)), join(dir, "tally"), { recursive: true });
    const r = await run(dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, CLEAN);
    rmSync(dir, { recursive: true });
  });

  test("a file the manifest does not list is not read, whatever it is", async () => {
    const dir = await duoDir();
    writeFileSync(join(dir, "keys", "NOTES.md"), "notes\n");
    writeFileSync(join(dir, "keys", "scratch.js"), "this does not parse (\n");
    symlinkSync(join(dir, "nowhere"), join(dir, "keys", "dangling"));
    const r = await run(dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, CLEAN);
    rmSync(dir, { recursive: true });
  });

  test("a listed file that is a link to a file beside the packages is read", async () => {
    const dir = await duoDir();
    mkdirSync(join(dir, "shared"));
    renameSync(join(dir, "keys", "keys.runtime.js"), join(dir, "shared", "keys.runtime.js"));
    symlinkSync(join("..", "shared", "keys.runtime.js"), join(dir, "keys", "keys.runtime.js"));
    const r = await run(dir);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, CLEAN);
    rmSync(dir, { recursive: true });
  });

  test("a listed file that links out of the glue's folder is not read, as the server refuses it: said as the page says it", async () => {
    const dir = await duoDir();
    const outside = mkdtempSync(join(tmpdir(), "wb-outside-"));
    renameSync(join(dir, "keys", "keys.runtime.js"), join(outside, "keys.runtime.js"));
    symlinkSync(join(outside, "keys.runtime.js"), join(dir, "keys", "keys.runtime.js"));
    const r = await run(dir);
    assert.equal(r.status, 4, r.stdout + r.stderr);
    assert.match(r.stdout, /^LOAD could not fetch keys\/keys\.runtime\.js: a link that leaves /m);
    assert.match(r.stdout, /K004/);
    rmSync(dir, { recursive: true });
    rmSync(outside, { recursive: true });
  });

  test("a listed file that is not there is said as the page says it, beside kit/package's K004", async () => {
    const dir = await duoDir();
    rmSync(join(dir, "keys", "keys.runtime.js"));
    const r = await run(dir);
    assert.equal(r.status, 4, r.stdout + r.stderr);
    assert.match(r.stdout, /^LOAD could not fetch keys\/keys\.runtime\.js: no such file$/m);
    assert.match(r.stdout, /K004/);
    rmSync(dir, { recursive: true });
  });

  test("a path typed in another letter case, where the disk takes it, is no link out of the folder", async (t) => {
    const dir = await duoDir();
    const typed = join(dirname(dir), basename(dir).toUpperCase());
    if (!existsSync(typed)) t.skip("this disk tells letter cases apart");
    else {
      const r = await run(typed);
      const named = await new Promise((resolve) => execFile(process.execPath, [WB, "run", join(typed, "duo.js"), "--for", "0.5"], { timeout: 30_000 }, (_, stdout) => resolve(stdout)));
      assert.equal(r.status, 0, r.stdout + r.stderr);
      assert.match(String(named), CLEAN);
    }
    rmSync(dir, { recursive: true });
  });

  test("a package folder with no manifest says the manifest could not be fetched", async () => {
    const dir = await duoDir();
    rmSync(join(dir, "keys", "wb-package.json"));
    const r = await run(dir);
    assert.equal(r.status, 4, r.stdout + r.stderr);
    assert.match(r.stdout, /^LOAD could not fetch keys\/wb-package\.json: no such file$/m);
    rmSync(dir, { recursive: true });
  });
});
