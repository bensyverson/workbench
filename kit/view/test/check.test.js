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
  // (review EPJBZJ) the value gained two keys, so what a gesture sends can be judged as the host judges it: how each
  // Control's record is judged, and each param's declaration
  const { judged: how, paramDecls, ...names } = declaredOf(ui, { params: { tilt: { value: 1 } } });
  assert.deepEqual(names, declared);
  assert.deepEqual(paramDecls, { tilt: { value: 1 } });
  assert.deepEqual(Object.keys(how ?? {}), ["gain", "pads"]);
  assert.deepEqual(how?.gain.decl, { kind: "number", min: 0, max: 1 });
  assert.equal(how?.gain.seam.kind, "record");
  assert.equal(how?.gain.keyed, false);
  assert.equal(declaredOf({ controls: { own: { kind: "number", local: true, seam: "Event<{ value: f64 }>", decl: { min: 0, max: 1 } } } }, {}).judged?.own.seam, null, "a part-local Control is no page input: no seam judges its record");
  assert.equal(declaredOf({ controls: { knob: { kind: "number", seam: "Event<{ key: str, value: f64 }>", decl: { each: "ops", min: 0, max: 1 } } } }, {}).judged?.knob.keyed, true);
  assert.deepEqual(declaredOf({ controls: { name: { kind: "text", seam: "Event<{ value: str }>", decl: {} }, short: { kind: "text", seam: "Event<{ value: str }>", decl: { max: 8 } } } }, {}).limits, { name: { maxLength: 256 }, short: { maxLength: 8 } }, "a text with no max has the run's default");
  assert.deepEqual(declaredOf({}, {}), { grips: [], controls: {}, params: [], limits: {}, judged: {}, paramDecls: {} });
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

// Review EPJBZJ: the check and the fuzzer both passed a view whose every gesture the host refuses, since neither read
// what the markup itself sends. These are judged by the host's own rules (kit/seam's valueProblem, kit/run's
// controlRangeProblem, kit/define's misfit), so the check refuses what the host refuses and nothing else.
const UI = {
  grips: {},
  controls: {
    gain: { kind: "number", seam: "Event<{ value: f64 }>", decl: { kind: "number", min: 0, max: 1, value: 0.5 } },
    on: { kind: "toggle", seam: "Event<{ value: bool }>", decl: { kind: "toggle", value: false } },
    mode: { kind: "choice", seam: "Event<{ value: 'soft' | 'hard' }>", decl: { kind: "choice", options: ["soft", "hard"], value: "soft" } },
    title: { kind: "text", seam: "Event<{ value: str }>", decl: { kind: "text", max: 8 } },
    keys: { kind: "triggers", seam: "Event<{ index: f64, on: bool, velocity: f64 }>", decl: { kind: "triggers", count: 4 } },
    knob: { kind: "number", seam: "Event<{ key: str, value: f64 }>", decl: { kind: "number", each: "ops", min: 0, max: 1, value: 0 } },
    own: { kind: "number", local: true, seam: "Event<{ value: f64 }>", decl: { kind: "number", min: 0, max: 10, value: 1, to: "param.tilt" } },
  },
};
const RECORD = { params: { tilt: { value: 0, min: -40, max: 40 }, name: { value: "a", options: ["a", "b"] }, free: { value: 1 }, flag: { value: true } } };
const judged = (/** @type {string} */ markup) => checkRender({ view: "p.view.v", render: () => markup, snapshots: [snap()], declared: declaredOf(UI, RECORD) });

test("W009: a click whose wb-value the host refuses: a record outside the Control's range, of the wrong type, or missing a field", () => {
  assert.deepEqual(judged(`<div><button wb-control="gain" wb-value='{"value": 0}'>mute</button><button wb-control="mode" wb-value='{"value": "hard"}'>hard</button><button wb-control="keys" wb-value='{"index": 2, "on": true, "velocity": 1}'>c</button><button wb-control="knob" wb-value='{"key": "a", "value": 0.5}'>half</button><button wb-control="own" wb-value='{"value": 10}'>top</button></div>`), [], "records the host takes");
  const far = judged(`<button wb-control="gain" wb-value='{"value": 999}'>x</button>`);
  assert.deepEqual(codes(far), ["W009"]);
  assert.match(far[0].message, /p\.view\.v: <button wb-control="gain"> sends \{"value":999\}, which the host refuses: its value 999 is above the maximum 1/);
  assert.match(far[0].fix, /min/);
  assert.deepEqual(codes(judged(`<button wb-control="gain" wb-value='{"value": "loud"}'>x</button>`)), ["W009"], "a string for an f64");
  assert.deepEqual(codes(judged(`<button wb-control="gain" wb-value='{}'>x</button>`)), ["W009"], "no value at all");
  assert.deepEqual(codes(judged(`<button wb-control="mode" wb-value='{"value": "medium"}'>x</button>`)), ["W009"], "an option the choice lacks");
  assert.deepEqual(codes(judged(`<button wb-control="keys" wb-value='{"index": 2}'>x</button>`)), ["W009"], "a record missing fields");
  assert.deepEqual(codes(judged(`<button wb-control="own" wb-value='{"value": 11}'>x</button>`)), ["W009"], "a part-local Control's range is the page's to refuse");
  // an unknown field is W005's, said once
  assert.deepEqual(codes(judged(`<button wb-control="gain" wb-value='{"value": 0, "zz": 1}'>x</button>`)), ["W005"]);
  // a keyed Control's range is its instance's, which a declaration alone does not give: only the seam judges it
  assert.deepEqual(judged(`<button wb-control="knob" wb-value='{"key": "a", "value": 7}'>x</button>`), []);
});

test("W009: a bound input that sends a value of a type its Control's field does not take, or leaves a field out", () => {
  assert.deepEqual(judged(`<div><input type="range" min="0" max="1" wb-control="gain"/><input type="checkbox" wb-control="on"/><select wb-control="mode" value="soft"><option value="soft">soft</option></select><input type="radio" name="m" value="hard" wb-control="mode"/><textarea maxlength="8" wb-control="title"/><input type="range" min="0" max="1" wb-control="keys" wb-field="velocity" wb-value='{"index": 0, "on": true}'/></div>`), [], "each input sends what its field takes");
  const select = judged(`<select wb-control="gain" value="0.5"><option value="0.5">half</option></select>`);
  assert.deepEqual(codes(select), ["W009"]);
  assert.match(select[0].message, /<select wb-control="gain"> sends a string, and the field value of the Control gain takes a number \(f64\)/);
  assert.match(select[0].fix, /type="range"|type="number"/);
  assert.deepEqual(codes(judged(`<input type="text" maxlength="3" wb-control="gain"/>`)), ["W009"], "a text input sends a string");
  assert.deepEqual(codes(judged(`<input type="checkbox" wb-control="gain"/>`)), ["W009"], "a checkbox sends a bool");
  assert.deepEqual(codes(judged(`<input type="range" min="0" max="1" wb-control="title"/>`)), ["W009"], "a range sends a number");
  assert.deepEqual(codes(judged(`<input type="number" wb-control="on"/>`)), ["W009"]);
  const part = judged(`<input type="range" min="0" max="1" wb-control="keys" wb-field="velocity"/>`);
  assert.deepEqual(codes(part), ["W009"]);
  assert.match(part[0].message, /leaves out index, on/);
  assert.match(part[0].fix, /wb-value/);
});

test("W009: a param's click and bound input are held to the param's declaration, as the run holds them (N008)", () => {
  assert.deepEqual(judged(`<div><input type="number" min="-40" max="40" wb-param="tilt"/><input type="range" min="-10" max="10" wb-edit="param.tilt"/><button wb-param="tilt" wb-value="0">level</button><select wb-param="name" value="a"><option value="a">a</option></select><input type="number" wb-param="free"/><input type="checkbox" wb-param="flag"/><button wb-edit="param.name" wb-value='"b"'>b</button></div>`), []);
  const far = judged(`<button wb-param="tilt" wb-value="9999">x</button>`);
  assert.deepEqual(codes(far), ["W009"]);
  assert.match(far[0].message, /<button wb-param="tilt"> sends 9999, which the host refuses: .*-40\.\.40/);
  assert.deepEqual(codes(judged(`<button wb-edit="param.tilt" wb-value='"up"'>x</button>`)), ["W009"], "a string for a number param");
  assert.deepEqual(codes(judged(`<button wb-param="name" wb-value='"c"'>x</button>`)), ["W009"], "not one of its options");
  const text = judged(`<input type="text" wb-param="tilt"/>`);
  assert.deepEqual(codes(text), ["W009"]);
  assert.match(text[0].message, /sends a string, and the param tilt takes a number/);
  const open = judged(`<input type="number" wb-param="tilt"/>`);
  assert.deepEqual(codes(open), ["W009", "W009"]);
  assert.match(open[0].message, /no min, and the param tilt takes -40 to 40/);
  assert.deepEqual(codes(judged(`<input type="number" min="-40" max="50" wb-edit="param.tilt"/>`)), ["W009"]);
});

test("W009 reads an input's type and limits as a browser does: any letter case, and an empty min or max is none", () => {
  assert.deepEqual(codes(judged(`<input type="RANGE" wb-control="gain"/>`)), ["W009", "W009"], "type=RANGE is a range, with no min and no max");
  assert.deepEqual(codes(judged(`<input type="number" min="" max="" wb-control="gain"/>`)), ["W009", "W009"], "an empty min is no min: the shell does not hold the number to it");
  assert.deepEqual(judged(`<input type="text" maxLength="8" wb-control="title"/>`), [], "an HTML attribute's name is read in any case");
  assert.deepEqual(judged(`<input TYPE="range" MIN="0" MAX="1" wb-control="gain"/>`), []);
});

test("W007: an HTML element written in upper case, which the shell would make an unknown element", () => {
  const ds = judged(`<div><INPUT type="range" min="0" max="1" wb-control="gain"/></div>`);
  assert.deepEqual(codes(ds), ["W007"]);
  assert.match(ds[0].message, /<INPUT> is written in upper case/);
  assert.match(ds[0].fix, /<input/);
  // SVG's own mixed-case names are as they are, and HTML begins again inside a foreignObject
  assert.deepEqual(judged(`<div><svg><linearGradient id="g"/><clipPath id="c"/><foreignObject><p>text</p></foreignObject></svg></div>`), []);
  assert.deepEqual(codes(judged(`<svg><foreignObject><P>text</P></foreignObject></svg>`)), ["W007"]);
});
