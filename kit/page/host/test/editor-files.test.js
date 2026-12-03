// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// The editor's file picker (editor-panel.js over kit/core's package files): the Program's text and every package's
// files beside it, grouped by package, each text file editable with a draft of its own that is kept while the others
// are looked at and while writes, applies and undos move the texts under it; the manifest is read only. On a real Core
// over the survey and the lens bench (a preset); none a founding one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createCore } from "../../../core/core.js";
import { createSession } from "../session.js";
import { frames } from "../../fixtures/bench.js";
import { textOf, hashText } from "../../../package/index.js";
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
  const saved = [];
  const panel = createEditorPanel({ box: () => box, core, save: async (file) => { saved.push(file); return { kind: "ok", text: `downloaded ${file.name}` }; } });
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
  /** Types a draft into the textarea shown. */
  const type = (value) => { area().value = value; area().oninput(); };
  /** Presses a button of what is shown, and waits for what it asks. */
  const press = async (label) => { button(label).onclick(); await settle(); };
  return { core, panel, box, saved, select, options, groups, pick, area, button, lines, text, type, press };
}
const settle = async () => { for (let i = 0; i < 200; i++) await new Promise((r) => setTimeout(r, 1)); };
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

test("a package's manifest is shown line by line, marked read only with why, with no textarea and no Apply, Undo or Redo", async () => {
  const d = await surveyDesk();
  d.pick("rover", "wb-package.json");
  assert.equal(d.area(), undefined);
  for (const label of ["Apply", "Undo", "Redo"]) assert.equal(d.button(label), undefined, label);
  assert.deepEqual(d.lines(), source(surveyPackages(), "rover", "wb-package.json").split("\n").map((l) => l || " "));
  assert.match(d.text(), /read only/);
  assert.match(d.text(), /the kit writes its hashes/);
  assert.match(d.text(), /rover/);
});

test("a package's text file is edited in place of the Program, with Apply, Undo and Redo", async () => {
  const d = await surveyDesk();
  d.pick("rover", "rover.dialect.js");
  assert.equal(d.area().value, source(surveyPackages(), "rover", "rover.dialect.js"));
  assert.match(d.text(), /editable/);
  assert.doesNotMatch(d.text(), /read only/);
  assert.equal(d.button("Undo").disabled, true);
  for (const label of ["Apply", "Redo"]) assert.ok(d.button(label), label);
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
  const before = d.area().value;
  assert.equal((await d.core.apply(`${d.core.text}\n// written\n`)).ok, true);
  assert.equal(d.area().value, before);
  d.pick(null, "examples/bench.js");
  assert.match(d.area().value, /\/\/ written\n$/);
});

test("a preset: the example is the Program, and the package's own copy of it is a file of its own, which says so", async () => {
  const d = await lensDesk();
  assert.deepEqual(d.groups().map((g) => g.attrs.label), ["Program", "package lens"]);
  const program = d.area();
  d.pick("lens", "examples/bench.js");
  assert.notEqual(d.area(), program);
  assert.equal(d.area().value, textOf(lensPackage()["examples/bench.js"]));
  assert.match(d.text(), /does not change the Program/);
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

const LIB = ["rover", "rover.runtime.js"];
const faster = (t) => t.replace("const SPEED = 30", "const SPEED = 60");
const noted = (t) => `${t}// a note\n`;
const reach = (t, n) => t.replace(/"reach", \{ value: \d+/, `"reach", { value: ${n}`);
/** The paths the picker marks as holding an unapplied draft. */
const marked = (d) => d.options().filter((o) => /unapplied draft/.test(o.textContent)).map((o) => o.textContent.split(" ")[0]).sort();

test("each file and the Program keep drafts of their own across switching, and the picker marks which have one", async () => {
  const d = await surveyDesk();
  const program = noted(d.area().value);
  d.type(program);
  d.pick(...LIB);
  const runtime = faster(d.area().value);
  d.type(runtime);
  d.pick("rover", "LICENSE");
  const license = noted(d.area().value);
  d.type(license);
  d.pick(...LIB);
  assert.equal(d.area().value, runtime);
  assert.match(d.text(), /edited: Apply loads a new version/);
  d.pick(null, "workbench.js");
  assert.equal(d.area().value, program);
  d.pick("rover", "LICENSE");
  assert.equal(d.area().value, license);
  assert.deepEqual(marked(d), ["LICENSE", "rover.runtime.js", "workbench.js"]);
});

test("Apply of a file loads it as a new version, and the other drafts, the Program's too, stay", async () => {
  const d = await surveyDesk();
  const program = noted(d.core.text);
  d.type(program);
  d.pick("rover", "LICENSE");
  const license = noted(d.area().value);
  d.type(license);
  d.pick(...LIB);
  const runtime = faster(d.area().value);
  d.type(runtime);
  const run = d.core.run;
  await d.press("Apply");
  assert.notEqual(d.core.run, run);
  assert.equal(d.core.readPackageFile(...LIB).text, runtime);
  assert.equal(d.area().value, runtime);
  assert.doesNotMatch(d.text(), /edited:/);
  assert.equal(d.button("Undo").disabled, false);
  assert.deepEqual(marked(d), ["LICENSE", "workbench.js"]);
  d.pick("rover", "LICENSE");
  assert.equal(d.area().value, license);
  d.pick(null, "workbench.js");
  assert.equal(d.area().value, program);
});

test("a refused Apply of a file keeps the draft", async () => {
  const d = await surveyDesk();
  d.pick(...LIB);
  const broken = `${d.area().value}\n)\n`;
  d.type(broken);
  await d.press("Apply");
  assert.equal(d.area().value, broken);
  assert.match(d.text(), /edited:/);
});

test("Program writes leave a file's draft, and Undo from a file keeps the Program's draft, rebased", async () => {
  const d = await surveyDesk();
  d.pick(...LIB);
  const runtime = noted(d.area().value);
  d.type(runtime);
  const first = d.core.text;
  assert.equal((await d.core.apply(reach(first, 8))).ok, true);
  assert.equal(d.area().value, runtime);
  d.pick(null, "workbench.js");
  d.type(noted(d.core.text));
  d.pick(...LIB);
  await d.press("Undo");
  assert.equal(d.core.text, first);
  assert.equal(d.area().value, runtime);
  d.pick(null, "workbench.js");
  assert.equal(d.area().value, noted(first), "the Program's draft takes the undo");
});

test("a successful Undo or Redo does not take a draft's place: it is rebased, or kept under a note", async () => {
  const d = await surveyDesk();
  d.pick(...LIB);
  const original = d.area().value;
  d.type(faster(original));
  await d.press("Apply");
  // a draft that meets what Undo changes
  const mine = d.area().value.replace("const SPEED = 60", "const SPEED = 90");
  d.type(mine);
  await d.press("Undo");
  assert.equal(d.core.readPackageFile(...LIB).text, original);
  assert.equal(d.area().value, mine);
  assert.match(d.text(), /changed under this draft/);
  await d.press("Redo");
  assert.equal(d.area().value, mine);
  assert.doesNotMatch(d.text(), /changed under/);
  // one that does not meet it
  d.type(noted(faster(original)));
  await d.press("Undo");
  assert.equal(d.area().value, noted(original));
  assert.doesNotMatch(d.text(), /changed under/);
});

for (const [label, file] of [["a package file", LIB], ["the Program", [null, "workbench.js"]]]) {
  test(`what a person types while their Apply of ${label} builds stays, as a draft on what they applied`, async () => {
    const d = await surveyDesk();
    d.pick(...file);
    const submitted = noted(d.area().value);
    d.type(submitted);
    d.button("Apply").onclick();
    const more = noted(submitted);
    d.type(more);
    await settle();
    assert.equal(d.area().value, more);
    assert.doesNotMatch(d.text(), /changed under/);
    assert.match(d.text(), /edited:/);
  });
}

for (const [label, file] of [["a package file", LIB], ["the Program", [null, "workbench.js"]]]) {
  for (const [how, typed] of [["takes the change back", (before) => before], ["takes the change back and types elsewhere", (before) => noted(before)]]) {
    test(`a person who ${how} while their Apply of ${label} builds keeps what they typed`, async () => {
      const d = await surveyDesk();
      d.pick(...file);
      const before = d.area().value;
      d.type(`// first\n${before}`);
      d.button("Apply").onclick();
      d.type(typed(before));
      await settle();
      assert.equal(d.area().value, typed(before));
      assert.match(d.text(), /edited:/);
      assert.doesNotMatch(d.text(), /changed under/);
    });
  }
}

test("a file with CRLF line endings is not a draft until it is typed in", async () => {
  const files = lensPackage();
  const manifest = JSON.parse(textOf(files["wb-package.json"]));
  const crlf = textOf(files.LICENSE).replace(/\n/g, "\r\n");
  const hash = await hashText(crlf);
  const d = await desk(async (core) => {
    core.add({ packages: { lens: { ...files, LICENSE: crlf, "wb-package.json": JSON.stringify({ ...manifest, files: { ...manifest.files, LICENSE: hash } }) } } });
    await core.openPreset("lens", "examples/bench.js");
  });
  d.pick("lens", "LICENSE");
  assert.equal(d.area().value, textOf(files.LICENSE));
  assert.doesNotMatch(d.text(), /edited/);
  assert.deepEqual(marked(d), []);
});

test("a package downloads as its bundle from any of its files, the read only ones too, and drafts are said to be left out", async () => {
  const d = await surveyDesk();
  d.pick("rover", "wb-package.json");
  await d.press("Download package");
  assert.equal(d.saved[0].name, "rover.bundle.json");
  assert.match(d.text(), /downloaded rover\.bundle\.json/);
  d.pick(...LIB);
  d.type(faster(d.area().value));
  await d.press("Download package");
  assert.doesNotMatch(textOf(d.saved[1].bytes), /const SPEED = 60/);
  assert.match(d.text(), /unapplied drafts are not in it/);
});
