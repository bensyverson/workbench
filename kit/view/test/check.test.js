// The render check: `render` called on the snapshots of a real run, in Node with no browser. Each failure names the
// view and says what to fix. The pages that were broken while their checkers passed (the dogfood's finding 1) are what
// this is for: nothing ran the view.
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkRender, declaredOf, VIEW_CODES } from "../index.js";

const declared = { grips: ["move", "reach"], controls: { gain: ["value"], pads: ["key", "on"] }, params: ["tilt"], limits: { gain: { min: 0, max: 1 } } };
const frame = { name: "u", extent: { min: [0, 0], max: [100, 50] } };
/** @param {Record<string, any>} [o] */
const snap = (o = {}) => ({ T: 0, state: { n: 1 }, params: { tilt: 2 }, outputs: {}, reads: {}, grips: [], frame: null, status: { paused: false, live: true }, ...o });
/** @param {(s: any) => any} render @param {any[]} [snapshots] */
const check = (render, snapshots = [snap()]) => checkRender({ view: "p.view.v", render, snapshots, declared });
const codes = (/** @type {any[]} */ ds) => ds.map((d) => d.code);

test("a render that gives well-formed markup with declared gestures passes", () => {
  const grips = [{ id: "move", index: 0, kind: "translate", at: [1, 2], disabled: false }, { id: "move", index: 1, kind: "translate", at: [3, 4], disabled: false }, { id: "reach", index: 0, kind: "length", at: [5, 6], disabled: true }];
  const render = (/** @type {any} */ s) => `<svg>${s.grips.filter((/** @type {any} */ g) => !g.disabled).map((/** @type {any} */ g) => `<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="6"/>`).join("")}</svg>`;
  assert.deepEqual(check(render, [snap({ grips, frame })]), []);
  assert.deepEqual(check(() => `<div><input type="range" min="0" max="1" wb-control="gain"/><input type="checkbox" wb-control="pads" wb-field="on" wb-value='{"key":"a"}'/><input wb-param="tilt"/><input wb-edit="param.tilt"/><button wb-edit="arg.p.x#0:0" wb-value="1">x</button></div>`), []);
});

test("W001: a throw names the view, the snapshot's T and the error", () => {
  const ds = check((s) => s.state.missing.length, [snap({ T: 0.5 })]);
  assert.deepEqual(codes(ds), ["W001"]);
  assert.match(ds[0].message, /p\.view\.v's render threw at T = 0\.5: .*length/);
  assert.match(ds[0].fix, /total/);
});

test("W002: a result that is not a string", () => {
  const ds = check(() => ({ html: "<p/>" }));
  assert.deepEqual(codes(ds), ["W002"]);
  assert.match(ds[0].message, /p\.view\.v's render returned an object, not a string/);
});

test("W003: markup that is not well formed, with the place", () => {
  const ds = check(() => `<div>\n<input type="range"></div>`);
  assert.deepEqual(codes(ds), ["W003"]);
  assert.match(ds[0].message, /p\.view\.v's markup is not well formed at line 2, column 21: <\/div> closes <input>/);
});

test("W004: an enabled Grip in the snapshot with no handle in the markup; a disabled one needs none", () => {
  const grips = [{ id: "move", index: 0, kind: "translate", at: [1, 2], disabled: false }, { id: "move", index: 1, kind: "translate", at: [3, 4], disabled: false }, { id: "reach", index: 0, kind: "length", at: [5, 6], disabled: true }];
  const ds = check(() => `<svg><circle wb-grip="move" wb-at="1 2" r="6"/></svg>`, [snap({ grips, frame })]);
  assert.deepEqual(codes(ds), ["W004"]);
  assert.match(ds[0].message, /the Grip move \[1\] is enabled .* no element of p\.view\.v's markup is its handle/);
  assert.match(ds[0].fix, /wb-grip="move" wb-index="1" wb-at="3 4"/);
});

test("W005: a gesture attribute naming a Grip, a Control, a record field or a param the part does not declare", () => {
  const ds = check(() => `<div><i wb-grip="mve"/><button wb-control="gian" wb-value='{"value":1}'>x</button><input wb-control="gain" wb-field="amount"/><button wb-control="pads" wb-value='{"key":"a","no":true}'>y</button><input wb-param="tlit"/><input wb-edit="param.nope"/></div>`);
  assert.deepEqual(codes(ds), ["W005", "W005", "W005", "W005", "W005", "W005"]);
  assert.match(ds[0].message, /wb-grip="mve".*no Grip.*Did you mean 'move'/);
  assert.match(ds[1].message, /wb-control="gian".*no Control.*gain, pads/);
  assert.match(ds[2].message, /wb-field="amount".*Control gain.*record.*value/);
  assert.match(ds[3].message, /wb-value.*field 'no'.*Control pads.*key, on/);
  assert.match(ds[4].message, /wb-param="tlit".*no param.*tilt/);
  assert.match(ds[5].message, /wb-edit="param\.nope".*no param/);
});

test("W006: a render that gives different text for the same snapshot is not pure", () => {
  let n = 0;
  const ds = check(() => `<p>${n++}</p>`);
  assert.deepEqual(codes(ds), ["W006"]);
  assert.match(ds[0].message, /p\.view\.v's render is not pure/);
});

test("W007: a gesture attribute that cannot be read, and markup the frame rule cannot land", () => {
  assert.deepEqual(codes(check(() => `<a wb-control="gain"/>`)), ["W007"]);
  const ds = check(() => `<div>framed</div>`, [snap({ frame })]);
  assert.deepEqual(codes(ds), ["W007"]);
  assert.match(ds[0].message, /p\.view\.v.*one <svg> root/);
});

test("a problem that repeats on every snapshot is said once, and the check goes through every snapshot", () => {
  /** @type {number[]} */
  const seen = [];
  const ds = check((s) => { seen.push(s.T); return s.T === 2 ? 5 : `<p>`; }, [snap({ T: 1 }), snap({ T: 2 }), snap({ T: 3 })]);
  assert.deepEqual(codes(ds), ["W003", "W002"]);
  assert.deepEqual([...new Set(seen)], [1, 2, 3]);
});

test("every code is in the table", () => {
  assert.deepEqual(Object.keys(VIEW_CODES), ["W001", "W002", "W003", "W004", "W005", "W006", "W007", "W008", "W009"]);
});

test("declaredOf reads a part's declarations: its Grips, each Control's record fields, its params", () => {
  const ui = { grips: { move: {}, reach: {} }, controls: { gain: { kind: "number", seam: "Event<{ value: f64 }>", decl: { min: 0, max: 1 } }, pads: { kind: "buttons", seam: "Event<{ key: str, on: bool }>" } } };
  assert.deepEqual(declaredOf(ui, { params: { tilt: { value: 1 } } }), declared);
  assert.deepEqual(declaredOf({ controls: { name: { kind: "text", seam: "Event<{ value: str }>", decl: {} }, short: { kind: "text", seam: "Event<{ value: str }>", decl: { max: 8 } } } }, {}).limits, { name: { maxLength: 256 }, short: { maxLength: 8 } }, "a text with no max has the run's default");
  assert.deepEqual(declaredOf({}, {}), { grips: [], controls: {}, params: [], limits: {} });
});

test("W009: a native input bound to a Control lets through what the host refuses: a range wider than the Control's, or none", () => {
  // the host refuses a number outside min..max and a text over its max (N012); it never clamps, so the input must hold the range
  const limits = { gain: { min: 0, max: 1 }, name: { maxLength: 8 } };
  const d = { ...declared, controls: { ...declared.controls, name: ["value"] }, limits };
  const run = (/** @type {string} */ markup) => checkRender({ view: "p.view.v", render: () => markup, snapshots: [snap()], declared: d });
  assert.deepEqual(run(`<div><input type="range" min="0" max="1" wb-control="gain"/><input type="number" min="0.2" max="0.8" wb-control="gain"/><input type="text" maxlength="8" wb-control="name"/></div>`), []);
  const wide = run(`<input type="range" min="0" max="2" wb-control="gain"/>`);
  assert.deepEqual(codes(wide), ["W009"]);
  assert.match(wide[0].message, /max="2".*Control gain.*0 to 1/);
  assert.match(wide[0].fix, /min="0" max="1"/);
  assert.match(run(`<input type="number" wb-control="gain"/>`)[0].message, /no min.*Control gain/);
  assert.match(run(`<input type="range" wb-control="gain"/>`)[0].message, /no min/, "a range input's own default is 0 to 100");
  const long = run(`<input type="text" wb-control="name"/>`);
  assert.deepEqual(codes(long), ["W009"]);
  assert.match(long[0].message, /no maxlength.*Control name.*8/);
  assert.deepEqual(codes(run(`<textarea maxlength="9" wb-control="name"/>`)), ["W009"]);
  assert.deepEqual(run(`<select wb-control="name" value="a"><option>a</option></select>`), [], "a select sends only its options");
});
