// The render check: `render` called on the snapshots of a real run, in Node with no browser. Each failure names the
// view and says what to fix. The pages that were broken while their checkers passed (the dogfood's finding 1) are what
// this is for: nothing ran the view.
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkRender, declaredOf, VIEW_CODES } from "../index.js";

/** @typedef {{ code: string, message: string }} Refused */

const declared = { grips: ["move", "reach"], controls: { gain: ["value"], pads: ["key", "on"] }, params: ["tilt"], judge: () => [] };
const frame = { name: "u", extent: { min: [0, 0], max: [100, 50] } };
/** @param {Record<string, any>} [o] */
const snap = (o = {}) => ({ T: 0, state: { n: 1 }, params: { tilt: 2 }, ranges: {}, outputs: {}, reads: {}, grips: [], frame: null, status: { paused: false, live: true }, ...o });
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
  assert.deepEqual(Object.keys(VIEW_CODES), ["W001", "W002", "W003", "W004", "W005", "W006", "W007", "W008", "W009", "W010", "W011", "W012", "W013"]);
});

test("declaredOf reads what a gesture attribute may name (a part's Grips, each Control's record fields, its params) and carries the host's judge", () => {
  const ui = { grips: { move: {}, reach: {} }, controls: { gain: { kind: "number", seam: "Event<{ value: f64 }>", decl: { min: 0, max: 1 } }, pads: { kind: "buttons", seam: "Event<{ key: str, on: bool }>" } } };
  const judge = () => [];
  // (issue wBZMvp) what a gesture sends is no longer judged from a reading of the declarations kept here (limits,
  // judged, paramDecls): those mirrored the host and drifted from it. The host's own judge is handed in instead.
  assert.deepEqual(declaredOf(ui, { params: { tilt: { value: 1 } } }, judge), { grips: ["move", "reach"], controls: { gain: ["value"], pads: ["key", "on"] }, records: {}, params: ["tilt"], judge });
  assert.deepEqual(declaredOf({}, {}, judge), { grips: [], controls: {}, records: {}, params: [], judge });
  const record = { controls: { place: { kind: "record", seam: "Event<{ vial: f64, how: str = 'keep' }>" } } };
  assert.deepEqual(declaredOf(record, {}, judge).records, { place: { fields: ["vial", "how"], required: ["vial"] } });
});

// Issue wBZMvp: W009 was a second reading of the host's rules and passed seven classes of markup the host refuses on
// every event. The check now builds each event a piece of markup can send, as the shell builds it, and asks the judge
// the host asks at event time (kit/page/host's session.viewJudge; its agreement with the host is tested there, on a
// loaded workbench). Here the judge is a stand-in that records what it is asked.
// The names are an FM voice's per-operator level (a keyed Control whose instances have their own ranges) and a lens's
// glass picker (a bound choice), neither a founding example's.
const NAMES = { grips: [], controls: { gain: ["value"], title: ["value"], glass: ["value"], level: ["key", "value"], pads: ["key", "on"] }, params: ["tilt", "name"] };
/**
 * The check on one markup, with a judge that records each event it is asked and refuses what `refuse` picks.
 * @param {string} markup @param {(type: string, detail: any) => Refused | null} [refuse] @param {any[]} [snapshots]
 */
function asked(markup, refuse = () => null, snapshots = [snap()]) {
  /** @type {Array<[string, any]>} */
  const events = [];
  const judge = (/** @type {string} */ type, /** @type {any} */ detail) => { events.push([type, detail]); const r = refuse(type, detail); return r ? [r] : []; };
  return { found: checkRender({ view: "p.view.v", render: () => markup, snapshots, declared: { ...NAMES, judge } }), events };
}
const judged = (/** @type {string} */ markup) => asked(markup).found;

test("the check does not run without the host's judge: a gesture nobody judged is never passed", () => {
  assert.throws(() => checkRender({ view: "p.view.v", render: () => `<p/>`, snapshots: [snap()], declared: /** @type {any} */ ({ grips: [], controls: {}, params: [] }) }), /judge/);
});

test("W009: a click is judged as the event the shell sends for it: a Control's record, a param's value, an argument's", () => {
  const markup = `<div><button wb-control="gain" wb-value='{"value": 999}'>x</button><button wb-param="tilt" wb-value="9999">y</button><button wb-edit="arg.nope" wb-value="[1, 2]">z</button><button wb-edit="param.name" wb-value='"c"'>c</button></div>`;
  const all = asked(markup);
  assert.deepEqual(all.found, []);
  assert.deepEqual(all.events, [
    ["wb-control", { control: "gain", value: { value: 999 }, phase: "commit", time: 0 }],
    ["wb-param", { param: "tilt", value: 9999, phase: "commit" }],
    ["wb-edit", { to: "arg.nope", value: [1, 2], phase: "commit" }],
    ["wb-edit", { to: "param.name", value: "c", phase: "commit" }],
  ]);
  const far = asked(markup, (type) => (type === "wb-control" ? { code: "N012", message: "its value 999 is above the maximum 1" } : null)).found;
  assert.deepEqual(codes(far), ["W009"]);
  assert.equal(far[0].message, `p.view.v: <button wb-control="gain"> sends {"value":999}, which the host refuses: N012 its value 999 is above the maximum 1`);
  assert.match(far[0].fix, /record/);
  // finding 2: an argument's target was not judged at all
  const arg = asked(markup, (_, d) => (d.to === "arg.nope" ? { code: "H011", message: "no call of part p's Program is at arg.nope" } : null)).found;
  assert.deepEqual(codes(arg), ["W009"]);
  assert.match(arg[0].message, /<button wb-edit="arg\.nope"> sends \[1,2\], which the host refuses: H011 no call/);
  assert.match(arg[0].fix, /arg\.<address>/);
  assert.deepEqual(codes(asked(markup, () => ({ code: "N008", message: "no" })).found), ["W009", "W009", "W009", "W009"], "each element's refusal is its own");
});

test("W009: a bound select is judged for each option it can send, in both phases the shell sends (a lens's glass picker)", () => {
  const picker = `<select wb-control="glass" value="BK7"><option value="BK7">BK7</option><option value="SF11">SF11</option></select>`;
  const all = asked(picker);
  assert.deepEqual(all.found, []);
  assert.deepEqual(all.events, [
    ["wb-control", { control: "glass", value: { value: "BK7" }, phase: "preview", time: 0 }],
    ["wb-control", { control: "glass", value: { value: "BK7" }, phase: "commit", time: 0 }],
    ["wb-control", { control: "glass", value: { value: "SF11" }, phase: "preview", time: 0 }],
    ["wb-control", { control: "glass", value: { value: "SF11" }, phase: "commit", time: 0 }],
  ]);
  // finding 3: an option the choice lacks was passed, since a select was judged by the type it sends alone
  const found = asked(picker, (_, d) => (d.value.value === "SF11" ? { code: "N012", message: `'value' is "SF11", not a 'BK7' | 'F2'` } : null)).found;
  assert.deepEqual(codes(found), ["W009"]);
  assert.equal(found[0].message, `p.view.v: <select wb-control="glass"> can send {"value":"SF11"}, which the host refuses: N012 'value' is "SF11", not a 'BK7' | 'F2'`);
  assert.match(found[0].fix, /<option value="<value>">/);
});

test("W009: a bound input's record is wb-value's fields with the input's own value in its field (an FM voice's per-operator level)", () => {
  // the instance's own range is on the input (0 to 2, wider than another operator's): the host's judge decides, not a declaration
  const knob = `<input type="range" min="0" max="2" wb-control="level" wb-value='{"key": "modulator", "value": "junk"}'/>`;
  const all = asked(knob);
  assert.deepEqual(all.found, []);
  assert.deepEqual(all.events.filter(([, d]) => d.phase === "commit").map(([, d]) => d.value), [{ key: "modulator", value: 0 }, { key: "modulator", value: 1 }, { key: "modulator", value: 2 }], "the other fields are sent, and the bound field's own entry in wb-value is the input's");
  const found = asked(knob, (_, d) => (d.value.value >= 1 ? { code: "N012", message: `its value ${d.value.value} is above the maximum 0.5` } : null)).found;
  assert.deepEqual(codes(found), ["W009"], "one element is one diagnostic, however many of its values are refused");
  assert.match(found[0].message, /<input type="range" wb-control="level"> can send \{"key":"modulator","value":1\}, which the host refuses: N012 its value 1 is above the maximum 0\.5 \(and 1 more of the 3 values it can send\)/);
  assert.match(found[0].fix, /min="<min>" max="<max>"/);
  const field = asked(`<input type="checkbox" wb-control="pads" wb-field="on" wb-value='{"key": "a"}'/>`).events.map(([, d]) => d.value);
  assert.deepEqual(field, [{ key: "a", on: true }, { key: "a", on: true }, { key: "a", on: false }, { key: "a", on: false }]);
});

test("W009: an input whose values are open is judged at what it can send: a number input's ends, a text as long as its maxlength lets it be", () => {
  const open = asked(`<input type="number" wb-param="tilt"/>`).events.map(([, d]) => d.value);
  assert.ok(open.includes(Number.MAX_VALUE) && open.includes(-Number.MAX_VALUE), "no min or max: the largest numbers there are");
  const held = asked(`<input type="number" min="-40" max="40" wb-edit="param.tilt"/>`);
  assert.ok(held.events.every(([type, d]) => type === "wb-edit" && d.to === "param.tilt" && d.value >= -40 && d.value <= 40) && held.events.some(([, d]) => d.value === 40));
  const long = asked(`<input type="text" wb-control="title"/>`, (_, d) => (d.value.value.length > 8 ? { code: "N012", message: "its value is too long" } : null)).found;
  assert.deepEqual(codes(long), ["W009"]);
  assert.match(long[0].message, /<input type="text" wb-control="title"> can send \{"value":a text of \d+ characters\}, which the host refuses: N012 its value is too long/);
  assert.ok(long[0].message.length < 400, "a long text is described, not printed");
  assert.match(long[0].fix, /maxlength="<n>"/);
  assert.deepEqual(asked(`<input type="text" maxlength="8" wb-control="title"/>`, (_, d) => (d.value.value.length > 8 ? { code: "N012", message: "long" } : null)).found, []);
});

test("W009: a bound input is judged in both phases: a refusal of its commit alone is a refusal (a param that plays and cannot be written back)", () => {
  const found = asked(`<input type="checkbox" wb-param="tilt"/>`, (_, d) => (d.phase === "commit" && d.value === false ? { code: "H011", message: "plays, and cannot be written back" } : null)).found;
  assert.deepEqual(codes(found), ["W009"]);
  assert.match(found[0].message, /<input type="checkbox" wb-param="tilt"> can send false, which the host refuses: H011 plays/);
  assert.deepEqual(codes(asked(`<input type="checkbox" wb-param="tilt"/>`, (_, d) => (d.phase === "preview" ? { code: "N008", message: "no" } : null)).found), ["W009"], "and of its preview alone");
});

test("W010: a bound input the check cannot judge is refused, never passed; a disabled one sends nothing and is not asked about", () => {
  const file = asked(`<input type="file" wb-control="title"/>`);
  assert.deepEqual(codes(file.found), ["W010"]);
  assert.match(file.found[0].message, /p\.view\.v: <input type="file" wb-control="title">.*path/);
  assert.match(file.found[0].fix, /type="text"/);
  assert.deepEqual(file.events, []);
  assert.deepEqual(codes(judged(`<input type="hidden" wb-param="tilt"/>`)), ["W010"]);
  assert.deepEqual(asked(`<input type="number" disabled="disabled" wb-param="tilt"/>`), { found: [], events: [] });
});

test("W005 is said once and its gesture is not judged again; the same refusal on every snapshot is said once", () => {
  const unknown = asked(`<button wb-control="gian" wb-value='{"value": 1}'>x</button>`, () => ({ code: "N013", message: "no" }));
  assert.deepEqual([codes(unknown.found), unknown.events], [["W005"], []]);
  const field = asked(`<button wb-control="gain" wb-value='{"value": 0, "zz": 1}'>x</button>`, () => ({ code: "N012", message: "no" }));
  assert.deepEqual([codes(field.found), field.events], [["W005"], []]);
  const twice = asked(`<button wb-control="gain" wb-value='{"value": 5}'>x</button>`, () => ({ code: "N012", message: "no" }), [snap({ T: 0 }), snap({ T: 1 })]);
  assert.deepEqual([codes(twice.found), twice.events.length], [["W009"], 2], "judged on every snapshot: the judge's answer is the state's");
});

// Finding 1: the browser lower-cases an attribute's name, so these send on the page, and the check read none of them
test("a gesture attribute in upper case is judged as the page holds it, and one written twice in two cases is W007", () => {
  const upper = asked(`<div><button WB-CONTROL="gain" WB-VALUE='{"value": 999}'>x</button><input type="number" WB-PARAM="tilt"/></div>`, (type) => (type === "wb-control" ? { code: "N012", message: "above" } : null));
  assert.deepEqual(codes(upper.found), ["W009"]);
  assert.deepEqual(upper.events[0], ["wb-control", { control: "gain", value: { value: 999 }, phase: "commit", time: 0 }]);
  assert.ok(upper.events.some(([type, d]) => type === "wb-param" && d.param === "tilt"));
  assert.deepEqual(codes(judged(`<button Wb-Control="nope" Wb-Value='{"value": 1}'>x</button>`)), ["W005"]);
  const twice = asked(`<button wb-control="gain" wb-value='{"value": 0.5}' WB-VALUE='{"value": 999}'>x</button>`);
  assert.deepEqual([codes(twice.found), twice.events], [["W007"], []]);
  assert.match(twice.found[0].fix, /once, in lower case/);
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
