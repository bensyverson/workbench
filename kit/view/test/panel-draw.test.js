// What a page draws of a solved panel (kit/panel's "What a page must do with a solved box"), as data: no DOM.
// The panels are no game's: a diagnostics list and a survey's tally.
import { test } from "node:test";
import assert from "node:assert/strict";
import { ui, solve, sendsOf } from "../../panel/index.js";
import { drawPanel, PANEL_STYLE } from "../panel-draw.js";
import { SCROLLBAR } from "../../panel/layout.js";
import { gestureOfSend } from "../panel-gesture.js";

/** @param {any} node @param {{ width?: number, height?: number, tabs?: Map<string, number> }} [o] */
const drawn = (node, { width = 240, height = 160, tabs = new Map() } = {}) => {
  const solved = solve(node, { width, height });
  assert.deepEqual(solved.diagnostics, []);
  return { solved, item: drawPanel(solved.root, tabs) };
};
/** Every item of a drawing. @param {any} item @returns {any[]} */
const all = (item) => [item, ...item.children.flatMap(all)];
/** A style as an object. @param {any} item @returns {Record<string, string>} */
const style = (item) => Object.fromEntries(String(item.css).split(";").filter(Boolean).map((p) => [p.slice(0, p.indexOf(":")), p.slice(p.indexOf(":") + 1)]));
const spans = (/** @type {any} */ item) => all(item).filter((i) => i.tag === "span");
const texted = (/** @type {any} */ item, /** @type {string} */ text) => all(item).find((i) => i.children.some((/** @type {any} */ c) => c.text === text));

test("each box is at the solver's place, relative to the box around it", () => {
  const { solved, item } = drawn(ui.col({ pad: 8, gap: 4 }, ui.text("Survey", { bold: true }), ui.row({ gap: 6 }, ui.text("found"), ui.text("3"))));
  const row = solved.root.children[1];
  const second = row.children[1];
  const drawnRow = item.children[1];
  assert.deepEqual([style(item).left, style(item).top, style(item).width, style(item).height], ["0px", "0px", `${solved.root.w}px`, `${solved.root.h}px`]);
  assert.deepEqual([style(drawnRow).left, style(drawnRow).top, style(drawnRow).width, style(drawnRow).height], [`${row.x}px`, `${row.y}px`, `${row.w}px`, `${row.h}px`]);
  assert.deepEqual([style(drawnRow.children[1]).left, style(drawnRow.children[1]).top, style(drawnRow.children[1]).width], [`${second.x - row.x}px`, `${second.y - row.y}px`, `${second.w}px`]);
});

test("each wrapped line is its own element at its own place, and nothing is left to the browser to wrap", () => {
  const { solved, item } = drawn(ui.col({ pad: 4 }, ui.text("a message long enough that the solver has to wrap it onto lines", { wrap: true, width: "fill", align: "end", color: "warn", bold: true })), { width: 120 });
  const box = solved.root.children[0];
  const lines = box.lines ?? [];
  assert.ok(lines.length > 2);
  const got = spans(item);
  assert.deepEqual(got.map((s) => s.text), lines.map((l) => l.text));
  assert.deepEqual(got.map((s) => [style(s).left, style(s).top]), lines.map((l) => [`${l.x - box.x}px`, `${l.y - box.y}px`]));
  assert.equal(new Set(got.map((s) => s.key)).size, lines.length);
  const text = item.children[0];
  assert.equal(style(text).color, "var(--panel-warn)");
  assert.equal(style(text)["font-weight"], "700");
});

test("colors are the theme's by name, and a line is drawn inside the box, taking no room", () => {
  const { item } = drawn(ui.col({ background: "shade", line: ["top", "left"] }, ui.row({ line: true }, ui.text("x"))));
  assert.equal(style(item).background, "var(--panel-shade)");
  assert.equal(style(item)["box-shadow"], "inset 0 1px 0 0 var(--panel-hair),inset 1px 0 0 0 var(--panel-hair)");
  assert.equal(style(item.children[0])["box-shadow"].split(",").length, 4);
  assert.equal(style(item.children[0]).background, undefined);
});

test("a scrolling box scrolls down over its content's height", () => {
  const { solved, item } = drawn(ui.col({ height: "fill", scroll: true }, ...Array.from({ length: 30 }, (_, i) => ui.text(`line ${i}`, { key: i }))), { height: 100 });
  assert.equal(style(item)["overflow-y"], "auto");
  assert.equal(style(item)["overflow-x"], "hidden");
  const spacer = item.children.find((i) => i.key === "content");
  assert.equal(style(spacer).height, `${solved.root.content}px`);
});

const table = (/** @type {number} */ rows) => ui.grid({ columns: [60, "fill"], gap: 2, pad: 4 },
  ui.gridRow({ header: true, line: "bottom" }, ui.text("code"), ui.text("message")),
  ui.gridRow({ header: true, background: "shade" }, ui.text("kind"), ui.text("text")),
  ...Array.from({ length: rows }, (_, i) => ui.gridRow({ key: i }, ui.text(`N0${i}`), ui.text("a value out of range"))));

test("header rows stay at the top of the box that scrolls, painted paper unless they name a color", () => {
  const { solved, item } = drawn(ui.col({ height: "fill", scroll: true }, table(30)), { height: 100 });
  const grid = solved.root.children[0];
  const [first, second, third] = grid.children;
  const rows = item.children[0].children;
  assert.deepEqual([style(rows[0]).position, style(rows[0]).top, style(rows[0])["margin-top"], style(rows[0])["margin-left"]], ["sticky", "0px", `${first.y - grid.y}px`, `${first.x - grid.x}px`]);
  assert.deepEqual([style(rows[1]).position, style(rows[1]).top, style(rows[1])["margin-top"]], ["sticky", `${second.y - first.y}px`, `${second.y - first.y - first.h}px`]);
  assert.equal(style(rows[0]).background, "var(--panel-paper)");
  assert.equal(style(rows[1]).background, "var(--panel-shade)");
  assert.equal(style(rows[2]).position, "absolute");
  assert.equal(style(rows[2]).top, `${third.y - grid.y}px`);
  assert.equal(style(rows[2]).background, undefined);
});

test("with no scrolling box around it, a header row does not move", () => {
  const { item } = drawn(ui.col({}, table(2)));
  assert.equal(style(item.children[0].children[0]).position, "absolute");
});

const tabbed = (/** @type {any} */ above) => ui.col({}, above, ui.tabs({ labels: ["open", "closed"] }, ui.text("two open"), ui.text("none closed")));

test("tabs: the labels at the solver's strip, the first child shown, and the person's choice by the box's identity", () => {
  const { solved, item } = drawn(tabbed(null));
  const box = solved.root.children[0];
  const tabs = item.children[0];
  const labels = tabs.children.filter((i) => i.tag === "button");
  assert.deepEqual(labels.map((l) => [style(l).left, style(l).top, style(l).width, style(l).height]), (box.strip ?? []).map((t) => [`${t.x - box.x}px`, `${t.y - box.y}px`, `${t.w}px`, `${t.h}px`]));
  assert.deepEqual(labels.map((l) => l.attrs["aria-selected"]), ["true", "false"]);
  const panes = tabs.children.filter((i) => i.tag !== "button");
  assert.deepEqual(panes.map((p) => style(p).visibility), [undefined, "hidden"]);
  const choice = /** @type {{ id: string, index: number }} */ (labels[1].meta?.tab);
  assert.equal(choice.index, 1);
  const chosen = new Map([[choice.id, choice.index]]);
  // something appears above the tabs on a later snapshot: the choice stays with the tabs
  const later = drawn(tabbed(ui.text("a note")), { tabs: chosen }).item.children[1];
  assert.deepEqual(later.children.filter((i) => i.tag !== "button").map((p) => style(p).visibility), ["hidden", undefined]);
  // a choice there is no child for shows the first
  const clamped = drawn(tabbed(null), { tabs: new Map([[choice.id, 7]]) }).item.children[0];
  assert.deepEqual(clamped.children.filter((i) => i.tag !== "button").map((p) => style(p).visibility), [undefined, "hidden"]);
});

/** A list of findings a person can act on, with every kind of send. */
const sending = () => ui.col({ send: { param: "shown", value: "all" } },
  ui.row({ key: "a", send: { edit: "arg.site.sample#0.worth", value: 2 } }, ui.text("first"), ui.button("mute", { send: { control: "mute", value: { value: true } } }), ui.button("off", { disabled: true, send: { param: "shown", value: "none" } })),
  ui.slider({ min: 0, max: 1, value: 0.5, send: { control: "gain", field: "level", value: { key: "a" } } }),
  ui.slider({ min: 0, max: 10, step: 2, value: 4, send: { param: "reach" } }),
  ui.slider({ min: 0, max: 1, value: 0, disabled: true, send: { param: "shown" } }),
  ui.meter({ min: 0, max: 8, value: 2, tone: "good" }));

test("what each box sends is the very gesture the load check judged, and a disabled one has none", () => {
  const node = sending();
  const { item } = drawn(node);
  const gestures = all(item).flatMap((i) => (i.meta?.press ?? i.meta?.bind ? [i.meta.press ?? i.meta.bind] : []));
  const judged = sendsOf(node).filter((s) => !s.disabled).map(gestureOfSend);
  assert.deepEqual(gestures, judged);
  assert.equal(all(item).filter((i) => i.meta?.off).length, 2);
});

test("a slider is a range input with the check's own attributes: no step is any number", () => {
  const { item } = drawn(sending());
  const sliders = all(item).filter((i) => i.tag === "input");
  assert.deepEqual(sliders.map((i) => i.attrs), [
    { type: "range", min: "0", max: "1", step: "any" },
    { type: "range", min: "0", max: "10", step: "2" },
    { type: "range", min: "0", max: "1", step: "any", disabled: "" },
  ]);
  assert.deepEqual(sliders.map((i) => i.value), ["0.5", "4", "0"]);
});

test("a button is a native button, outlined in its tone; a disabled one is off and gray", () => {
  const { item } = drawn(ui.col({}, ui.button("clear", { tone: "bad", send: { param: "shown", value: "none" } }), ui.button("clear", { disabled: true, tone: "bad" })));
  const [on, off] = item.children;
  assert.equal(on.tag, "button");
  assert.deepEqual([style(on)["box-shadow"], style(on).color, on.attrs.disabled], ["inset 0 0 0 1px var(--panel-bad)", "var(--panel-bad)", undefined]);
  assert.deepEqual([style(off)["box-shadow"], style(off).color, style(off).background, off.attrs.disabled], ["inset 0 0 0 1px var(--panel-hair)", "var(--panel-dim)", "var(--panel-shade)", ""]);
});

test("a scrolling box holds its children and its content's height, and no bar of the kit's own", () => {
  const list = (/** @type {number} */ n) => ui.col({ height: "fill", scroll: true }, ...Array.from({ length: n }, (_, i) => ui.text(`line ${i}`, { key: i })));
  for (const n of [30, 2]) {
    const { item } = drawn(list(n), { height: 100 });
    assert.deepEqual([item.meta, item.children.length], [undefined, n + 1]);
  }
});

test("the browser's own bar is the width the solver reserves, in the panel's colors", () => {
  const rule = (/** @type {string} */ selector) => PANEL_STYLE.split("\n").find((l) => l.startsWith(`${selector} {`)) ?? "";
  assert.ok(rule("wb-panel *::-webkit-scrollbar").includes(`width: ${SCROLLBAR}px;`));
  assert.ok(rule("wb-panel *::-webkit-scrollbar-thumb").includes("var(--panel-dim)"));
  assert.ok(rule("wb-panel *::-webkit-scrollbar-track").includes("var(--panel-shade)"));
  // either standard property, set to anything but auto, makes a newer engine drop the rules above
  const outside = PANEL_STYLE.split("\n").filter((l) => !l.startsWith("@supports not selector(::-webkit-scrollbar)")).join("\n");
  assert.deepEqual(outside.match(/scrollbar-(width|color): (?!auto)[^;]*/g), null);
  assert.doesNotMatch(PANEL_STYLE, /display: none/);
});

test("a meter fills its share of the solver's width", () => {
  const { solved, item } = drawn(ui.col({}, ui.meter({ min: 0, max: 8, value: 2, tone: "good" })));
  const [outline, fill] = item.children[0].children;
  assert.equal(style(outline).width, `${solved.root.children[0].w}px`);
  assert.equal(style(fill).width, `${solved.root.children[0].w / 4}px`);
  assert.equal(style(fill).background, "var(--panel-good)");
});

test("an item keeps its identity by its key, whatever is added before it", () => {
  const list = (/** @type {number[]} */ ids) => ui.col({}, ...ids.map((id) => ui.row({ key: id }, ui.text(`n${id}`))));
  const before = drawn(list([2, 3])).item.children.map((i) => i.key);
  const after = drawn(list([1, 2, 3])).item.children.map((i) => i.key);
  assert.deepEqual(after.slice(1), before);
  assert.equal(new Set(after).size, 3);
});

test("a slider is another element when what it sends to changes, and the same one when only other values do", () => {
  const key = (/** @type {any} */ send) => drawn(ui.col({}, ui.slider({ min: 0, max: 1, value: 0, send }))).item.children[0].key;
  const gain = { control: "gain", field: "level", value: { key: "a", at: 1 } };
  assert.equal(key(gain), key({ ...gain, value: { key: "a", at: 2 } }));
  for (const other of [{ ...gain, control: "tilt" }, { ...gain, field: "pan" }, { ...gain, value: { key: "b", at: 1 } }, { param: "gain" }]) assert.notEqual(key(gain), key(other));
});

test("a tally with nothing to press draws its text and no gesture", () => {
  const { item } = drawn(ui.col({ pad: 8 }, ui.text("Survey"), ui.piece.field("found", "3")));
  assert.ok(texted(item, "found"));
  assert.equal(all(item).filter((i) => i.meta).length, 0);
});
