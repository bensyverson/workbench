// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A package's render view sits on light paper in both themes (kit/view): the shell's own style, and what the page's
// stylesheet adds where a stack or a rule of the page's own reaches in. A browser paints; here the sheets are read.
// Serves any workbench with a render view; the kit's panels, which follow the theme, are the other side.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const defined = new Map();
globalThis.customElements = { get: (tag) => defined.get(tag), define: (tag, cls) => defined.set(tag, cls) };
globalThis.HTMLElement = class { addEventListener() {} };
await import("../../../view/shell.js");

/** The style the shell puts in a page's head as its first element connects. */
function shellStyle() {
  const added = [];
  const doc = { getElementById: () => null, head: { appendChild: (e) => added.push(e) }, createElement: () => ({}), addEventListener() {} };
  const Shell = defined.get("wb-view");
  const el = new Shell();
  Object.defineProperty(el, "ownerDocument", { value: doc });
  el.connectedCallback();
  return added[0].textContent;
}

const rules = (css) => [...css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(([, selector, body]) => ({
  selectors: selector.trim().split(/,(?![^()]*\))/).map((s) => s.trim()),
  props: Object.fromEntries(body.split(";").map((d) => d.trim()).filter(Boolean).map((d) => [d.slice(0, d.indexOf(":")).trim(), d.slice(d.indexOf(":") + 1).trim()])),
}));
/** The declarations of every rule with exactly this selector. */
const of = (css, selector) => Object.assign({}, ...rules(css).filter((r) => r.selectors.includes(selector)).map((r) => r.props));

const CSS = readFileSync(new URL("../host.css", import.meta.url), "utf8");
/** The page's light color names, as its first :root declares them. */
const LIGHT = Object.fromEntries(Object.entries(rules(CSS).find((r) => r.selectors.includes(":root")).props).filter(([k]) => ["--bg", "--fill", "--ink", "--ink-2", "--accent", "--hair", "--code-bg"].includes(k)));

test("the shell puts a render view on light paper, with native widgets drawn light, at no specificity", () => {
  const paper = of(shellStyle(), ":where(wb-view)");
  assert.equal(paper["color-scheme"], "light", "selects and inputs are drawn light");
  assert.equal(paper.background, LIGHT["--bg"]);
  assert.equal(paper.color, LIGHT["--ink"], "text the view gives no color is dark on it");
});

test("the paper is a render view's alone: nothing of it reaches a kit panel", () => {
  const all = rules(shellStyle()).filter((r) => r.props["color-scheme"] || r.props.background);
  assert.ok(all.length, "there is a paper rule");
  for (const r of all) for (const s of r.selectors) assert.doesNotMatch(s, /wb-panel/);
});

test("the page's own color names are the light ones on that paper, so its rules that reach into a view read there", () => {
  assert.equal(Object.keys(LIGHT).length, 7, "the test reads the page's light names");
  for (const selector of ["wb-view", ".view-stack:has(wb-view)"]) {
    const props = of(CSS, selector);
    for (const [name, value] of Object.entries(LIGHT)) assert.equal(props[name], value, `${selector} ${name}`);
  }
});

test("a panel's color names are declared again on a render view, with their light values, so one that uses them reads on its paper", () => {
  // a name set on :root as var(--ink) is resolved there, dark in the dark theme, and inherited so: the view declares it anew
  const light = Object.fromEntries(CSS.replace(/@media[\s\S]*?\n/g, "\n").split("}").flatMap((r) => [...r.matchAll(/(--panel-[\w-]+):\s*([^;}]+)/g)].map(([, k, v]) => [k, v.trim()])));
  assert.equal(Object.keys(light).length, 9, "the test reads a panel's nine color names");
  const view = of(CSS.replace(/@media[\s\S]*?\n/g, "\n"), "wb-view");
  for (const [name, value] of Object.entries(light)) assert.equal(view[name], value, name);
  for (const [, block] of CSS.matchAll(/@media \(prefers-color-scheme: dark\) \{(.*)\}\n/g)) assert.doesNotMatch(block, /wb-view/, "no dark value is the view's");
});

test("a stack with a render view is one sheet of paper, and no layer's own paper hides the layers under it", () => {
  const stack = of(CSS, ".view-stack:has(wb-view)");
  assert.deepEqual([stack.background, stack.color, stack["color-scheme"]], [LIGHT["--bg"], LIGHT["--ink"], "light"]);
  assert.equal(of(CSS, ".view-layer wb-view").background, "transparent");
});

test("an unframed render view scrolls what overflows it, so its paper is under all of it", () => {
  assert.equal(of(CSS, ".view-fit > .view-slot:not(.framed):not(.generated) > wb-view").overflow, "auto");
  assert.equal(of(CSS, ".view-slot:not(.framed):not(.generated) > wb-view").overflow, undefined, "a stack's layers, whose slots are never framed, do not scroll");
});

test("the dock's close buttons are not faded", () => {
  assert.equal(of(CSS, ".dock-x").opacity, undefined);
});

test("the pins panel's clock, recolored for the paper, still reads T and the seconds apart", async () => {
  // by URL, so the example's untyped module stays out of the type check
  const { render } = await import(new URL("../../../../examples/render/pins/pins-panel.js", import.meta.url).href);
  const markup = render({ T: 1.5, status: { paused: true }, params: {}, state: { title: "", gain: 0.5, on: false, mode: "soft" } });
  assert.match(markup, />T 1\.50 s, paused</);
});
