// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// The editor's file picker (editor-panel.js over kit/core's package files): the Program's text, editable, and every
// package's files beside it, read only, grouped by package; the draft is kept while another file is looked at. On a
// real Core over the survey and the lens bench (a preset); none a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../../../core/core.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { textOf } from "../../../package/index.js";
import { env, lensPackage, surveyPackages, surveyGlue, SURVEY } from "./examples-fixture.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.own = ""; this.classList = { names: new Set(), toggle: (n, on) => { if (on) this.classList.names.add(n); else this.classList.names.delete(n); } }; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { this.children.push(...c); }
  replaceChildren(...c) { this.children = [...c]; this.own = ""; }
  get textContent() { return this.own + this.children.map((c) => c.textContent).join(""); }
  set textContent(t) { this.children = []; this.own = t; }
  scrollIntoView() {}
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { own: text }) };
const { createEditorPanel } = await import("../editor-panel.js");

const all = (n) => [n, ...n.children.flatMap(all)];
/** What is on the page: nothing under a hidden element. */
const shown = (n) => (n.hidden ? [] : [n, ...n.children.flatMap(shown)]);
const bytes = (s) => new TextEncoder().encode(s);

async function desk(open) {
  const core = createCore({ env, requestFrame: frames().requestFrame, createSession });
  const box = new FakeNode("div");
  const panel = createEditorPanel({ box: () => box, core });
  core.subscribe((c) => { if (c === "text") panel.show(); else if (c === "selection") panel.reveal(core.selection); });
  await open(core);
  panel.build();
  const find = (tag) => shown(box).find((n) => n.tag === tag);
  const select = () => find("select");
  const options = () => all(select()).filter((n) => n.tag === "option");
  const groups = () => all(select()).filter((n) => n.tag === "optgroup");
  /** Picks the option of a package's file (or the Program, with no package) as a person does. */
  const pick = (pkg, path) => {
    const group = groups().find((g) => g.attrs.label === (pkg ? `package ${pkg}` : "Program"));
    const option = all(group).find((n) => n.tag === "option" && n.textContent.startsWith(path));
    assert.ok(option, `an option for ${pkg}/${path}`);
    select().value = option.value;
    select().onchange();
  };
  const area = () => find("textarea");
  const button = (label) => shown(box).find((n) => n.tag === "button" && n.textContent === label);
  /** The lines of the read-only file shown. */
  const lines = () => shown(box).filter((n) => n.attrs.class === "ln").map((n) => n.children[1].textContent);
  const text = () => shown(box).map((n) => n.own).join("\n");
  return { core, panel, box, select, options, groups, pick, area, button, lines, text };
}
const surveyDesk = () => desk(async (core) => { core.add({ packages: surveyPackages(), glue: { path: SURVEY.glue, text: surveyGlue() } }); await core.open(); });
const lensDesk = () => desk(async (core) => { core.add({ packages: { lens: lensPackage() } }); await core.openPreset("lens", "examples/bench.js"); });
const source = (packages, pkg, path) => textOf(packages[pkg][path]);

test("the picker offers the workbench file first, then each package's files in a group of its own", async () => {
  const d = await surveyDesk();
  assert.deepEqual(d.groups().map((g) => g.attrs.label), ["Program", "package site", "package rover", "package tally", "package diagnostics"]);
  const [program, ...rest] = d.options();
  assert.match(program.textContent, /^workbench\.js .*editable/);
  assert.equal(rest.length, d.core.packageFiles().flatMap((p) => p.files).length);
  assert.ok(rest.some((o) => /^wb-package\.json/.test(o.textContent)));
  assert.equal(d.area().value, d.core.text, "the Program is what is shown at first");
});

test("a package file is shown line by line, marked read only, with no textarea and no Apply, Undo or Redo", async () => {
  const d = await surveyDesk();
  d.pick("rover", "rover.dialect.js");
  assert.equal(d.area(), undefined);
  for (const label of ["Apply", "Undo", "Redo"]) assert.equal(d.button(label), undefined, label);
  assert.deepEqual(d.lines(), source(surveyPackages(), "rover", "rover.dialect.js").split("\n").map((l) => l || " "));
  assert.match(d.text(), /read only/);
  assert.match(d.text(), /rover/);
});

test("the Program's draft is kept while another file is looked at, and Apply still builds it", async () => {
  const d = await surveyDesk();
  const area = d.area();
  const draft = `${area.value}\n// a draft\n`;
  area.value = draft;
  area.oninput();
  d.pick("site", "wb-package.json");
  assert.match(d.text(), /unapplied draft/);
  d.pick(null, "workbench.js");
  assert.equal(d.area(), area, "the same textarea");
  assert.equal(d.area().value, draft);
  assert.ok(d.button("Apply"));
  d.pick("site", "wb-package.json");
  d.pick(null, "workbench.js");
  assert.equal(d.area().value, draft);
});

test("no draft, no word of one", async () => {
  const d = await surveyDesk();
  d.pick("site", "wb-package.json");
  assert.doesNotMatch(d.text(), /unapplied draft/);
});

test("a write while another file is looked at reaches the Program's textarea, and not the file", async () => {
  const d = await lensDesk();
  d.pick("lens", "lens.dialect.js");
  const before = d.lines();
  assert.equal((await d.core.apply(`${d.core.text}\n// written\n`)).ok, true);
  assert.deepEqual(d.lines(), before);
  d.pick(null, "examples/bench.js");
  assert.match(d.area().value, /\/\/ written\n$/);
});

test("a preset: the example is the Program, editable, and the package's own copy of it is read only", async () => {
  const d = await lensDesk();
  assert.deepEqual(d.groups().map((g) => g.attrs.label), ["Program", "package lens"]);
  d.pick("lens", "examples/bench.js");
  assert.equal(d.area(), undefined);
  assert.deepEqual(d.lines(), textOf(lensPackage()["examples/bench.js"]).split("\n").map((l) => l || " "));
});

test("a tool's reveal in the Program brings the Program back, marked", async () => {
  const d = await surveyDesk();
  d.pick("site", "wb-package.json");
  d.panel.reveal({ file: "workbench.js", line: 1 });
  assert.ok(d.area(), "the Program is shown");
  assert.equal(d.select().value, "program");
  assert.equal(all(d.box).filter((n) => n.tag === "mark").length, 1);
  d.pick("site", "wb-package.json");
  d.panel.reveal(null);
  assert.equal(d.area(), undefined, "no selection leaves the file in front");
});

test("another workbench opened shows its own Program and its own files", async () => {
  const d = await surveyDesk();
  d.pick("site", "wb-package.json");
  d.core.add({ packages: { lens: lensPackage() } });
  await d.core.openPreset("lens", "examples/bench.js");
  d.panel.build();
  assert.ok(d.area());
  assert.equal(d.groups()[0].children.length, 1);
  assert.match(d.options()[0].textContent, /^examples\/bench\.js/);
});

test("a binary or very large file says so in place of its text", async () => {
  const files = lensPackage();
  const manifest = JSON.parse(textOf(files["wb-package.json"]));
  const d = await desk(async (core) => {
    const big = bytes("x".repeat(300_000));
    core.add({ packages: { lens: { ...files, "photo.bin": new Uint8Array([0xff, 0, 0x81]), "table.csv": big, "wb-package.json": bytes(JSON.stringify({ ...manifest, files: { ...manifest.files, "photo.bin": "sha256-x", "table.csv": "sha256-x" } })) } } });
    await core.open();
  });
  d.pick("lens", "photo.bin");
  assert.match(d.text(), /binary file \(3 bytes\): not shown/i);
  assert.deepEqual(d.lines(), []);
  d.pick("lens", "table.csv");
  assert.match(d.text(), /300000 bytes: too large to show/);
  assert.deepEqual(d.lines(), []);
});

test("packages alone, with no Program, show their files from the start", async () => {
  const d = await desk(async (core) => { core.add({ packages: surveyPackages(["site"]) }); await core.open(); });
  assert.deepEqual(d.groups().map((g) => g.attrs.label), ["package site"]);
  assert.equal(d.area(), undefined);
  assert.ok(d.lines().length > 0);
  assert.equal(d.select().value, d.options()[0].value);
});

test("two packages of one name are told apart by the label each was given under, in the picker and on the file", async () => {
  const d = await desk(async (core) => { core.add({ packages: { lens: lensPackage(), "lens-copy": lensPackage() } }); await core.open(); });
  assert.deepEqual(d.groups().map((g) => g.attrs.label), ["package lens (lens)", "package lens (lens-copy)"]);
  d.pick("lens (lens-copy)", "lens.dialect.js");
  assert.match(d.text(), /lens\.dialect\.js, package lens \(lens-copy\)/);
});
