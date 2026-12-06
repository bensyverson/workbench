// Goldens for crates/wb-panel from kit/panel: trees written as data (what a layout calls on `ui`), each solved and
// inspected in a cell, with the solved boxes, the problems and the report text; and the text measuring on its own.
//
// A tree is a call: `{ ui: "<name>", args: [...] }` with the args `ui.<name>` takes. A props or string argument is
// JSON as it stands; a child is a call, `null`, `{ $: "undefined" }` or `{ $: "value", value: <json> }` (a child that is
// not a node). `{ gen: "nested", deep }` and `{ gen: "alternating", levels }` are trees too deep to write out.
// Numbers JSON cannot hold (NaN) are written as `canonical` writes them and read by the Rust reader.
import { canonical, sha256 } from "../../kit/build/index.js";
import { random } from "../bench-port/checker/random.js";
import { graphemes, textWidth, truncate, unmeasured, wrap } from "../../kit/panel/measure.js";
import { report } from "../../kit/panel/report.js";
import { inspect } from "../../kit/panel/solve.js";
import { sendsOf, ui } from "../../kit/panel/ui.js";

const call = (/** @type {string} */ name) => (/** @type {any[]} */ ...args) => ({ ui: name, args });
const c = Object.fromEntries(["row", "col", "grid", "gridRow", "tabs", "text", "button", "slider", "meter", "space"].map((k) => [k, call(k)]));
const U = { $: "undefined" };
/** A child that is not a node. */
const value = (/** @type {unknown} */ x) => ({ $: "value", value: x });

/** Decodes an argument that is raw JSON, or undefined. @param {any} x */
const raw = (x) => (x !== null && typeof x === "object" && x.$ === "undefined" ? undefined : x);
/** Decodes a child. @param {any} x @returns {any} */
function kid(x) {
  if (x === null) return null;
  if (x.$ === "undefined") return undefined;
  if (x.$ === "value") return x.value;
  return build(x);
}

/** The node a description names, made by the real `ui`. @param {any} d @returns {any} */
export function build(d) {
  if (d.gen === "nested") {
    let node = ui.button("go", { send: { param: "p", value: 1 } });
    for (let i = 1; i < d.deep; i++) node = ui.col({}, node);
    return node;
  }
  if (d.gen === "alternating") {
    let node = ui.text("x");
    for (let i = 0; i < d.levels; i++) node = i % 2 ? ui.tabs({ labels: ["a"] }, node) : ui.grid({ columns: ["fill"] }, ui.gridRow({}, node));
    return node;
  }
  const a = d.args ?? [];
  const f = /** @type {any} */ (ui);
  switch (d.ui) {
    case "row": case "col": case "grid": case "gridRow": case "tabs": return f[d.ui](raw(a[0]), ...a.slice(1).map(kid));
    case "text": case "button": return f[d.ui](raw(a[0]), raw(a[1]));
    case "slider": case "meter": case "space": return f[d.ui](raw(a[0]));
    case "piece.heading": return f.piece.heading(a[0], raw(a[1]));
    case "piece.badge": return f.piece.badge(a[0], raw(a[1]));
    case "piece.field": return f.piece.field(a[0], a[1] !== null && typeof a[1] === "object" ? build(a[1]) : a[1], raw(a[2]));
    case "piece.empty": return f.piece.empty(a[0]);
    case "piece.list": return f.piece.list(d.items, (/** @type {any} */ it) => kid(it), d.options);
    case "piece.table": return f.piece.table(d.columns, d.rows, (/** @type {any} */ r) => ({ ...r.props, cells: r.cells.map((/** @type {any} */ x) => (x !== null && typeof x === "object" ? build(x) : x)) }), d.options);
    default: throw new Error(`no ui.${d.ui}`);
  }
}

/** JSON in the order the object was written (props print in that order), with NaN and the infinities as the Rust reader takes them. @param {any} x @returns {string} */
function text(x) {
  if (typeof x === "number") return Number.isNaN(x) ? "NaN" : x === Infinity ? "Infinity" : x === -Infinity ? "-Infinity" : JSON.stringify(x);
  if (Array.isArray(x)) return `[${x.map(text).join(",")}]`;
  if (x !== null && typeof x === "object") return `{${Object.entries(x).filter(([, v]) => v !== undefined).map(([k, v]) => `${JSON.stringify(k)}:${text(v)}`).join(",")}}`;
  return JSON.stringify(x);
}

/** @param {any} box */
const boxCount = (box) => 1 + box.children.reduce((/** @type {number} */ n, /** @type {any} */ ch) => n + boxCount(ch), 0);
/** The most boxes a golden writes out whole; a larger tree is written as the hash of its canonical text. */
const WHOLE = 40;

/** What one case's golden says: the root whole, or only its hash when `digest` or when it is large. @param {string} name @param {any} tree @param {{ width: number, height: number }} cell @param {boolean} [digest] */
function caseOf(name, tree, cell, digest = false) {
  const input = text({ name, cell, tree });
  const node = build(tree);
  const sends = sendsOf(node);
  /** @type {any} */
  let out;
  try {
    const inspected = inspect(node, cell);
    const { root, ...rest } = inspected;
    const solved = !digest && boxCount(root) <= WHOLE ? { root, ...rest } : { rootSha256: sha256(canonical(root)), ...rest };
    const { lines, clean } = report(inspected);
    out = { throws: false, ...JSON.parse(JSON.stringify(solved)), report: digest ? { linesSha256: sha256(canonical(lines)), clean } : { lines, clean } };
  } catch (e) {
    out = { throws: true, error: /** @type {Error} */ (e).name };
  }
  return { name, input, sends: JSON.parse(JSON.stringify(sends)), ...out };
}

const CELL = { width: 200, height: 100 };
const items = (/** @type {number} */ n) => Array.from({ length: n }, (_, i) => c.text(`item ${i}`));
const long = "x".repeat(60);
const send = { param: "p", value: 1 };
const rows = (/** @type {number} */ n, /** @type {(i: number) => any} */ make) => Array.from({ length: n }, (_, i) => make(i));
const stock = (/** @type {number} */ i) => c.row({ key: i, send: { param: "p", value: i } }, c.text(`item ${i}`), c.text(String(i)));

/** @type {[string, any, { width: number, height: number }?][]} */
const CASES = [
  // solve
  ["fill children share by weight", c.row({ gap: 10 }, c.space({ width: 30, height: 5 }), c.col({ width: { fill: 1 }, height: 5 }), c.col({ width: { fill: 3 }, height: 5 }))],
  ["wrapped text makes its row taller", c.col({}, c.row({}, c.space({ width: 100 }), c.text("aaaa bbbb cccc dddd eeee", { wrap: true, width: "fill" })), c.text("below"))],
  ["a fit text is cut to its parent", c.col({ pad: 8 }, c.text(long))],
  ["fill in a fit parent takes its content", c.col({}, c.col({ height: "fill" }, c.text("a")), c.col({ height: "fill" }))],
  ["the outer node fit", c.col({}, c.text("a"))],
  ["the outer node fill", c.col({ height: "fill" }, c.text("a"))],
  ...[{}, { justifyContent: "center", alignItems: "center" }, { justifyContent: "end", alignItems: "end" }, { justifyContent: "space_between" }].map((p) =>
    /** @type {[string, any]} */ ([`justify and align ${JSON.stringify(p)}`, c.row({ height: 30, ...p }, c.space({ width: 20, height: 10 }), c.space({ width: 20, height: 10 }))])),
  ["grid columns line up", c.grid({ columns: [20, "fill"], gap: 4, pad: [2, 8] }, c.gridRow({}, c.text("a"), c.text("b")), c.gridRow({}, c.text("c"), null))],
  ["a gridRow's cells are named by column", c.grid({ columns: [30, 30] }, c.gridRow({}, null, c.text("a")))],
  ["a header row in a scrolling box", c.col({ height: "fill", scroll: true }, c.grid({ columns: ["fill"] }, c.gridRow({ header: true }, c.text("h")), c.gridRow({}, c.text("a"))))],
  ["a slider and a meter", c.col({ pad: 8 }, c.slider({ min: 0, max: 1, value: 0, disabled: true }), c.meter({ min: 0, max: 1, value: 1 }))],
  ["a button", c.col({}, c.button("abc", { disabled: true }))],
  ...["start", "center", "end"].map((a) => /** @type {[string, any]} */ ([`text align ${a}`, c.col({}, c.text("ab", { width: "fill", align: a }))])),
  ["tabs", c.tabs({ labels: ["ab", "c"] }, c.text("x"), c.col({}, c.text("y"), c.text("z")))],
  ["a scrolling box says how high its content is", c.col({ height: "fill", scroll: true, pad: 2 }, ...items(10).map(() => c.text("a")))],
  ...[1, 30].map((n) => /** @type {[string, any]} */ ([`the gutter with ${n} rows`, c.col({ height: "fill", scroll: true, pad: 2 }, ...rows(n, () => c.row({}, c.space({ width: "fill", height: 15 }))))])),
  ["scrolling boxes as wide as their content", c.row({}, c.col({ width: "fit", height: "fill", scroll: true }, c.text("abc")), c.row({ width: "fit", height: 20, scroll: true, pad: 3 }, c.space({ width: 40 })))],
  ["a scrolling row puts its end short of the gutter", c.row({ height: 40, scroll: true, justifyContent: "end" }, c.space({ width: 30, height: 5 }))],
  ["a scrolling col puts its end short of the gutter", c.col({ height: 40, scroll: true, alignItems: "end" }, c.space({ width: 30, height: 5 }))],
  ["sends and tabs as plain data", c.col({}, c.button("a", { send: { param: "p", value: 1 } }), c.tabs({ labels: ["t"] }, c.text("b")))],
  ["a mistake with its path", c.col({}, c.col({}, c.text("a", { colour: "ink" })))],
  ["a zero cell", c.text("a"), { width: 0, height: 0 }],
  // problems
  ["a fit text cut short", c.col({ pad: 8 }, c.text(long))],
  ["a row overflows", c.row({}, c.text("x".repeat(20)), c.text("y".repeat(20)))],
  ...[[100, false], [100, true], [92, true]].map(([last, scroll]) => /** @type {[string, any]} */ ([`columns and the gutter ${last} ${scroll}`, c.col({ height: "fill", scroll }, c.grid({ columns: [100, last] }, c.gridRow({}, c.text("code"), c.text("n"))))])),
  ["a scrolling box narrower than its content", c.col({ width: 40, height: "fill", scroll: true }, c.space({ width: 40, height: 5 }))],
  ["content past a box", c.col({ height: "fill" }, ...items(10))],
  ["content in a scrolling box", c.col({ height: "fill", scroll: true }, ...items(10))],
  ["empty boxes", c.col({}, c.text("a"), c.col({ height: "fill" }), c.space({}))],
  ...[{}, { width: "fill", height: 15 }, { width: 20 }].map((size) => /** @type {[string, any]} */ ([`a space that sends ${JSON.stringify(size)}`, c.col({}, c.text("a"), c.space({ send, ...size }))])),
  ["a space that sends in a row", c.row({}, c.text("a"), c.space({ send, height: 15 }))],
  ["a space that sends beside a full one", c.row({}, c.space({ width: 200, height: 4 }), c.space({ send, height: 15 }))],
  ...[8, 31, 32].map((w) => /** @type {[string, any]} */ ([`a meter ${w} wide`, c.row({}, c.meter({ min: 0, max: 10, value: 10, width: w }))])),
  ["a slider 31 wide", c.row({}, c.slider({ min: 0, max: 10, value: 5, width: 31, send: { param: "p" } }))],
  ...[1, 10, 11].map((h) => /** @type {[string, any]} */ ([`a slider ${h} high`, c.col({}, c.slider({ min: 0, max: 1, value: 0, height: h, send: { param: "p" } }))])),
  ...[6, 7].map((h) => /** @type {[string, any]} */ ([`a meter ${h} high`, c.col({}, c.meter({ min: 0, max: 1, value: 1, height: h }))])),
  ["a bar with no room to share", c.col({ height: 20 }, c.space({ height: 15 }), c.meter({ min: 0, max: 1, value: 1, height: "fill" }))],
  ["a bar sharing a small height", c.col({ height: 44 }, c.space({ height: { fill: 10 } }), c.meter({ min: 0, max: 1, value: 1, height: "fill" }))],
  ["a bar narrow and low", c.row({}, c.slider({ min: 0, max: 1, value: 0, width: 8, height: 4, send: { param: "p" } }))],
  ["characters with no known width", c.col({}, c.text("漢"), c.button("😀", { disabled: true }), c.tabs({ labels: ["ת"] }, c.text("a")))],
  ["maxLines one", c.text(long, { maxLines: 1 })],
  ["maxLines two", c.col({}, c.text("aaaa ".repeat(30), { wrap: true, maxLines: 2 }))],
  ["too tall for the cell", c.col({}, c.text("head"), c.col({}, ...items(20)))],
  ["too tall with its scrolling box", c.col({ height: "fill" }, c.text("head"), c.col({ scroll: true, height: "fill" }, ...items(20)))],
  ["height fill is not repeated", c.col({}, c.col({ height: "fill" }, c.col({ height: "fill", scroll: true }, ...items(20))))],
  ["a grid too tall", c.col({ height: "fill" }, c.text("head"), c.grid({ columns: ["fill"] }, ...items(20).map((t) => c.gridRow({}, t))))],
  // the scroll fix for a column around a grid names a box above the grid's own
  ["a grid alone in a column, too tall for its height", c.col({}, c.grid({ columns: ["fill"], height: 200 }, ...rows(8, () => c.gridRow({}, c.space({ width: 10, height: 40 }))))), { width: 200, height: 300 }],
  ["a grid alone in a fit column, in a small cell", c.col({}, c.grid({ columns: ["fill"], height: 200 }, ...rows(8, () => c.gridRow({}, c.space({ width: 10, height: 40 }))))), { width: 1, height: 1 }],
  ["a row too wide", c.row({}, c.text("x".repeat(10)), c.text("y".repeat(25)))],
  ["a row with a cut meant", c.row({}, c.text("x".repeat(10)), c.text("y".repeat(25), { width: "fill", maxLines: 1 }))],
  ["grid columns too wide", c.grid({ columns: [150, 100] }, c.gridRow({}, c.text("a"), c.text("b")))],
  ["clipped text in a grid", c.grid({ columns: [30, "fill"] }, c.gridRow({}, c.text("abcdefgh"), null))],
  ["an empty box says where a size would come from", c.col({}, c.text("a"), c.col({ height: "fill" }))],
  ...[[() => c.text("the owner of this render job!"), "wide owner"], [() => c.text("owner", { width: 200 }), "owner of 200"]].map(([owner, name]) => {
    const job = (/** @type {number} */ i, /** @type {string} */ n) => c.row({ key: i, gap: 6 }, c.text(n, { width: 70 }), /** @type {any} */ (owner)(), c.text("finished"), c.meter({ min: 0, max: 100, value: 10 }));
    return /** @type {[string, any, any]} */ ([`render jobs, ${name}`, c.col({ pad: 8 }, job(1, "intro"), job(2, "title-sequence-final")), { width: 360, height: 180 }]);
  }),
  ...[40, 69].map((w) => /** @type {[string, any]} */ ([`a raise to ${w}`, c.row({}, c.col({ width: w }, c.text("abcdefghij")), c.space({}))])),
  ["two rows of one column", c.grid({ columns: [20, "fill"] }, c.gridRow({}, c.text("abcdef"), null), c.gridRow({}, c.text("abcdefghij"), null))],
  ["siblings that differ only in data", c.col({ height: "fill", scroll: true }, ...rows(50, (i) => c.row({ key: i }, c.col({ width: 30 }, c.text(`a long name ${i}`)))))],
  ["a problem below what scrolls", c.col({ height: "fill", scroll: true }, c.space({ height: 200 }), c.text(long))],
  ["no single change works", c.row({}, ...rows(4, () => c.space({ width: 80, height: 4 })))],
  ["every kind of problem", c.col({}, c.text("漢"), c.text(""), c.button("x".repeat(50), { disabled: true }))],
  ["two like rows", c.col({}, ...[1, 2].map((i) => c.row({ key: i }, c.text("a", { width: 20 }), c.text("b", { width: 200 }))))],
  ["25 rows with different gaps", c.col({ height: "fill", scroll: true }, ...rows(25, (i) => c.row({ key: i, gap: i }, c.text("a", { width: 20 }), c.text("abcdefgh", { width: 20 }))))],
  ["words past the first 20", c.col({ height: "fill", scroll: true }, ...rows(20, (i) => c.col({ key: i, width: 20 + i }, c.text("abcdefghijk"))), c.text("漢"))],
  // hostile
  ["a cell wider than its column", c.grid({ columns: [40, 60] }, c.gridRow({}, c.meter({ min: 0, max: 1, value: 1, width: 90 }), c.button("go", { send })))],
  ["a cell that fits its column", c.grid({ columns: [40, 60] }, c.gridRow({}, c.meter({ min: 0, max: 1, value: 1, width: 40 }), c.button("go", { send })))],
  ["a fixed cell in a fill column", c.grid({ columns: ["fill", "fill"] }, c.gridRow({}, c.col({ width: 150 }, c.text("a")), c.text("b")))],
  ...[{ wrap: true, width: 3 }, { maxLines: 1, width: 2 }, { wrap: true, width: 7 }].map((p) => /** @type {[string, any]} */ ([`a line wider than its box ${JSON.stringify(p)}`, c.row({}, c.text("abc", p), c.text("next"))])),
  ["a button too narrow", c.col({}, c.button("…", { width: 4, send }))],
  ...[97, 85].map((above) => /** @type {[string, any]} */ ([`a box that shows less than a line ${above}`, c.col({ height: "fill" }, c.space({ height: above }), c.col({ height: "fill", scroll: true }, c.text("a"), c.text("b")))])),
  ...[15, 30].map((h) => /** @type {[string, any]} */ ([`a header with no line under it ${h}`, c.col({ height: h, scroll: true }, c.grid({ columns: ["fill"] }, c.gridRow({ header: true }, c.text("h")), c.gridRow({}, c.text("a")), c.gridRow({}, c.text("b"))))])),
  ["two tables in one scrolling box", c.col({ height: 30, scroll: true }, ...rows(2, () => c.grid({ columns: ["fill"] }, c.gridRow({ header: true }, c.text("h")), c.gridRow({}, c.text("a")))))],
  ["tab labels and a wide child", c.tabs({ labels: ["a".repeat(20), "b".repeat(20)] }, c.space({ width: 300, height: 4 }), c.text("c"))],
  ["tab labels too long", c.tabs({ labels: ["a".repeat(20), "b".repeat(20)] }, c.text("a"), c.text("c"))],
  ["a gridRow as the whole panel", c.gridRow({}, c.text("a"))],
  ["values that are wrong", c.col({}, c.text("a", { width: "wide" }), c.text(5), c.col({ send: { param: "p", value: { a: [1, { b: null }] } } }), c.col({ gap: { a: 1 } }), c.col({ send: 5 }), c.col({}, value(5)), c.col({ background: { n: 1 } }))],
  ["a key that is NaN", c.col({}, c.text("a", { key: NaN }))],
  ["a key that is fine", c.col({}, c.text("a", { key: 3 }), c.text("b", { key: "3" }))],
  ...[{ width: 1e308 }, { width: { fill: 1e308 } }, { height: 2e6 }, { gap: 1e308 }, { pad: [0, 1e308] }, { width: 1e6, height: { fill: 1000 } }, { width: { fill: 0 } }, { width: { fill: 1, other: 2 } }].map((p) =>
    /** @type {[string, any]} */ ([`sizes no screen has ${canonical(p)}`, c.col(p)])),
  ...[{ width: NaN, height: 10 }, { width: -5, height: 10 }, { width: 10, height: Infinity }, { width: 1e9, height: 10 }].map((cell) => /** @type {[string, any, any]} */ ([`a cell that is not two sizes ${canonical(cell)}`, c.text("a"), cell])),
  ["a table row with more cells than columns", c.col({ height: "fill" }, { ui: "piece.table", columns: [{ label: "a", width: "fill" }], rows: [{ cells: ["x", "y"] }] })],
  ["a key with a line break", c.col({}, c.text("a", { key: "x\nproblems: none" }))],
  ...[100, 20].map((w) => /** @type {[string, any]} */ ([`a cell at the column's width ${w}`, c.grid({ columns: [20, 60] }, c.gridRow({}, c.text("abcdef", { width: w }), c.text("b")))])),
  ["a deeply nested tree", (() => { /** @type {any} */ let n = c.text("x"); for (let i = 0; i < 60; i++) n = c.col({}, n, c.text("y")); return n; })(), { width: 200, height: 2000 }],
  // the builder's mistakes
  ["props that are not an object", c.col(5, c.text("a"))],
  ["props that are null", c.text("a", null)],
  ["an unknown prop and fill as a color", c.col({ fill: "shade", colour: 1 })],
  ["bad values", c.col({ gap: -1, pad: [1], justifyContent: "middle", background: "red", line: "middle", scroll: "yes", width: "wide" }, c.text("a", { maxLines: 0, color: 5, align: "left", bold: 1 }))],
  ["line false and a list of edges", c.col({ line: false }, c.col({ line: ["top", "left"] }), c.col({ line: "bottom" }), c.col({ line: true }))],
  ["maxLines without wrap", c.text("a b", { maxLines: 3 })],
  ["scroll on a fit box", c.col({ scroll: true }, c.text("a"))],
  ["scroll with height fit", c.col({ scroll: true, height: "fit" }, c.text("a"))],
  ["a grid with no columns", c.grid({}, c.gridRow({}, c.text("a")))],
  ["a grid with a bad columns value", c.grid({ columns: [] }, c.gridRow({}, c.text("a")))],
  ["grid rows of the wrong length and kind", c.grid({ columns: ["fill", "fill"] }, c.gridRow({}, c.text("a")), c.text("b"), null, value(3), c.gridRow({}, c.text("a"), c.text("b"), c.text("c")))],
  ["a header row after a row", c.grid({ columns: ["fill"] }, c.gridRow({}, c.text("a")), c.gridRow({ header: true }, c.text("h")))],
  ["a gridRow in a col", c.col({}, c.gridRow({}, c.text("a")))],
  ["children that are not nodes", c.col({}, value([c.text("a")]), value("s"), value({ a: 1 }), U, null, c.text("b"))],
  ["two children with one key", c.col({}, c.text("a", { key: 1 }), c.text("b", { key: 1 }), c.text("c", { key: "1" }))],
  ["tabs whose labels do not match", c.tabs({ labels: ["a"] }, c.text("a"), c.text("b"))],
  ["tabs with no labels", c.tabs({}, c.text("a"))],
  ["text with no string", c.text(U)],
  ["text with an array", c.text(["a"])],
  ["button with no string", c.button(7, { disabled: true })],
  ["a button with no send", c.button("a")],
  ["a button with a bad send", c.button("a", { send: { param: "p" } })],
  ...[
    { control: "c", value: { a: 1 } }, { control: "c", value: 5 }, { param: "p", value: { a: [1, "s", null, true] } }, { edit: "arg.x", value: 1 }, { edit: "x", value: 1 },
    { act: "go", with: { a: 1 } }, { act: "go" }, { act: "", with: {} }, { act: "go", with: {}, extra: 1 }, { param: "p", value: 1, extra: 1 }, { param: "p", edit: "arg.x", value: 1 },
    { param: "", value: 1 }, { param: "p", value: NaN }, [1], null, {},
  ].map((s) => /** @type {[string, any]} */ ([`button send ${canonical(s)}`, c.button("a", { send: s })])),
  ...[
    { param: "p" }, { edit: "param.x" }, { control: "c", field: "f", value: { g: 1 } }, { control: "c" }, { control: "c", value: { value: 1 } }, { control: "c", field: "f", value: { f: 1 } },
    { param: "p", value: 1 }, { act: "go", with: {} }, { control: "c", field: 5 }, { control: "c", value: 5 }, { edit: "bad" },
  ].map((s) => /** @type {[string, any]} */ ([`slider send ${canonical(s)}`, c.col({}, c.slider({ min: 0, max: 1, value: 0, send: s }))])),
  ["a slider with no send", c.slider({ min: 0, max: 1, value: 0 })],
  ["bars with bad numbers", c.col({}, c.slider({ min: 1, max: 1, value: 1, disabled: true }), c.meter({ min: 0, max: 1, value: 2 }), c.meter({ min: 0, max: 1, value: -1 }), c.meter({ min: 0 }), c.meter({}), c.meter(5), c.meter({ min: "a", max: 1, value: 0 }), c.slider({ min: 0, max: 5, value: 1, step: 0, disabled: true }))],
  ["step and range on a slider", c.slider({ min: 0, max: 10, value: 3, step: 2, send: { param: "p" } })],
  // report
  ["report: the tree's lines", c.col({ pad: 8 }, c.text("hi", { color: "dim" }), c.grid({ columns: [24, "fill"] }, c.gridRow({ header: true }, c.text("a"), null)))],
  ["report: wrapped text", c.col({}, c.text("aaaa bbbb cccc dddd eeee ffff gggg", { wrap: true }))],
  ["report: 200 like siblings", c.col({ height: "fill", scroll: true }, ...rows(200, stock))],
  ["report: four unlike siblings", c.col({}, c.text("a", { bold: true }), c.text("b"), c.text("c"), c.text("d"))],
  ["report: below the scroll", c.col({ height: "fill", scroll: true }, c.space({ height: 120 }), c.text("below"), ...rows(8, stock))],
  ["report: a header row is never out of sight", c.col({ height: "fill", scroll: true }, c.space({ height: 200 }), c.grid({ columns: ["fill"] }, c.gridRow({ header: true }, c.text("h"))))],
  ["report: tabs", c.tabs({ labels: ["one", "two"] }, c.text("a"), c.text("b"))],
  ["report: grid cells by column", c.grid({ columns: [30, 30] }, c.gridRow({ background: "shade" }, null, c.text("abcdefgh")))],
  ["report: slider and meter", c.col({}, c.slider({ min: 0, max: 10, value: 3, send: { param: "p" } }), c.meter({ min: 0, max: 1, value: 1 }))],
  ["report: 50 clipped rows", c.col({ height: "fill", scroll: true }, ...rows(50, (i) => c.row({ key: i, background: i % 2 ? "shade" : "paper" }, c.col({ width: 30 }, c.text("a long name")))))],
  ["report: an error across ten boxes", c.col({}, ...rows(10, (i) => c.text(String(i), { colour: "ink" })))],
  ["report: a pad that is not a number", c.col({ pad: [2, 0] }, c.text("a", { key: "line\nbreak" }))],
  // pieces
  ["piece: heading with a note", c.col({ pad: 8 }, { ui: "piece.heading", args: ["Warehouse stock", { note: "212 items" }] }), { width: 320, height: 200 }],
  ["piece: heading with no note", c.col({}, { ui: "piece.heading", args: ["Mixer"] }), { width: 320, height: 200 }],
  ["piece: heading with an empty note", c.col({}, { ui: "piece.heading", args: ["Mixer", { note: "" }] }), { width: 320, height: 200 }],
  ["piece: heading with a zero note", c.col({}, { ui: "piece.heading", args: ["Mixer", { note: 0 }] }), { width: 320, height: 200 }],
  ["piece: a title too long", { ui: "piece.heading", args: ["t".repeat(80)] }, { width: 320, height: 200 }],
  ["piece: badges", c.col({}, { ui: "piece.badge", args: ["muted", { tone: "warn" }] }, { ui: "piece.badge", args: [7] }), { width: 320, height: 200 }],
  ["piece: fields", c.col({}, { ui: "piece.field", args: ["humidity", 54] }, { ui: "piece.field", args: ["level", c.meter({ min: 0, max: 100, value: 40 })] }, { ui: "piece.field", args: ["fan", c.button("Turn on", { send: { param: "fan", value: true } }), { key: "fan" }] }, { ui: "piece.field", args: ["on", true] }, { ui: "piece.field", args: ["none", null] }), { width: 320, height: 200 }],
  ["piece: empty", c.col({}, { ui: "piece.empty", args: ["No diagnostics."] }), { width: 320, height: 200 }],
  ["piece: a list", c.col({ height: "fill" }, { ui: "piece.list", items: rows(40, (i) => c.text(`E${i}`, { key: i })), options: { empty: "No diagnostics." } }), { width: 320, height: 200 }],
  ["piece: an empty list", c.col({ height: "fill" }, { ui: "piece.list", items: [], options: { empty: "No diagnostics." } }), { width: 320, height: 200 }],
  ["piece: a list with no options and null items", { ui: "piece.list", items: [null, c.text("a"), null] }, { width: 320, height: 200 }],
  ["piece: a list with a gap", { ui: "piece.list", items: items(3), options: { gap: 1 } }, { width: 320, height: 200 }],
  ["piece: a table", c.col({ height: "fill", pad: 4 }, {
    ui: "piece.table",
    columns: [{ label: "Zone", width: "fill" }, { label: "Temp", width: 40, align: "end" }, { label: "Level", width: 64 }],
    rows: rows(30, (i) => ({ props: { key: i, send: { control: "zone", value: { id: i } } }, cells: [`Zone ${i}`, 20 + (i % 3), c.meter({ min: 0, max: 40, value: 20 + (i % 3) })] })),
    options: { empty: "No zones." },
  }), { width: 320, height: 200 }],
  ["piece: an empty table", c.col({ height: "fill", pad: 4 }, { ui: "piece.table", columns: [{ label: "a", width: "fill" }], rows: [], options: { empty: "No zones." } }), { width: 320, height: 200 }],
  ["piece: a table with no empty message", { ui: "piece.table", columns: [{ label: "a", width: "fill" }], rows: [] }, { width: 320, height: 200 }],
  ...[{}, { maxLines: 1 }, { maxLines: 3 }].map((extra) => /** @type {[string, any, any]} */ ([`piece: a table column ${canonical(extra)}`, c.col({ height: "fill" }, { ui: "piece.table", columns: [{ label: "Note", width: 80, ...extra }], rows: [{ cells: ["a note much longer than the column that holds it, by far"] }] }), { width: 320, height: 200 }])),
  ["piece: the survey tally", c.col({ pad: 8, gap: 4 }, { ui: "piece.heading", args: ["Meadow survey"] }, { ui: "piece.field", args: ["found", 3] }, { ui: "piece.field", args: ["points", 21] }, { ui: "piece.field", args: ["left to take", 0] }, { ui: "piece.badge", args: ["all taken", { tone: "good" }] }), { width: 200, height: 160 }],
  ["piece: a table with a numeric column width", { ui: "piece.table", columns: [{ label: "a", width: { fill: 2 } }, { label: "b", width: "fit" }], rows: [{ cells: ["x", "y"], props: { background: "shade" } }, { cells: [null, "z"] }] }, { width: 320, height: 200 }],
  // limits
  ...[200, 201, 3000, 50000].map((deep) => /** @type {[string, any]} */ ([`${deep} boxes one inside another`, { gen: "nested", deep }])),
  ...[132, 133, 134, 2000].map((levels) => /** @type {[string, any]} */ ([`grids and tabs ${levels} levels`, { gen: "alternating", levels }])),
];


// ---------------------------------------------------------------- seeded trees
// Layouts that no one wrote by hand, so every kind of fix gets tried: the cell is small and the sizes are rough.

const WORDS = ["a", "mixer", "level", "north-glass-house", "x".repeat(14), "owner of this job", "30°", "ünï", "漢字", "😀", "Ω"];

/** @param {ReturnType<typeof random>} r @param {number} depth @returns {any} */
function wild(r, depth) {
  const size = () => r.pick([undefined, undefined, 8, 20, 40, 70, 120, "fill", "fit", { fill: 2 }]);
  /** @param {Record<string, any>} p */
  const only = (p) => Object.fromEntries(Object.entries(p).filter(([, v]) => v !== undefined));
  const word = () => Array.from({ length: r.int(1, 4) }, () => r.pick(WORDS)).join(" ");
  const kind = depth <= 0 ? r.pick(["text", "text", "button", "space", "meter", "slider"]) : r.pick(["row", "row", "col", "col", "col", "grid", "tabs", "text", "button", "space", "meter", "slider"]);
  const sized = () => only({ width: size(), height: size() });
  switch (kind) {
    case "text": return c.text(word(), only({ ...sized(), wrap: r.chance(0.3) ? true : undefined, maxLines: r.chance(0.15) ? r.int(1, 3) : undefined, align: r.pick([undefined, "end", "center"]), key: r.chance(0.2) ? r.int(1, 3) : undefined }));
    case "button": return c.button(word(), { ...sized(), disabled: true });
    case "space": return c.space(only({ ...sized(), send: r.chance(0.3) ? send : undefined }));
    case "meter": return c.meter({ min: 0, max: 10, value: 4, ...sized() });
    case "slider": return c.slider({ min: 0, max: 10, value: 4, disabled: true, ...sized() });
    case "tabs": {
      const n = r.int(1, 3);
      return c.tabs({ labels: Array.from({ length: n }, () => r.pick(["one", "a long tab label", "x".repeat(12)])), ...sized() }, ...Array.from({ length: n }, () => wild(r, depth - 1)));
    }
    case "grid": {
      const cols = Array.from({ length: r.int(1, 3) }, () => r.pick([20, 40, 70, "fill", "fit", { fill: 2 }]));
      const row = (/** @type {boolean} */ header) => c.gridRow(only({ header: header || undefined }), ...cols.map(() => (r.chance(0.15) ? null : wild(r, depth - 2))));
      return c.grid({ columns: cols, ...only({ gap: r.pick([undefined, 4, 10]), pad: r.pick([undefined, 6, [2, 8]]), ...sized() }) }, ...(r.chance(0.5) ? [row(true)] : []), ...Array.from({ length: r.int(1, 6) }, () => row(false)));
    }
    default: {
      const props = only({ ...sized(), gap: r.pick([undefined, 2, 6, 14, 30]), pad: r.pick([undefined, 4, [2, 10], 12]), scroll: r.chance(0.25) ? true : undefined, justifyContent: r.pick([undefined, undefined, "end", "space_between", "center"]), alignItems: r.pick([undefined, undefined, "center", "end"]) });
      return c[/** @type {"row" | "col"} */ (kind)](props, ...Array.from({ length: r.int(1, 7) }, () => wild(r, depth - 1)));
    }
  }
}

/** @returns {[string, any, { width: number, height: number }][]} */
function wildCases() {
  const cells = [{ width: 120, height: 80 }, { width: 200, height: 100 }, { width: 320, height: 200 }, { width: 60, height: 40 }, { width: 260, height: 60 }];
  return Array.from({ length: 360 }, (_, i) => {
    const r = random(1000 + i);
    return /** @type {[string, any, any]} */ ([`seeded tree ${i}`, wild(r, r.int(1, 3)), cells[i % cells.length]]);
  });
}

const TEXTS = [...WORDS, "", "  ", "a  b", "tab\tx", "é", "👨‍👩‍👧", "שלום", "ไทย", "-a-b-", "aaaa bbbb cccc dddd eeee ffff", "x".repeat(80), "10 kΩ"];

/** Trees with every prop in play, mistakes among them: odd sizes, lines, backgrounds, sends, keys, bars out of range, grids with rows of the wrong length. A tree is still mostly sound, so the problems and fixes are what differ. @param {ReturnType<typeof random>} r @param {number} depth @returns {any} */
function rich(r, depth) {
  const size = () => r.pick([undefined, undefined, 0, 1, 0.5, 7.3, 8, 20, 33.3, 40, 70, 120, 200, "fill", "fit", { fill: 2 }, { fill: 0.5 }, { fill: 1 }, -3, "wide", NaN]);
  /** @param {Record<string, any>} p */
  const only = (p) => Object.fromEntries(Object.entries(p).filter(([, v]) => v !== undefined));
  const word = () => Array.from({ length: r.int(1, 4) }, () => r.pick(TEXTS)).join(r.pick([" ", "", "-"]));
  const kind = depth <= 0 ? r.pick(["text", "text", "button", "space", "meter", "slider"]) : r.pick(["row", "row", "col", "col", "col", "grid", "tabs", "text", "button", "space", "meter", "slider"]);
  const sized = () => only({ width: size(), height: size() });
  const extra = () => only({
    background: r.chance(0.15) ? r.pick(["shade", "paper", "red"]) : undefined,
    line: r.chance(0.15) ? r.pick([true, "top", ["top", "left"], "x", false]) : undefined,
    key: r.chance(0.15) ? r.int(1, 3) : undefined,
    send: r.chance(0.1) ? r.pick([send, { param: "p" }, 5]) : undefined,
    bogus: r.chance(0.03) ? 1 : undefined,
  });
  switch (kind) {
    case "text": return c.text(word(), only({ ...sized(), ...extra(), wrap: r.chance(0.4) ? true : undefined, maxLines: r.chance(0.25) ? r.pick([1, 2, 3, 0, 1.5]) : undefined, align: r.pick([undefined, "end", "center", "start", "x"]), bold: r.chance(0.2) ? true : undefined, color: r.chance(0.2) ? r.pick(["ink", "dim", "red"]) : undefined }));
    case "button": return c.button(word(), only({ ...sized(), ...extra(), disabled: r.chance(0.7) ? true : undefined, tone: r.chance(0.3) ? r.pick(["warn", "bad", "x"]) : undefined, send: r.chance(0.5) ? send : undefined }));
    case "space": return c.space(only({ ...sized(), ...extra() }));
    case "meter": return c.meter(only({ min: 0, max: r.pick([10, 0, -1]), value: r.pick([4, 0, 10, 11, -1]), ...sized(), ...extra(), tone: r.chance(0.2) ? "good" : undefined }));
    case "slider": return c.slider(only({ min: 0, max: 10, value: r.pick([4, 0, 10, 12]), step: r.chance(0.3) ? r.pick([1, 0, 0.5]) : undefined, disabled: r.chance(0.6) ? true : undefined, send: r.chance(0.5) ? { param: "p" } : undefined, ...sized(), ...extra() }));
    case "tabs": return c.tabs(only({ labels: Array.from({ length: r.int(0, 3) }, () => r.pick(["one", "a long tab label", "x".repeat(12), "漢"])), ...sized(), ...extra() }), ...Array.from({ length: r.int(0, 3) }, () => rich(r, depth - 1)));
    case "grid": {
      const cols = Array.from({ length: r.int(1, 4) }, () => r.pick([0, 5, 20, 40, 70.5, "fill", "fit", { fill: 2 }, { fill: 0.3 }]));
      const row = (/** @type {boolean} */ header) => c.gridRow(only({ header: header || undefined, ...(r.chance(0.2) ? { background: "shade" } : {}), ...(r.chance(0.1) ? { key: 1 } : {}) }), ...Array.from({ length: r.chance(0.1) ? r.int(0, 5) : cols.length }, () => (r.chance(0.15) ? null : rich(r, depth - 2))));
      return c.grid({ columns: cols, ...only({ gap: r.pick([undefined, 0, 4, 10, -1]), pad: r.pick([undefined, 6, [2, 8], [1, 2, 3], -2]), ...sized(), ...extra() }) }, ...(r.chance(0.5) ? [row(true)] : []), ...Array.from({ length: r.int(0, 6) }, () => row(false)), ...(r.chance(0.1) ? [row(true)] : []));
    }
    default: {
      const props = only({ ...sized(), ...extra(), gap: r.pick([undefined, 0, 2, 6, 14, 30, -1, 0.5]), pad: r.pick([undefined, 0, 4, [2, 10], 12, [0, 0], -5]), scroll: r.chance(0.3) ? true : undefined, justifyContent: r.pick([undefined, undefined, "end", "space_between", "center", "start", "bad"]), alignItems: r.pick([undefined, undefined, "center", "end", "start"]) });
      return c[/** @type {"row" | "col"} */ (kind)](props, ...Array.from({ length: r.int(0, 7) }, () => rich(r, depth - 1)));
    }
  }
}

/** @returns {[string, any, { width: number, height: number }][]} */
function richCases() {
  const cells = [{ width: 120, height: 80 }, { width: 200, height: 100 }, { width: 320, height: 200 }, { width: 60, height: 40 }, { width: 260, height: 60 }, { width: 0, height: 0 }, { width: 1, height: 1 }, { width: 7.5, height: 300 }, { width: 1000, height: 20 }];
  return Array.from({ length: 150 }, (_, i) => {
    const r = random(5000 + i);
    return /** @type {[string, any, any]} */ ([`rich tree ${i}`, rich(r, r.int(1, 4)), cells[i % cells.length]]);
  });
}

/** Strings the measuring is held to: Latin, accents, Greek, Cyrillic, CJK, emoji, right to left, Thai, marks, joiners. */
const SAMPLES = [
  "", "a", "abc ñ 30° … “q” €", "aaaa bbbb cccc dddd eeee", "north-glass-house", "abcdefghij", "αβ", "Жж", "é", "é", "漢", "漢字漢字", "→", "😀", "a漢漢😀",
  "ת", "שלום", "ไทย", "a​b", "a­b", "👍🏽", "👨‍👩‍👧", "🇨🇦", "🇨🇦🇺🇸", "x️", "٣", "हिंदी", "ａｂｃ", "한글", "日本語 text and more text to wrap at some width", "à́b", "́", "tab\tand space", "-a-b-", "a- b -c", "word word", "ok😀ok", "𝐀𝐁", "😀😀😀😀😀😀",
  "a".repeat(100), "word ".repeat(30), "ünïcödé wörds hëre", "—dash– and ‘quotes’", "Ωmega Δelta",
  // characters whose decomposition starts in or out of the covered ranges, and the controls and joiners a mark may follow
  "10 kΩ", "K", "Å", "≠ ≮ ≯", "ǯ", "ʹ", "` ´", "ἀἈ", "a\u0085", "\u0085", "a\u0085 b",
  "\ẗ", "​‌", "⁠̈", "﻿́a", "a­́", "\u{1f1e6}‍\u{1f1e8}", "\u{1f1e8}⃣\u{1f1fa}\u{1f1e6}", "\u{1f1f8}️\u{1f3fd}\u{1f1fa}", "👨‍👩‍👧‍👦 ok",
];
const ROOMS = [0, 5, 7, 14, 22, 28, 50, 100, 200];

function measureGolden() {
  return SAMPLES.map((text) => ({
    text,
    graphemes: graphemes(text),
    width: textWidth(text),
    unmeasured: unmeasured(text),
    wraps: ROOMS.map((room) => wrap(text, room)),
    truncates: ROOMS.map((room) => truncate(text, room)),
  }));
}

/** Everything the panel job writes, by path under the repo root. */
export function panelGoldens() {
  return {
    "crates/wb-panel/tests/golden/panel.json": [...CASES.map(([name, tree, cell]) => caseOf(name, tree, cell ?? CELL)), ...wildCases().map(([name, tree, cell]) => caseOf(name, tree, cell, true)), ...richCases().map(([name, tree, cell]) => caseOf(name, tree, cell, true))],
    "crates/wb-panel/tests/golden/measure.json": measureGolden(),
  };
}
