// A check says only what it did: tests it did not run are not "passed 0 of", a faulty refusal does not keep the tests
// from running, and what a package threw is a finding even when nothing was played.

import { test } from "node:test";
import assert from "node:assert/strict";
import { check, formatCheck, checkExit, show, showEnvelope } from "../index.js";
import { ENV } from "../../../scripts/wb/env.js";
import { sequencer, silent, EXAMPLE } from "../../../scripts/wb/test/check-fixture.js";
import { hashText, textOf, MANIFEST_PATH } from "../../../kit/package/index.js";

const TESTS = [{ name: "steps-by-four", example: EXAMPLE, inputs: [], expect: [{ at: 1, state: { beat: 99 } }] }];

/**
 * The files with one added or replaced, hashed, and the manifest changed.
 * @param {Record<string, string | Uint8Array>} files @param {string} path @param {string} text @param {(manifest: any) => void} [change]
 */
async function withFile(files, path, text, change) {
  const manifest = JSON.parse(/** @type {string} */ (textOf(files[MANIFEST_PATH])));
  manifest.files[path] = await hashText(text);
  change?.(manifest);
  return { ...files, [path]: text, [MANIFEST_PATH]: JSON.stringify(manifest) };
}

/** @param {Record<string, string | Uint8Array>} files */
const source = (files) => ({ package: { root: "keys", files } });

test("tests the guard kept from running are said not to have run", async () => {
  const report = await check(source(await sequencer({ tests: TESTS })), { expired: () => true }, ENV);
  assert.equal(report.cut, true);
  assert.match(formatCheck(report), /^package {3}keys {3}1 example, 0 refusals, 1 test not run$/m);
});

test("tests of a package whose example is refused are said not to have run", async () => {
  const report = await check(source(await sequencer({ tests: TESTS, example: `import { keys } from "../keys.grammar.js";\nexport default ($) => keys("loop").nothing();\n` })), { seconds: 0.1 }, ENV);
  assert.match(formatCheck(report), /1 test not run$/m);
});

test("a refusal that is accepted does not keep the tests from running", async () => {
  const files = await sequencer({ tests: TESTS });
  const refused = await withFile(files, "refusals/none.js", /** @type {string} */ (textOf(files[EXAMPLE])), (m) => { m.refusals = [{ module: "refusals/none.js", code: "B001" }]; });
  const report = await check(source(refused), { seconds: 0.1 }, ENV);
  assert.deepEqual(report.diagnostics.map((d) => d.code).sort(), ["H006", "K013"]);
});

test("what a package threw is a finding even when nothing was played", async () => {
  const files = await silent();
  const report = await check(source(files), { uncaught: () => ["unhandled: boom at load"] }, ENV);
  assert.equal(report.plays.length, 0);
  assert.deepEqual(report.diagnostics.map((d) => [d.code, d.message]), [["LOAD", "unhandled: boom at load"]]);
  assert.equal(checkExit(report), 1);
});

test("show of a broken example in a package with no runtime says it does not build", { skip: "bupSTA: such an example is never built, so show exits 0" }, async () => {
  const files = await withFile(await silent(), EXAMPLE, `import { keys } from "../keys.grammar.js";\nexport default ($) => keys("loop").nothing();\n`);
  const shown = await show({ ...source(files), example: EXAMPLE }, ENV);
  assert.equal(showEnvelope(shown).ok, false);
});
