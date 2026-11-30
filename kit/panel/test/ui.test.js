import assert from "node:assert/strict";
import { test } from "node:test";
import { PANEL_CODES } from "../codes.js";
import { isPanelNode, sendsOf, ui as typed } from "../ui.js";

// Most of these hand the builder what its types refuse, as a package's untyped file may.
const ui = /** @type {any} */ (typed);

/** @param {any} node @returns {string[]} every code of a tree, the outer first */
const codes = (node) => [...node.issues.map((/** @type {any} */ i) => i.code), ...node.children.flatMap(codes)];
const send = { param: "<param>", value: 1 };
const row = (/** @type {any} */ props, /** @type {any[]} */ ...cells) => ui.gridRow(props, ...cells);

test("every code the builder gives has a text", () => {
  for (const code of ["G001", "G002", "G003", "G004", "G005", "G006", "G007", "G008", "G009"]) assert.ok(Object.hasOwn(PANEL_CODES, code), code);
});

test("a node is plain data a program can compare, and is told from a lookalike", () => {
  const make = () => ui.col({ gap: 4 }, ui.text("a"), null, ui.button("b", { send }));
  assert.ok(isPanelNode(make()));
  assert.ok(!isPanelNode({ type: "col", props: {}, children: [] }));
  assert.deepEqual(JSON.parse(JSON.stringify(make())), JSON.parse(JSON.stringify(make())));
  assert.equal(make().children.length, 2);
  assert.deepEqual(codes(make()), []);
});

test("asking ui for a node it does not have says which it has", () => {
  assert.throws(() => ui.image(), /ui has no image; it has row, col, grid, gridRow, tabs, text, button, slider, meter, space/);
});

test("an unknown prop is refused, and the others still hold", () => {
  const node = ui.col({ gap: 4, margin: 2 });
  assert.deepEqual(codes(node), ["G002"]);
  assert.deepEqual(node.props, { gap: 4 });
  assert.match(node.issues[0].fix, /gap, pad/);
  const old = ui.col({ fill: "paper" });
  assert.deepEqual(codes(old), ["G002"]);
  assert.match(old.issues[0].fix, /background/);
  assert.deepEqual(codes(ui.col({ background: "shade", width: "fill", margin: undefined })), []);
});

test("which node takes which prop", () => {
  assert.deepEqual(codes(ui.text("a", { pad: 4 })), ["G002"]);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"], scroll: true })), ["G002"]);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"] }, row({ width: 4 }, null))), ["G002"]);
  assert.deepEqual(codes(ui.col({ header: true })), ["G002"]);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"], pad: 2, gap: 2, width: 10, key: 1, send }, row({ key: 2, send, background: "shade", line: "top", header: true }, null))), []);
  assert.deepEqual(codes(ui.space({ width: 4, height: 4, key: "a", send })), []);
});

test("a color is a name, never a literal", () => {
  assert.deepEqual(codes(ui.text("a", { color: "#ff0000" })), ["G004"]);
  assert.deepEqual(codes(ui.col({ background: "red" })), ["G004"]);
  assert.deepEqual(codes(ui.text("a", { color: "fill" })), ["G004"]);
  for (const color of ["paper", "ink", "dim", "hair", "shade", "accent", "good", "warn", "bad"]) assert.deepEqual(codes(ui.text("a", { color })), [], color);
});

test("a size is pixels, fit, fill or a weighted fill", () => {
  for (const width of [0, 12, "fit", "fill", { fill: 2 }]) assert.deepEqual(codes(ui.col({ width })), [], String(width));
  for (const width of [-1, "50%", { fill: 0 }, { fill: 1, min: 2 }, Number.NaN, null]) assert.deepEqual(codes(ui.col({ width })), ["G003"], String(width));
  assert.deepEqual(codes(ui.grid({ columns: [] }, row({}))), ["G003"]);
});

test("scroll needs a height of its own", () => {
  assert.deepEqual(codes(ui.col({ scroll: true })), ["G005"]);
  assert.deepEqual(codes(ui.row({ scroll: true, height: "fit" })), ["G005"]);
  assert.deepEqual(codes(ui.col({ scroll: true, height: "fill" })), []);
  assert.deepEqual(codes(ui.col({ scroll: true, height: 40 })), []);
  assert.deepEqual(codes(ui.col({ scroll: false })), []);
});

// an act was refused whole until tools existed; it is now a fourth shape, whose view takes it the kit/view check says
test("send is one of four shapes, all data: a part's three, and a tool's act", () => {
  const good = [{ control: "<input>", value: { a: 1 } }, { param: "p", value: 0 }, { edit: "arg.a:0", value: "x" }, { edit: "param.p", value: false }, { act: "<action>", with: { a: 1 } }, { act: "<action>", with: {} }];
  for (const s of good) assert.deepEqual(codes(ui.col({ send: s })), [], JSON.stringify(s));
  const bad = [
    {}, { param: "p" }, { control: "c", value: 1 }, { control: "c", value: [1] }, { control: 1, value: {} }, { param: "p", value: 1, extra: 1 },
    { param: "p", control: "c", value: 1 }, { edit: "a", value: 1 }, { act: "<action>" }, { act: "<action>", with: 1 }, { act: "<action>", with: [1] },
    { act: "", with: {} }, { act: 1, with: {} }, { act: "a", with: {}, value: 1 }, { act: "a", with: {}, param: "p" }, { act: "a", with: { f: () => 1 } },
    { param: "p", value: () => 1 }, { param: "p", value: Number.NaN }, "p", null,
  ];
  for (const s of bad) assert.deepEqual(codes(ui.col({ send: s })), ["G006"], String(JSON.stringify(s)));
  assert.match(ui.col({ send: { act: "a" } }).issues[0].message, /tool/);
});

test("a button needs send unless it is disabled", () => {
  assert.deepEqual(codes(ui.button("a", { disabled: true })), []);
  assert.deepEqual(codes(ui.button("a", { disabled: true, send })), []);
  assert.deepEqual(codes(ui.button("a", { disabled: false })), ["G006"]);
  assert.deepEqual(codes(ui.button("a")), ["G006"]);
  assert.deepEqual(codes(ui.button("a", { send: { param: "p" } })), ["G006"]);
});

test("a slider's send leaves the value out", () => {
  const slider = (/** @type {any} */ s) => ui.slider({ min: 0, max: 10, value: 5, step: 1, send: s });
  for (const good of [{ param: "p" }, { edit: "arg.a" }, { control: "c" }, { control: "c", field: "f", value: { g: 1 } }]) {
    assert.deepEqual(codes(slider(good)), [], JSON.stringify(good));
  }
  const bad = [
    { param: "p", value: 1 }, { edit: "arg.a", value: 1 }, { edit: "a" }, { act: "a" }, { act: "a", with: {} },
    { control: "c", field: "f", value: { f: 1 } }, { control: "c", value: { value: 1 } }, { control: "c", field: 2 },
  ];
  for (const s of bad) assert.deepEqual(codes(slider(s)), ["G006"], JSON.stringify(s));
});

test("a slider and a meter need three numbers that agree", () => {
  assert.deepEqual(codes(ui.slider({ min: 0, max: 1, value: 0, disabled: true })), []);
  assert.deepEqual(codes(ui.slider({ min: 0, max: 1, value: 0 })), ["G006"]);
  assert.deepEqual(codes(ui.slider({ max: 1, value: 0, disabled: true })), ["G001"]);
  assert.deepEqual(codes(ui.slider({ min: 0, max: 1, value: 0, step: 0, disabled: true })), ["G003"]);
  assert.deepEqual(codes(ui.meter({ min: 0, max: 10, value: 10, tone: "good" })), []);
  assert.deepEqual(codes(ui.meter({ min: 0, max: 10, value: 11 })), ["G003"]);
  assert.deepEqual(codes(ui.meter({ min: 5, max: 5, value: 5 })), ["G003"]);
  assert.deepEqual(codes(ui.meter({ min: 0, max: 10 })), ["G001"]);
  assert.deepEqual(codes(ui.slider({ min: 0, max: 10, value: -1, disabled: true })), ["G003"]);
});

test("maxLines above 1 needs wrap", () => {
  assert.deepEqual(codes(ui.text("a", { maxLines: 1 })), []);
  assert.deepEqual(codes(ui.text("a", { wrap: true, maxLines: 3 })), []);
  assert.deepEqual(codes(ui.text("a", { maxLines: 0 })), ["G003"]);
  assert.deepEqual(codes(ui.text("a", { maxLines: 2 })), ["G003"]);
});

test("arguments in the wrong place are refused", () => {
  assert.deepEqual(codes(ui.text(7)), ["G001"]);
  assert.deepEqual(codes(ui.button(undefined, { send })), ["G001"]);
  assert.deepEqual(codes(ui.col(ui.text("a"))), ["G001"]);
  assert.deepEqual(codes(ui.grid({}, row({}))), ["G001"]);
  assert.deepEqual(codes(ui.tabs({ labels: ["a"] }, ui.text("a"), ui.text("b"))), ["G001"]);
  assert.deepEqual(codes(ui.tabs({ labels: ["a", "b"] }, ui.text("a"), null, ui.text("b"))), []);
});

test("a child is a node or null; an array is told to spread", () => {
  assert.deepEqual(codes(ui.col({}, null)), []);
  for (const child of [false, undefined, "a", 3, [ui.text("a")]]) assert.deepEqual(codes(ui.col({}, child)), ["G007"], String(child));
  assert.match(ui.col({}, [ui.text("a")]).issues[0].fix, /\.\.\.<array>/);
  assert.deepEqual(codes(ui.col({}, row({}, ui.text("a")))), ["G007"]);
});

test("a grid takes rows of its width", () => {
  assert.deepEqual(codes(ui.grid({ columns: ["fit", "fill"] }, row({}, ui.text("a"), null), null)), []);
  assert.deepEqual(codes(ui.grid({ columns: ["fit", "fill"] }, row({}, ui.text("a")))), ["G007"]);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"] }, ui.text("a"))), ["G007"]);
});

test("header rows come before the rows that scroll under them", () => {
  const head = () => row({ header: true }, null);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"] }, head(), head(), row({}, null))), []);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"] }, row({}, null), head())), ["G007"]);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"] }, null, head())), []);
});

test("two children of one box may not share a key", () => {
  assert.deepEqual(codes(ui.col({}, ui.text("a", { key: 1 }), ui.text("b", { key: 1 }))), ["G008"]);
  assert.deepEqual(codes(ui.grid({ columns: ["fit"] }, row({ key: 1 }, null), row({ key: 1 }, null))), ["G008"]);
  assert.deepEqual(codes(ui.col({}, ui.text("a", { key: 1 }), ui.text("b", { key: "1" }))), []);
});

test("line: false says there is no line, so a condition can be written there", () => {
  for (const node of [ui.col({ line: false }), ui.row({ line: false }), ui.grid({ columns: ["fit"] }, row({ line: false }, null)).children[0]]) {
    assert.deepEqual(node.issues, []);
    assert.deepEqual(node.props, {});
  }
  assert.deepEqual(codes(ui.col({ line: "false" })), ["G003"]);
  assert.deepEqual(codes(ui.col({ line: [false] })), ["G003"]);
});

test("sendsOf lists every send of a tree with its path, and a slider's range", () => {
  const tree = ui.col({},
    ui.button("a", { send }),
    ui.button("b", { disabled: true, send }),
    ui.grid({ columns: ["fill"] }, row({ send: { edit: "arg.a", value: 2 } }, ui.slider({ min: 0, max: 4, value: 1, step: 2, send: { param: "q" } }))),
    ui.tabs({ labels: ["x"] }, ui.col({ send: { control: "c", value: {} } })));
  assert.deepEqual(sendsOf(tree), [
    { path: "col/button[0]", type: "button", send, disabled: false },
    { path: "col/button[1]", type: "button", send, disabled: true },
    { path: "col/grid[2]/gridRow[0]", type: "gridRow", send: { edit: "arg.a", value: 2 }, disabled: false },
    { path: "col/grid[2]/gridRow[0]/slider[0]", type: "slider", send: { param: "q" }, disabled: false, range: { min: 0, max: 4, step: 2 } },
    { path: "col/tabs[3]/col[0]", type: "col", send: { control: "c", value: {} }, disabled: false },
  ]);
});
