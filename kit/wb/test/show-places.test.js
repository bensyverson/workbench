// What `show` says of where things land: each part's frames and extents, every edge, each view's frame, and where a
// stacked view lands in its box with what it takes of the pointer. The composition is not a game: a gauge's band
// stretched over a chart of another aspect, and a caption anchored in the chart's corner.

import { test } from "node:test";
import assert from "node:assert/strict";
import { show, formatShow, helpFor } from "../index.js";
import { hashText, MANIFEST_PATH } from "../../package/index.js";
import { ENV } from "../../../scripts/wb/env.js";

/** @param {string} name @param {string} frames  the Dialect's `frames` @param {string} views  its UI's @param {string} [edges] */
async function packaged(name, frames, views, edges = "") {
  const modules = {
    [`${name}.dialect.js`]: `import { defineDialect, exact } from "kit/define";

export const ${name}Dialect = defineDialect({ name: "${name}", numberType: "f64", text: () => "", targets: { js: { accepts: "*", compare: exact() } }, state: { t: "f64" },
  frames: ${frames},${edges ? `\n  edges: ${edges},` : ""}
});
`,
    [`${name}.grammar.js`]: `import { defineGrammar, name } from "kit/define";
import { ${name}Dialect } from "./${name}.dialect.js";

export const ${name} = defineGrammar(${name}Dialect, { root: "${name}", constructs: { ${name}: { opens: [name()], slots: {} } } });
`,
    [`${name}.ui.js`]: `import { defineUI } from "kit/define";
import { ${name} } from "./${name}.grammar.js";

export const ${name}UI = defineUI(${name}, { views: ${views} });
`,
  };
  const files = Object.fromEntries(await Promise.all(Object.entries(modules).map(async ([path, text]) => [path, await hashText(text)])));
  const element = Object.fromEntries(await Promise.all(["view.js"].map(async (path) => [path, await hashText("export {};\n")])));
  const manifest = { name, version: "0.1.0", kit: "0.5", entry: { dialect: `${name}.dialect.js`, grammar: `${name}.grammar.js`, ui: `${name}.ui.js` }, modules: ["view.js"], files: { ...files, ...element } };
  return { ...modules, "view.js": "export {};\n", [MANIFEST_PATH]: JSON.stringify(manifest, null, 2) };
}

const box = (/** @type {number} */ w, /** @type {number} */ h) => `{ dims: 2, note: "n", extent: () => ({ min: [0, 0], max: [${w}, ${h}] }) }`;
const view = (/** @type {string} */ name, /** @type {string} */ frame, more = "") => `{ element: "${name}-face", module: "./view.js", frame: "${frame}"${more} }`;

const FILE = `import { workbench } from "kit/workbench";
import { chart } from "chart";
import { gauge } from "gauge";
import { caption } from "caption";

export default () => {
  const c = chart("plot"), g = gauge("band"), t = caption("title");
  return workbench("board").part(c).part(g).part(t)
    .edge(g.frame.scale, c.frame.px, "stretch")
    .edge(t.frame.text, c.frame.px, { scale: 1, anchor: "min", offset: [4, 8] })
    .show({ stack: [c.view.face, g.view.face, { view: t.view.face, hits: "none" }] });
};
`;

async function board(text = FILE) {
  return {
    glue: { path: "board.js", text },
    packages: {
      chart: await packaged("chart", `{ px: ${box(200, 128)}, cell: { dims: 2, note: "n" } }`, `{ face: ${view("chart", "px")} }`, `() => [{ from: "cell", to: "px", scale: 8, offset: [0, 0] }]`),
      gauge: await packaged("gauge", `{ scale: ${box(100, 1)} }`, `{ face: ${view("gauge", "scale", ', hits: "all"')} }`),
      caption: await packaged("caption", `{ text: ${box(160, 24)} }`, `{ face: ${view("caption", "text")} }`),
    },
  };
}

test("show lists each part's frames with their extents, every edge, and each view's frame", async () => {
  const shown = await show(await board(), ENV);
  assert.deepEqual(shown.diagnostics.filter((d) => d.severity === "error").map((d) => d.text), []);
  const rows = formatShow(shown);
  assert.match(rows, /^ {2}frame +plot\.frame\.px +2-D, \[0, 0\] to \[200, 128\]$/m);
  assert.match(rows, /^ {2}frame +plot\.frame\.cell +2-D, no extent$/m);
  assert.match(rows, /^ {2}view +band\.view\.face +custom element, draws in band\.frame\.scale$/m);
  assert.match(rows, /^edge +plot\.frame\.cell → plot\.frame\.px \{ scale: 8, offset: 0 \}, from chart's edges$/m);
  assert.match(rows, /^edge +band\.frame\.scale → plot\.frame\.px \{ scale: \[2, 128\], offset: 0 \}, from "stretch"$/m);
  assert.match(rows, /^edge +title\.frame\.text → plot\.frame\.px \{ scale: 1, offset: \[4, 8\] \}, from an anchor$/m);
});

test("show says where each stacked view lands in its box, and what it takes of the pointer", async () => {
  const shown = await show(await board(), ENV);
  const rows = formatShow(shown);
  assert.match(rows, /^stacked +plot\.view\.face +the box: plot\.frame\.px, \[0, 0\] to \[200, 128\]; hits marked$/m);
  assert.match(rows, /^stacked +band\.view\.face +over plot\.view\.face, at \[0, 0\] to \[200, 128\]; hits all$/m);
  assert.match(rows, /^stacked +title\.view\.face +over plot\.view\.face, at \[4, 8\] to \[164, 32\]; hits none$/m);
  assert.deepEqual(shown.stacks.map((s) => [s.view, s.over, s.min, s.max, s.hits]), [
    ["plot.view.face", null, [0, 0], [200, 128], "marked"],
    ["band.view.face", "plot.view.face", [0, 0], [200, 128], "all"],
    ["title.view.face", "plot.view.face", [4, 8], [164, 32], "none"],
  ]);
});

test("a view its edge mirrors says which way, and lands inside the same box", async () => {
  const shown = await show(await board(FILE.replace(`{ scale: 1, anchor: "min", offset: [4, 8] }`, `{ scale: [-1, 1], offset: [180, 8] }`)), ENV);
  assert.match(formatShow(shown), /^stacked +title\.view\.face +over plot\.view\.face, at \[20, 8\] to \[180, 32\], mirrored in x; hits none$/m);
});

test("a package folder's views are listed once, in its reference", async () => {
  const shown = await show({ package: { root: "chart", files: (await board()).packages.chart } }, ENV);
  const rows = formatShow(shown);
  assert.match(rows, /^- `<part>\.view\.face`: custom element, draws in the frame `px`\.$/m);
  assert.doesNotMatch(rows, /^(view|control) /m);
  assert.deepEqual(shown.packages[0].views, ["face (custom element)"]);
});

test("`help workbench` points at the workbench file's reference", () => {
  const text = String(helpFor("workbench"));
  assert.match(text, /<kit>\/kit\/workbench\/README\.md/);
  assert.match(text, /<kit>\/kit\/API\.md/);
});
