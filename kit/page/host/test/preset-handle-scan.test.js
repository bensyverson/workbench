// @ts-nocheck: page objects are generated, which TypeScript cannot follow here.
// A preset whose example holds other Programs gets the S301 scan a workbench file gets: no running code can notice a
// handle that is only tested. An example that holds nothing has no handles, so it is not scanned.
import { test } from "node:test";
import assert from "node:assert/strict";
import { loadPreset, reloadText, runLoadedTests } from "../../../core/load.js";
import { checkExamples, textOf } from "../../../package/index.js";
import { moduleScope } from "../../../define/index.js";
import { env } from "./examples-fixture.js";
import { routerPackage, ROUTER_EXAMPLE } from "./holders-fixture.js";

const edit = (text, from, to) => {
  assert.ok(text.includes(from), `${from} is in the text`);
  return text.replace(from, to);
};
const TESTED = edit(ROUTER_EXAMPLE, 'return router("desk")', 'if (low.in.ring) feet.tune;\n  return router("desk")');
const line = TESTED.split("\n").findIndex((l) => l.includes("if (low.in.ring)")) + 1;
const alone = async (example) => loadPreset({ packages: { router: await routerPackage(example) }, package: "router", example: "examples/two.js" }, env);
const errors = (w) => w.diagnostics.filter((d) => d.severity === "error").map((d) => [d.code, d.line]);

test("a holder example that tests a handle is S301 at its line, loaded or edited, and does not build", async () => {
  const w = await alone(TESTED);
  assert.deepEqual(errors(w), [["S301", line]]);
  assert.equal(w.composed, null);
  assert.match(w.diagnostics.find((d) => d.code === "S301").text, /examples\/two\.js:\d+: S301 low\.in\.ring is tested[\s\S]*fix: /);
  const good = await alone(ROUTER_EXAMPLE);
  assert.deepEqual(errors(good), []);
  assert.deepEqual(errors(await reloadText(good, TESTED, env)), [["S301", line]]);
});

test("a package test of such an example could not run, and an example check refuses it", async () => {
  const files = await routerPackage(TESTED);
  const manifest = JSON.parse(files["wb-package.json"]);
  manifest.tests = [{ name: "ticks", example: "examples/two.js", inputs: [], expect: [{ at: 1, state: { ticks: 8 } }] }];
  const w = await loadPreset({ packages: { router: { ...files, "wb-package.json": JSON.stringify(manifest) } }, package: "router", example: "examples/two.js" }, env);
  const [ran] = await runLoadedTests(w, env);
  assert.deepEqual(ran.diagnostics.map((d) => d.code), ["H008"]);
  assert.match(ran.diagnostics[0].message, /S301/);
  const [pkg] = w.packages;
  const found = await checkExamples(pkg.loaded, {
    importModule: (path) => env.importUrl(pkg.urls.get(path)),
    buildOptions: (path, mod) => moduleScope(textOf(pkg.files[path]) ?? "", mod),
  });
  assert.deepEqual(found.map((d) => d.code), ["K012"]);
  assert.match(found[0].message, /S301/);
});

test("an example that holds no Program is not scanned: data shaped like a handle is data", async () => {
  const plain = `import { bell } from "../bell.grammar.js";
export default () => {
  const cfg = { in: { ring: true }, view: { x: 1 } };
  if (cfg.in.ring && cfg.view.x === 1) return bell("one").size(2);
  return bell("two").size(3);
};
`;
  const files = await routerPackage(plain);
  const w = await loadPreset({ packages: { router: files }, package: "router", example: "examples/two.js" }, env);
  assert.deepEqual(errors(w).filter(([c]) => c === "S301"), []);
});
