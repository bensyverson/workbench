// @ts-nocheck: a stand-in DOM and generated builders, which TypeScript cannot follow here.
// What a stacked view takes of the pointer (`hits`, issue TarsN5), on a label stacked over a chart: the composed
// record's `hits` as the stage writes it on each layer, and the page's own stylesheet (host.css) applied to the
// elements of a render view. Neither is a game. A browser's hit test is not run here: the sheet's cascade is.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { defineUI } from "../../../define/index.js";
import { workbench, composedOf } from "../../../workbench/index.js";
import { tiny } from "../../../workbench/test/helpers.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.style = { setProperty() {} }; this.parentNode = null; this.classList = { toggle() {} }; this.className = ""; }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren() { this.children = []; }
  addEventListener() {}
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
globalThis.customElements = { get: () => true };
const { createViewStage } = await import("../view-stage.js");

// ---- the label over the chart ----
const box = (w, h) => ({ dims: 2, note: "a box", extent: () => ({ min: [0, 0], max: [w, h] }) });
const Chart = tiny("chart", {}, { plot: box(192, 128) });
const Label = tiny("label", {}, { text: box(160, 24) });
defineUI(Chart, { views: { plot: { element: "chart-plot", module: "./plot.js", frame: "plot" } } });
defineUI(Label, { views: { title: { element: "label-title", module: "./title.js", frame: "text" } } });

/** The composed layout of the label stacked over the chart, the label's item written with `hits` or not. */
function layout(hits) {
  const chart = Chart("chart"), label = Label("label");
  const item = hits === undefined ? label.view.title : { view: label.view.title, hits };
  const w = workbench("t").part(chart).part(label).edge(label.frame.text, chart.frame.plot, { scale: 1, offset: [16, 4] }).show({ stack: [chart.view.plot, item] });
  return composedOf(w.build()).composed.layout;
}

/** Each layer the stage built, bottom first. */
function layers(hits) {
  const session = { viewInstant: () => [], viewSnapshot: () => null, recordOf: () => ({}), partText: () => "", viewEvent: () => [], stack: () => ({ ok: false, message: "no frames here" }) };
  const root = new FakeNode("div");
  createViewStage({ box: root, layout: layout(hits), session, moduleUrl: () => ({ url: "x" }), importModule: () => new Promise(() => {}), listed: () => {}, generated: () => null, live: () => true });
  const all = (n) => (n instanceof FakeNode ? [n, ...n.children.flatMap(all)] : []);
  return all(root).filter((n) => String(n.attrs.class ?? n.className).split(" ").includes("view-layer"));
}

// ---- the page's stylesheet, as far as pointer-events goes ----
const CSS = readFileSync(new URL("../host.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** Splits at `sep` outside any parentheses. */
function split(text, sep) {
  const out = [];
  let depth = 0, from = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "(") depth++;
    else if (text[i] === ")") depth--;
    else if (!depth && text[i] === sep) { out.push(text.slice(from, i)); from = i + 1; }
  }
  return [...out, text.slice(from)].map((s) => s.trim()).filter(Boolean);
}
const RULES = [...CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)].flatMap(([, selectors, body], order) => {
  const m = /(?:^|;)\s*pointer-events:\s*([a-z]+)\s*(!important)?/.exec(body);
  return m ? split(selectors, ",").map((selector) => ({ selector, value: m[1], important: !!m[2], order })) : [];
});

const SIMPLE = /^(\*|\.[\w-]+|\[[\w-]+(?:="[^"]*")?\]|:is\((.*)\)|[a-z][\w-]*)/;
/** Whether one compound selector matches an element, and its specificity (classes and attributes, then tags). */
function compound(text, el) {
  let rest = text, spec = [0, 0];
  while (rest) {
    // `:is(…)` may hold its own parentheses: take it whole
    const m = rest.startsWith(":is(") ? [rest.slice(0, rest.lastIndexOf(")") + 1), null, rest.slice(4, rest.lastIndexOf(")"))] : SIMPLE.exec(rest);
    assert.ok(m, `this test reads no selector like '${rest}'`);
    const s = m[0];
    if (s.startsWith(":is(")) {
      const inner = split(m[2], ",").map((x) => matches(x, el)).filter(Boolean);
      if (!inner.length) return null;
      const best = inner.sort((a, b) => b[0] - a[0] || b[1] - a[1])[0];
      spec = [spec[0] + best[0], spec[1] + best[1]];
    } else if (s.startsWith(".")) { if (!(el.attrs.class ?? "").split(" ").includes(s.slice(1))) return null; spec[0]++; }
    else if (s.startsWith("[")) {
      const [, name, value] = /^\[([\w-]+)(?:="([^"]*)")?\]$/.exec(s);
      if (!(name in el.attrs) || (value !== undefined && el.attrs[name] !== value)) return null;
      spec[0]++;
    } else if (s !== "*") { if (el.tag !== s) return null; spec[1]++; }
    rest = rest.slice(s.length);
  }
  return spec;
}
/** Whether a selector of compounds joined by spaces matches `el`, and its specificity. */
function matches(selector, el) {
  const parts = split(selector, " ");
  let at = compound(parts.pop(), el), node = el.parent;
  if (!at) return null;
  while (parts.length) {
    const part = parts.pop();
    let hit = null;
    while (node && !(hit = compound(part, node))) node = node.parent;
    if (!hit) return null;
    at = [at[0] + hit[0], at[1] + hit[1]];
    node = node.parent;
  }
  return at;
}
/** `pointer-events` as the sheet computes it for an element: its own winning declaration, else its parent's value. */
function computed(el) {
  const won = RULES.map((r) => ({ ...r, spec: matches(r.selector, el) })).filter((r) => r.spec)
    .sort((a, b) => Number(b.important) - Number(a.important) || b.spec[0] - a.spec[0] || b.spec[1] - a.spec[1] || b.order - a.order)[0];
  return won ? won.value : el.parent ? computed(el.parent) : "auto";
}

/** One element under another, as the sheet sees it. */
const element = (tag, attrs, parent) => ({ tag, attrs, parent });
/** A stage layer's content as a render view lands: slot, shell, svg, and what the markup holds. */
function content(layer, shellAttrs = {}) {
  const root = element("div", { class: String(layer.attrs.class ?? layer.className), ...(layer.attrs["data-hits"] ? { "data-hits": layer.attrs["data-hits"] } : {}) }, null);
  const slot = element("div", { class: "view-slot" }, root);
  const shell = element("wb-view", shellAttrs, slot);
  const svg = element("svg", {}, shell);
  const marked = (tag, attrs = {}) => element(tag, attrs, svg);
  const grip = marked("circle", { "wb-grip": "g" });
  return {
    root, slot, shell, svg, grip,
    inGrip: element("path", {}, element("g", { "wb-grip": "g" }, svg)),
    control: marked("rect", { "wb-control": "c" }),
    param: marked("rect", { "wb-param": "p" }), edit: marked("text", { "wb-edit": "arg.a" }), button: marked("button"), input: marked("input"), select: marked("select"), textarea: marked("textarea"),
    link: marked("a", { href: "#x" }), anchor: marked("a"), focusable: marked("g", { tabindex: "0" }), editable: marked("div", { contenteditable: "true" }),
    plain: marked("rect"), text: marked("text"),
    drag: marked("g", { "wb-drag": "m" }), inDrag: element("path", {}, element("g", { "wb-drag": "m" }, svg)),
    target: marked("rect", { "wb-over": "{}" }), inTarget: element("text", {}, element("g", { "wb-over": "{}" }, svg)),
  };
}
const takes = (el) => computed(el) !== "none";
const MARKED = ["grip", "inGrip", "control", "param", "edit", "button", "input", "select", "textarea", "link", "focusable", "editable", "drag", "inDrag"];
const UNMARKED = ["root", "slot", "shell", "svg", "anchor", "plain", "text", "target", "inTarget"];

test("the stage writes each stacked view's resolved hits on its layer", () => {
  assert.deepEqual(layers().map((l) => l.attrs["data-hits"]), ["marked", "marked"]);
  assert.deepEqual(layers("all").map((l) => l.attrs["data-hits"]), ["marked", "all"]);
  assert.deepEqual(layers("none").map((l) => l.attrs["data-hits"]), ["marked", "none"]);
});

test("a Grip of the chart under the label is reachable by default: the label takes no pointer but at its marked elements", () => {
  const [bottom, top] = layers().map((l) => content(l));
  for (const name of UNMARKED) assert.equal(takes(top[name]), false, `the label's ${name} lets the pointer through`);
  assert.equal(takes(bottom.grip), true, "the chart's Grip beneath takes it");
  for (const name of MARKED) assert.equal(takes(top[name]), true, `the label's own ${name} takes it`);
});

test("under hits all the label takes every hit in its box, so the chart's Grip is unreachable", () => {
  const [, top] = layers("all").map((l) => content(l));
  for (const name of [...UNMARKED, ...MARKED]) assert.equal(takes(top[name]), true, name);
});

test("under hits none the label's own Grip is unreachable, and so is every other element of it", () => {
  const [bottom, top] = layers("none").map((l) => content(l));
  for (const name of [...UNMARKED, ...MARKED]) assert.equal(takes(top[name]), false, name);
  assert.equal(takes(bottom.grip), true);
});

test("while a drag is held, its view's targets take the hit test the drag finds them by, but under hits none", () => {
  const dragging = { "wb-dragging": "" };
  const top = content(layers()[1], dragging);
  assert.equal(takes(top.target), true);
  assert.equal(takes(top.inTarget), true, "and what a target holds");
  assert.equal(takes(top.plain), false, "no other element");
  const none = content(layers("none")[1], dragging);
  assert.equal(takes(none.target), false);
});
