// The .glyphs checker: a small good fixture passes; a duplicate name and a zero-length segment are found.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const check = join(here, "..", "check.py");
/** @param {string} name */
const fixture = (name) => join(here, "fixtures", name);

// The checker runs on the fonts' virtualenv; without it the tests skip, so npm test stays green.
const interpreter = process.env.GLYPHS_PYTHON ?? join(homedir(), "wb-trials", "glyphs-venv", "bin", "python");
const noInterpreter = `no glyphs interpreter at ${interpreter}: set GLYPHS_PYTHON, or make the venv:
  python3 -m venv ~/wb-trials/glyphs-venv
  ~/wb-trials/glyphs-venv/bin/pip install glyphsLib fontTools ufo2ft`;

/** @param {string[]} args @param {Record<string, string>} [env] */
const run = (args, env = {}) => spawnSync(interpreter, [check, ...args], { encoding: "utf8", env: { ...process.env, ...env } });

test("a good .glyphs loads, converts and compiles, with no duplicate name and no zero-length segment", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const ok = run([fixture("good.glyphs")]);
  assert.equal(ok.status, 0, ok.stdout + ok.stderr);
});

test("a duplicate glyph name is found, naming the glyph", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const bad = run([fixture("dupname.glyphs")]);
  assert.equal(bad.status, 1, bad.stdout + bad.stderr);
  // The checker's own scan, not only glyphsLib's refusal (which also names the glyph).
  assert.match(bad.stdout, /glyph name "period" is on glyphs 1 and 2/);
});

test("a zero-length segment is found, naming the glyph and the contour", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const bad = run([fixture("coincident.glyphs")]);
  assert.equal(bad.status, 1, bad.stdout + bad.stderr);
  assert.match(bad.stdout, /eight/);
  assert.match(bad.stdout, /contour 0/);
});

test("a true zero-length segment is found between consecutive coincident on-curve nodes", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const bad = run([fixture("zerolen.glyphs")]);
  assert.equal(bad.status, 1, bad.stdout + bad.stderr);
  assert.match(bad.stdout, /zero: zero-length segment in contour 0 between nodes 0 and 1\b/);
});

test("a curve with a retracted handle is clean: coincident handles are not zero-length segments", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const ok = run([fixture("retracted.glyphs")]);
  assert.equal(ok.status, 0, ok.stdout + ok.stderr);
});

test("a curve whose four points are one point is one zero-length segment, named by its endpoints", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const bad = run([fixture("allfour.glyphs")]);
  assert.equal(bad.status, 1, bad.stdout + bad.stderr);
  assert.match(bad.stdout, /allfour: zero-length segment in contour 1 between nodes 0 and 3\b/);
  assert.doesNotMatch(bad.stdout, /allfour: zero-length segment in contour 1 between nodes 0 and 1/);
});

test("a closed path's closing pair of equal on-curve nodes is found", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const bad = run([fixture("allfour.glyphs")]);
  assert.equal(bad.status, 1, bad.stdout + bad.stderr);
  assert.match(bad.stdout, /wrap: zero-length segment in contour 0 between nodes 7 and 0 \(the closing segment\)/);
});

test("an empty .glyphs is a failure, naming the file", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const bad = run([fixture("empty.glyphs")]);
  assert.equal(bad.status, 1, bad.stdout + bad.stderr);
  assert.match(bad.stdout, /empty\.glyphs: the file carries no glyphs/);
});

const noPython3 = spawnSync("python3", ["--version"]).error ? "no python3 on PATH" : false;

test("without an interpreter the checker says how to make the venv", { skip: noPython3 }, () => {
  const missing = spawnSync("python3", [check, fixture("good.glyphs")], {
    encoding: "utf8",
    env: { ...process.env, GLYPHS_PYTHON: join(homedir(), "wb-trials", "no-such-venv", "bin", "python") },
  });
  assert.equal(missing.status, 2, missing.stdout + missing.stderr);
  assert.match(missing.stdout + missing.stderr, /python3 -m venv \S*glyphs-venv\n/);
  assert.doesNotMatch(missing.stdout + missing.stderr, /-m venv \S*\/bin\/python/);
});

test("a file that cannot be read is exit 2, the checker could not run on it", { skip: existsSync(interpreter) ? false : noInterpreter }, () => {
  const missing = run([fixture("no-such-file.glyphs")]);
  assert.equal(missing.status, 2, missing.stdout + missing.stderr);
});
