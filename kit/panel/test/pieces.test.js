import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import * as pieces from "../pieces.js";
import { report } from "../report.js";
import { inspect } from "../solve.js";
import { sendsOf, ui as typed } from "../ui.js";

const ui = /** @type {any} */ (typed);
const cell = { width: 320, height: 200 };

/** Solves a node that must have no error and no problem. @param {any} node */
const clean = (node, size = cell) => {
  const solved = inspect(node, size);
  assert.deepEqual([solved.diagnostics, solved.problems], [[], []], report(solved).lines.join("\n"));
  return solved.root;
};
const texts = (/** @type {any} */ box) => /** @type {string[]} */ ([...(box.type === "text" ? [box.text] : []), ...box.children.flatMap(texts)]);

test("the kit ships heading, badge, field, empty, list and table on ui", () => {
  assert.deepEqual(Object.keys(ui.piece).sort(), ["badge", "empty", "field", "heading", "list", "table"]);
  assert.deepEqual(Object.keys(pieces).sort(), ["badge", "empty", "field", "heading", "list", "table"]);
  assert.deepEqual(ui.piece.heading("Zones"), pieces.heading(ui, "Zones"));
});

test("a piece's source stands alone: it imports nothing, so a package can copy it", () => {
  const source = readFileSync(new URL("../pieces.js", import.meta.url), "utf8");
  assert.doesNotMatch(source, /^\s*(import|export\s+\*|export\s+\{)/m);
});

test("a heading is a bold title with a line under it, and a note at the end", () => {
  const root = clean(ui.col({ pad: 8 }, ui.piece.heading("Warehouse stock", { note: "212 items" })));
  const [heading] = root.children;
  assert.deepEqual(texts(heading), ["Warehouse stock", "212 items"]);
  assert.equal(heading.props.line, "bottom");
  const [title, note] = heading.children;
  assert.equal(title.props.bold, true);
  assert.equal(note.x + note.w, 312);
  assert.deepEqual(texts(clean(ui.piece.heading("Mixer"))), ["Mixer"]);
});

test("a heading with an empty note has none, not an empty box", () => {
  const root = clean(ui.col({}, ui.piece.heading("Mixer", { note: "" })));
  assert.deepEqual(texts(root), ["Mixer"]);
  assert.deepEqual(ui.piece.heading("Mixer", { note: "" }), ui.piece.heading("Mixer"));
  assert.deepEqual(texts(clean(ui.piece.heading("Mixer", { note: 0 }))), ["Mixer", "0"]);
});

test("a title too long for its heading is a problem, not a silent cut", () => {
  assert.deepEqual(inspect(ui.piece.heading("t".repeat(80)), cell).problems.map((p) => p.kind), ["clipped"]);
});

test("a badge is as wide as its word, outlined", () => {
  const root = clean(ui.col({}, ui.piece.badge("muted", { tone: "warn" }), ui.piece.badge(7)));
  assert.deepEqual(root.children.map((c) => [c.w, c.props.line]), [[43, true], [15, true]]);
  assert.equal(root.children[0].children[0].props.color, "warn");
  assert.equal(root.children[1].children[0].props.color, "dim");
});

test("a field is a label and a value at the other end; the value may be a node", () => {
  const root = clean(ui.col({},
    ui.piece.field("humidity", 54),
    ui.piece.field("level", ui.meter({ min: 0, max: 100, value: 40 })),
    ui.piece.field("fan", ui.button("Turn on", { send: { param: "fan", value: true } }), { key: "fan" })));
  const [number, meter, button] = root.children;
  assert.equal(number.children[1].lines?.[0].x, 306);
  assert.equal(meter.children[1].x + meter.children[1].w, 320);
  assert.equal(button.children[1].x + button.children[1].w, 320);
  assert.equal(button.props.key, "fan");
});

test("empty says what a list shows with nothing in it", () => {
  const root = clean(ui.col({}, ui.piece.empty("No diagnostics.")));
  assert.deepEqual(texts(root), ["No diagnostics."]);
});

test("a list scrolls its items, and shows its empty message with none", () => {
  const rows = Array.from({ length: 40 }, (_, i) => ({ id: i, code: `E${i}` }));
  const show = (/** @type {any[]} */ items) => ui.col({ height: "fill" },
    ui.piece.list(items, (/** @type {any} */ d) => ui.text(d.code, { key: d.id }), { empty: "No diagnostics." }));
  const full = clean(show(rows));
  assert.equal(full.children[0].props.scroll, true);
  assert.equal(full.children[0].h, 200);
  assert.equal(full.children[0].children.length, 40);
  assert.deepEqual(texts(clean(show([]))), ["No diagnostics."]);
});

test("a table has a header that stays, columns that line up and rows that can be pressed", () => {
  const zones = Array.from({ length: 30 }, (_, i) => ({ id: i, name: `Zone ${i}`, temp: 20 + (i % 3) }));
  const show = (/** @type {any[]} */ items) => ui.col({ height: "fill", pad: 4 }, ui.piece.table(
    [{ label: "Zone", width: "fill" }, { label: "Temp", width: 40, align: "end" }, { label: "Level", width: 64 }],
    items,
    (/** @type {any} */ z) => ({ key: z.id, send: { control: "zone", value: { id: z.id } }, cells: [z.name, z.temp, ui.meter({ min: 0, max: 40, value: z.temp })] }),
    { empty: "No zones." }));
  const solved = show(zones);
  const root = clean(solved);
  const [scroll] = root.children;
  assert.equal(scroll.props.scroll, true);
  const [grid] = scroll.children;
  const [head, first] = grid.children;
  assert.equal(head.props.header, true);
  assert.deepEqual(texts(head), ["Zone", "Temp", "Level"]);
  assert.equal(grid.children.length, 31);
  assert.deepEqual(head.children.map((c) => c.x), first.children.map((c) => c.x));
  const end = (/** @type {any} */ c) => c.lines[0].x + c.lines[0].w;
  assert.equal(end(head.children[1]), end(first.children[1]));
  assert.equal(sendsOf(solved).length, 30);
  assert.deepEqual(texts(clean(show([]))), ["No zones."]);
});

test("a column may say a cut or a wrap of its strings is meant; without that it is listed", () => {
  const long = [{ note: "a note much longer than the column that holds it, by far" }];
  const show = (/** @type {object} */ column) => inspect(ui.col({ height: "fill" }, ui.piece.table([{ label: "Note", width: 80, ...column }], long, (/** @type {any} */ d) => ({ cells: [d.note] }))), cell);
  assert.deepEqual(show({}).problems.map((p) => p.kind), ["clipped"]);
  assert.deepEqual(show({ maxLines: 1 }).problems, []);
  const wrapped = show({ maxLines: 3 });
  assert.deepEqual(wrapped.problems, []);
  assert.deepEqual(wrapped.diagnostics, []);
  assert.equal(wrapped.root.children[0].children[0].children[1].h, 45);
});

test("a table or list with no empty message given still says it is empty", () => {
  assert.equal(texts(clean(ui.piece.table([{ label: "a", width: "fill" }], [], () => ({ cells: [""] })))).length, 1);
  assert.equal(texts(clean(ui.piece.list([], () => null))).length, 1);
});

test("the survey tally written with pieces solves clean", () => {
  const state = { title: "Meadow survey", found: 3, points: 21, left: 0 };
  clean(ui.col({ pad: 8, gap: 4 },
    ui.piece.heading(state.title),
    ui.piece.field("found", state.found),
    ui.piece.field("points", state.points),
    ui.piece.field("left to take", state.left),
    ui.piece.badge("all taken", { tone: "good" })), { width: 200, height: 160 });
});
