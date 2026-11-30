// The dogfood's check, shown to accept a good hand-in of each task and to refuse what the rules forbid. The good files
// are the test's own: no leg is given them.

import { test } from "node:test";
import assert from "node:assert/strict";
import { checkHandIn } from "../check.js";
import { TASKS } from "../tasks.js";
import * as define from "../../../kit/define/index.js";

const NAMES = Object.keys(define);
const report = (/** @type {keyof typeof TASKS} */ task) => TASKS[task].sections.map((s, i) => `## ${i + 1}. ${s}\n\ntext\n`).join("\n");

const STUDIO = `import { workbench, page } from "kit/workbench";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";
import { transport } from "transport";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const kit = drums("kit").pad("snare", { decay: 0.2 });
  const orbits = loops("orbits").plays(lead).plays(bass).plays(kit)
    .ring("main", { beats: 8 })
    .mark("main", lead.in.note, { pitch: 60 })
    .mark("main", bass.in.note, { pitch: 36 })
    .mark("main", kit.in.hit, { drum: "snare" });
  const head = transport("head").bar({ beats: 8 });
  return workbench("studio")
    .part(lead).part(bass).part(kit).part(orbits).part(head)
    .wire(orbits.out.sends.kit.hit, kit.in.hit, { delay: true })
    .leave(orbits.out.sends.bass.note)
    .wireEach(orbits.out.sends)
    .wire(page.out["head.tempo"], head.in.tempo)
    .edge(head.frame.bar, orbits.frame.roll, { scale: [1, 3], anchor: "min" })
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [orbits.view.marks, head.view.playhead] } },
      { share: 1, cell: { tabs: ["controls", "readouts"] } },
    ] });
};
`;

const PRESS = `import { workbench } from "kit/workbench";
import { layout } from "layout";
import { face } from "face";
import { chart } from "chart";
import { label } from "label";

export default ($) => {
  const body = face("body").family("Serif");
  const head = face("head").family("Grotesk");
  const book = layout("book").face(body).face(head).page({ width: 140, height: 210 });
  const sales = chart("sales").bars([1, 2]);
  const note = label("note").words("Source").source("https://example.org/");
  return workbench("press")
    .part(body).part(head).part(book).part(sales).part(note)
    .wire(body.out.measures, book.in.metrics.body)
    .wire(head.out.measures, book.in.metrics.head)
    .edge(note.frame.card, sales.frame.plot, { scale: 1, anchor: ["center", "max"] })
    .clock("none")
    .show({ dir: "row", items: [
      { share: 3, cell: book.view.pages },
      { share: 1, cell: { tabs: [body.view.specimen, head] } },
      { share: 2, cell: { stack: [sales.view.figure, { view: note.view.caption, hits: "none" }] } },
    ] });
};
`;

const GAUGE = {
  "gauge.dialect.js": `import { defineDialect, exact } from "kit/define";\nexport const dialect = defineDialect({ name: "gauge" });\n`,
  "gauge.grammar.js": `import { defineGrammar, name } from "kit/define";\nimport { dialect } from "./gauge.dialect.js";\nexport const gauge = defineGrammar(dialect, {});\n`,
  "gauge.ui.js": `import { defineUI } from "kit/define";\nimport { gauge } from "./gauge.grammar.js";\nexport const ui = defineUI(gauge, { views: { face: { render: "./face.render.js", frame: "panel" } } });\n`,
  "gauge.runtime.js": `import { defineRuntime } from "kit/define";\nimport { gauge } from "./gauge.grammar.js";\nexport const runtime = defineRuntime(gauge, { clock: () => ({ demand: true }) });\n`,
  "example.js": `import { gauge } from "./gauge.grammar.js";\nexport default ($) => gauge("g");\n`,
};

/** The violations as `rule file:line`, for a task's files with its report beside them. */
const check = (/** @type {keyof typeof TASKS} */ task, /** @type {Record<string, string>} */ files) => checkHandIn(task, { "REPORT.md": report(task), ...files }, { defineNames: NAMES });
const studio = (/** @type {string} */ text) => check("studio", { "workbench.js": text });
const rules = (/** @type {ReturnType<typeof check>} */ r) => r.violations.map((v) => v.rule);
/** STUDIO with one part of it replaced; throws when the part is not there, so no case tests the good file by accident. */
const edit = (/** @type {string} */ was, /** @type {string} */ is, text = STUDIO) => { assert.ok(text.includes(was), `no '${was}' to replace`); return text.replace(was, is); };

test("a good hand-in of each task has no violation", () => {
  assert.deepEqual(studio(STUDIO).violations, []);
  assert.deepEqual(check("press", { "workbench.js": PRESS }).violations, []);
  assert.deepEqual(check("gauge", GAUGE).violations, []);
});

test("a file that does not parse is refused at its line", () => {
  const [v] = studio("export default ($) => {\n  return (;\n};\n").violations;
  assert.equal(v.rule, "parse");
  assert.equal(v.line, 2);
});

test("a missing file and a missing report heading are refused", () => {
  assert.deepEqual(rules(checkHandIn("studio", {}, { defineNames: NAMES })), ["file", "report"]);
  const r = checkHandIn("studio", { "workbench.js": STUDIO, "REPORT.md": report("studio").replace("Who is in control", "Control") }, { defineNames: NAMES });
  assert.deepEqual(rules(r), ["report"]);
});

test("the old glue is refused: its import, compose() and .frame()", () => {
  assert.deepEqual(rules(studio(edit(`from "kit/workbench"`, `from "kit/compose"`))), ["R3"]);
  assert.deepEqual(rules(studio(edit(`workbench("studio")`, `compose("studio")`))), ["R2", "R1"]);
  assert.deepEqual(rules(studio(edit(`.edge(head.frame.bar`, `.frame(head.frame.bar`))), ["R2"]);
  assert.deepEqual(rules(studio(edit(`.show({`, `.show(stack(orbits.view.marks)).show({`))), ["R2", "R1"]);
});

test("a call the draft does not name, page handed to .part, and a second .show are refused", () => {
  assert.deepEqual(rules(studio(edit(`.part(head)`, `.part(head).hits(head.view.playhead, "none")`))), ["R1"]);
  assert.deepEqual(rules(studio(edit(`.part(head)`, `.part(head).part(page)`))), ["R1"]);
  assert.deepEqual(rules(studio(edit(`.part(head)`, `.part(head).show(head)`))), ["R1"]);
  assert.deepEqual(rules(studio(edit(`.show({`, `.clock({`))), ["R1", "R1"], "no .show, and a clock the draft has no word for");
});

test("page.out anywhere but a wire's first argument is refused", () => {
  assert.deepEqual(rules(studio(edit(`["controls", "readouts"]`, `[page.out.tempo]`))), ["R1"]);
});

test("text where a handle goes is refused, wherever it is", () => {
  const cases = [
    edit(`kit.in.hit, { delay: true }`, `"kit.in.hit", { delay: true }`),
    edit(`.leave(orbits.out.sends.bass.note)`, `.leave("bass.note")`),
    edit(`.part(lead)`, `.part("lead")`),
    edit(`.edge(head.frame.bar,`, `.edge("bar",`),
    edit(`stack: [orbits.view.marks,`, `stack: ["marks",`),
    edit(`["controls", "readouts"]`, `["controls", "lead"]`),
    edit(`.mark("main", lead.in.note,`, `.mark("main", "lead.in.note",`),
    edit(`stack: [orbits.view.marks, head.view.playhead]`, `stack: [orbits.view.marks, { view: "playhead" }]`),
  ];
  for (const text of cases) assert.deepEqual(rules(studio(text)), ["R4"], text);
});

test("every view the page makes itself is accepted as a cell", () => {
  const tabs = define.GENERATED_VIEWS.map((v) => JSON.stringify(v)).join(", ");
  assert.deepEqual(studio(edit(`["controls", "readouts"]`, `[${tabs}]`)).violations, []);
});

test("hits takes its three values only", () => {
  assert.deepEqual(rules(check("press", { "workbench.js": edit(`hits: "none"`, `hits: "off"`, PRESS) })), ["R1"]);
});

test("a workbench file imports kit/workbench and the task's packages only", () => {
  assert.deepEqual(rules(studio(`import { x } from "kit/define";\n${STUDIO}`)), ["R3"]);
  assert.deepEqual(rules(studio(`import { chart } from "chart";\n${STUDIO}`)), ["R3"]);
  assert.deepEqual(rules(studio(edit(`const lead`, `await import("fs");\n  const lead`, edit(`($) => {`, `async ($) => {`)))), ["R3"]);
});

test("a workbench file with no workbench chain or no default export is refused", () => {
  assert.deepEqual(rules(studio(`import { tone } from "tone";\nexport default ($) => tone("a");\n`)), ["R1"]);
  assert.deepEqual(rules(studio(edit(`export default`, `export const file =`))), ["R1"]);
});

test("a chain held in a const and continued is still the workbench's", () => {
  const text = edit(`return workbench("studio")`, `const w = workbench("studio")`).replace(`] });\n};`, `] });\n  w.hits();\n  return w;\n};`);
  assert.deepEqual(rules(studio(text)), ["R1"]);
});

test("a package imports kit/define and its own files, only names kit/define has, and each file declares its part", () => {
  const with_ = (/** @type {string} */ file, /** @type {string} */ text) => check("gauge", { ...GAUGE, [file]: text });
  assert.deepEqual(rules(with_("example.js", `import { workbench } from "kit/workbench";\n${GAUGE["example.js"]}`)), ["R3"]);
  assert.deepEqual(rules(with_("gauge.grammar.js", `import { defineGrammar, definePanel } from "kit/define";\nexport const gauge = defineGrammar({}, {});\n`)), ["R1"]);
  assert.deepEqual(rules(with_("gauge.runtime.js", `export const runtime = {};\n`)), ["R1"]);
  assert.deepEqual(rules(with_("gauge.ui.js", `${GAUGE["gauge.ui.js"]}compose("w");\n`)), ["R2"]);
});

test("what is only read by hand is observed, not refused", () => {
  const o = check("press", { "workbench.js": PRESS }).observed;
  assert.deepEqual({ treeLiteral: o.treeLiteral, hits: o.hits, partPage: o.partPage, clock: o.clock }, { treeLiteral: true, hits: ["none"], partPage: false, clock: "none" });
  const held = studio(edit(`.show({`, `.show(tree) && ({`, edit(`return workbench`, `const tree = { dir: "row", items: [] };\n  return workbench`)));
  assert.equal(held.observed.treeLiteral, false);
  const gauge = check("gauge", GAUGE).observed;
  assert.deepEqual(gauge.keys, ["demand", "frame"]);
});
