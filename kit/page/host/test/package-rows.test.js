// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// Issue mAcB26: the Run view's rows that are of the packages' versions in force (Presets, Tests). A package that did
// not load lists no example; fixed in the page, its examples are listed without the workbench being opened again. On a
// real Core over the survey, which is no founding workbench.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../../../core/core.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { textOf, hashText } from "../../../package/index.js";
import { env, surveyPackages, surveyGlue, SURVEY } from "./examples-fixture.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.own = ""; }
  setAttribute(k, v) { this.attrs[k] = v; }
  addEventListener(type, fn) { this[`on${type}`] = fn; }
  append(...c) { this.children.push(...c); }
  replaceChildren(...c) { this.children = [...c]; this.own = ""; }
  get textContent() { return this.own + this.children.map((c) => c.textContent).join(""); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { own: text }) };
const { fillPresets, createPackageRows } = await import("../run-panels.js");

const settle = async () => { for (let i = 0; i < 200; i++) await new Promise((r) => setTimeout(r, 1)); };
const buttons = (box) => box.children.filter((c) => c.tag === "button");

/** The survey with `rover`'s Dialect module broken, as main.js wires the rows to a Core. */
async function brokenDesk() {
  const packages = surveyPackages();
  const rover = { ...packages.rover };
  const good = textOf(rover["rover.dialect.js"]);
  const bad = `${good}\n)\n`;
  const manifest = JSON.parse(textOf(rover["wb-package.json"]));
  rover["rover.dialect.js"] = bad;
  rover["wb-package.json"] = JSON.stringify({ ...manifest, files: { ...manifest.files, "rover.dialect.js": await hashText(bad) } });
  const core = createCore({ env, requestFrame: frames().requestFrame, createSession });
  const box = new FakeNode("div");
  const opened = [];
  const tests = [];
  const rows = createPackageRows({ presets: (loaded) => fillPresets(box, loaded, (pkg, ex) => opened.push([pkg, ex])), tests: (loaded) => tests.push(loaded.given) });
  let drawn = 0;
  core.subscribe((c) => {
    if (c === "status" && core.status !== "loading" && core.loaded && core.opened !== drawn) { drawn = core.opened; rows.draw(core.loaded); }
    else if (c === "text" && core.loaded) rows.follow(core.loaded);
  });
  core.add({ packages: { ...packages, rover }, glue: { path: SURVEY.glue, text: surveyGlue() } });
  await core.open();
  await settle();
  return { core, box, opened, tests, good };
}
const of = (box, pkg) => buttons(box).filter((b) => b.textContent.startsWith(`${pkg}/`));

test("a package fixed in the page lists its examples at once, and their buttons open them", async () => {
  const d = await brokenDesk();
  assert.equal(of(d.box, "rover").length, 0, "a package that did not load lists nothing");
  const others = buttons(d.box).length;
  assert.ok(others > 0, "the sound packages' examples are listed");
  const opens = d.core.opened;
  assert.equal((await d.core.applyFile("rover", "rover.dialect.js", d.good)).ok, true);
  await settle();
  assert.equal(d.core.opened, opens, "the workbench was not opened again");
  const fixed = of(d.box, "rover");
  assert.ok(fixed.length > 0, "the fixed package's examples");
  assert.equal(buttons(d.box).length, others + fixed.length);
  fixed[0].onclick();
  assert.equal(d.opened[0][0], "rover");
});

test("the rows are drawn once per set of package versions: a Program write leaves them, another package edit draws them again", async () => {
  const d = await brokenDesk();
  assert.equal((await d.core.applyFile("rover", "rover.dialect.js", d.good)).ok, true);
  await settle();
  const first = d.box.children[0], times = d.tests.length;
  assert.equal((await d.core.apply(d.core.text + "// a note")).ok, true);
  await settle();
  assert.equal(d.box.children[0], first, "the same buttons");
  assert.equal(d.tests.length, times);
  assert.equal((await d.core.applyFile("rover", "rover.dialect.js", d.good + "// another")).ok, true);
  await settle();
  assert.notEqual(d.box.children[0], first);
  assert.equal(d.tests.length, times + 1);
});
