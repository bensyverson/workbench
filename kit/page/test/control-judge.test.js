// @ts-nocheck: the stubs stand in for the page's own closures.
// The page's judge of a Control's record with no effect (issue wBZMvp): `judge(name, record)` answers what
// `control(name, record)` would refuse, by the same code path up to the first effect, and logs, previews and commits
// nothing. The render check asks it for every record a view's markup can send, so the check holds no rule of the
// page's. The Controls are an FM voice's (a per-operator level whose instances have their own ranges) and a lens's
// (a glass picker, a choice), neither a founding example's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createControls } from "../controls.js";
import { RunError } from "../../run/index.js";
import { checkRender } from "../../view/index.js";

function desk({ writeProblem = () => null, buildProblem } = {}) {
  const logged = [], previews = [], reported = [];
  const ui = {
    controls: {
      level: { kind: "number", keyed: true, input: "level", decl: { kind: "number", min: 0, max: 1, value: 0 } },
      trim: { kind: "number", local: true, seam: "Event<{ value: f64 }>", decl: { kind: "number", min: 0, max: 10, value: 1, to: "param.trim" } },
      bend: { kind: "number", local: true, seam: "Event<{ value: f64@px, at: point1@s, velocity: f64 = 1 }>", decl: { kind: "number", to: "param.bend" } },
      // a wired Control that also writes its value back to an argument of its part's Program
      ratio: { kind: "number", input: "ratio", decl: { kind: "number", min: 0, max: 8, value: 1, to: "arg.voice.osc:0" } },
    },
  };
  const c = createControls({
    composed: { parts: [{ name: "page", dialect: "page" }, { name: "voice", dialect: "fm" }], wires: ["level", "glass", "gain", "title"].map((n) => ({ from: `page.out.${n}`, to: `voice.in.${n}` })) },
    controls: {
      level: { kind: "number", keyed: true, seam: "Event<{ key: str, value: f64 }>", decl: ui.controls.level.decl },
      glass: { kind: "choice", seam: "Event<{ value: 'BK7' | 'SF11' }>", decl: { kind: "choice", options: ["BK7", "SF11"], value: "BK7" } },
      gain: { kind: "number", seam: "Event<{ value: f64 }>", decl: { kind: "number", min: 0, max: 1, value: 0.5 } },
      title: { kind: "text", seam: "Event<{ value: str }>", decl: { kind: "text", max: 8 } },
      // its seam gives value a default, so a record without one reaches the write-back's own check
      "voice.ratio": { kind: "number", part: "voice", control: "ratio", seam: "Event<{ value: f64 = 1 }>", decl: { kind: "number", min: 0, max: 8, value: 1, to: "arg.voice.osc:0" } },
    },
    uiOfPart: (part) => (part === "voice" ? ui : null),
    compiledOf: () => ({ instances: { level: [{ key: "carrier", value: 0, max: 0.5 }, { key: "modulator", value: 0, max: 2 }] } }),
    writeProblem,
    ...(buildProblem ? { buildProblem } : {}),
    preview: (part, to, value, what, how = "log") => { previews.push({ part, to, value, how }); return true; },
    logInput: (e, event) => logged.push({ e, event }),
    report: (d) => reported.push(d),
    now: () => "7/8",
  });
  return { c, logged, previews, reported };
}
/** What `control` throws for a record, or null. */
const thrown = (c, name, record, o) => { try { c.control(name, record, o); return null; } catch (e) { return e; } };

test("judge answers what control would refuse, with the same error: a keyed instance's own range, a key no instance has, a part-local Control's seam and range", () => {
  const { c } = desk();
  for (const [name, record, like] of [
    ["level", { key: "carrier", value: 0.7 }, /level \[carrier\].*above the maximum 0\.5/],
    ["level", { key: "modulator", value: 2.5 }, /level \[modulator\].*above the maximum 2/],
    ["level", { key: "nope", value: 0.2 }, /has no instance 'nope': its keys are carrier, modulator/],
    ["voice.trim", { value: "loud" }, /does not fit the Control's seam.*'value' is "loud"/],
    ["voice.trim", {}, /'value' is missing/],
    ["voice.trim", { value: 11 }, /above the maximum 10/],
    ["nope", { value: 1 }, /the page has no Control 'nope'/],
  ]) {
    const said = c.judge(name, record), threw = thrown(desk().c, name, record);
    assert.ok(said instanceof Error, `${name} ${JSON.stringify(record)} is refused`);
    assert.match(said.message, like);
    assert.equal(said.message, threw?.message, "the judge's answer is control's own");
    assert.equal(said instanceof RunError, threw instanceof RunError);
    if (said instanceof RunError) assert.deepEqual(said.diagnostics.map((d) => d.code), ["N012"]);
  }
});

test("judge refuses a wired Control's record as the run would when it is logged: its seam, then its declared range (kit/run's checkedControl)", () => {
  const { c } = desk();
  const seam = c.judge("glass", { value: "F2" });
  assert.ok(seam instanceof RunError);
  assert.deepEqual(seam.diagnostics.map((d) => d.code), ["N012"]);
  assert.match(seam.diagnostics[0].message, /a control input at 7\/8 to page\.out\.glass: the value does not fit the Control's seam, Event<\{ value: 'BK7' \| 'SF11' \}>: 'value' is "F2"/);
  assert.match(c.judge("gain", { value: 999 }).diagnostics[0].message, /to page\.out\.gain: its value 999 is above the maximum 1/);
  assert.match(c.judge("title", { value: "123456789" }).diagnostics[0].message, /9 characters/);
  assert.match(c.judge("level", { key: 3, value: 0.1 }).message, /no instance '3'/);
});

test("judge takes what control takes, and has no effect: nothing is logged, previewed or reported", () => {
  const { c, logged, previews, reported } = desk();
  for (const [name, record] of [["level", { key: "carrier", value: 0.5 }], ["level", { key: "modulator", value: 2 }], ["glass", { value: "SF11" }], ["gain", { value: 1 }], ["title", { value: "12345678" }], ["voice.trim", { value: 10 }], ["voice.bend", { value: 3, at: 0.5 }]]) {
    assert.equal(c.judge(name, record), null, `${name} ${JSON.stringify(record)}`);
    assert.equal(c.judge(name, record, { phase: "preview" }), null);
  }
  c.judge("gain", { value: 999 });
  c.judge("voice.trim", { value: 11 });
  assert.deepEqual([logged, previews, reported], [[], [], []]);
  assert.ok(c.judge("gain", { value: 1 }, { phase: "later" }) instanceof TypeError, "a phase that is not one, as control throws it");
});

test("judge refuses a part-local Control whose target cannot be written (H011), as control throws on every change of it", () => {
  const { c, logged } = desk({ writeProblem: (part, to) => (to === "param.trim" ? { code: "H011", message: "no call of part voice's Program is at param.trim" } : null) });
  const said = c.judge("voice.trim", { value: 5 });
  assert.match(said.message, /^H011 no call of part voice's Program is at param\.trim/);
  assert.equal(said.message, thrown(c, "voice.trim", { value: 5 })?.message);
  assert.deepEqual(logged, []);
});

// The four mutations that survived the review of the check's own mirrors (a bound input's other wb-value fields, a
// default in the left-out rule, the bound field's own entry in wb-value, a quantity or a 1-D point taking a number):
// those rules are the seam's now, asked through the judge, and these pin each one end to end.
const RECORD_FIELDS = { grips: [], controls: { "voice.bend": ["value", "at", "velocity"] }, params: [] };
function checked(markup) {
  const { c } = desk();
  const judge = (type, detail) => { const e = c.judge(detail.control, detail.value, { phase: detail.phase }); return e ? [{ code: e instanceof RunError ? e.diagnostics[0].code : "N012", message: e instanceof RunError ? e.diagnostics[0].message : e.message }] : []; };
  return checkRender({ view: "voice.view.face", render: () => markup, snapshots: [{ T: 0, grips: [] }], declared: { ...RECORD_FIELDS, judge } }).map((d) => `${d.code} ${d.message}`);
}

test("a bound input's record is judged whole: a quantity and a 1-D point take a number input's number, a field with a default may be left out", () => {
  assert.deepEqual(checked(`<input type="range" min="0" max="8" wb-control="voice.bend" wb-value='{"at": 0.5}'/>`), [], "value is f64@px, a quantity: a range input's number fits; velocity has a default");
  assert.deepEqual(checked(`<input type="range" min="0" max="1" step="0.5" wb-control="voice.bend" wb-field="at" wb-value='{"value": 2}'/>`), [], "at is point1@s, a 1-D point: a number fits");
  const select = checked(`<select wb-control="voice.bend" wb-value='{"at": 0.5}'><option value="2">2</option></select>`);
  assert.equal(select.length, 1);
  assert.match(select[0], /^W009 .*<select wb-control="voice\.bend"> can send \{"at":0\.5,"value":"2"\}, which the host refuses: N012 .*'value' is "2"/);
});

test("a bound input that leaves out a field with no default is refused, and so is one whose wb-value gives another field a value that does not fit", () => {
  const left = checked(`<input type="range" min="0" max="8" wb-control="voice.bend"/>`);
  assert.equal(left.length, 1);
  assert.match(left[0], /^W009 .*which the host refuses: N012 .*'at' is missing/);
  assert.match(checked(`<input type="range" min="0" max="8" wb-control="voice.bend" wb-value='{"at": "soon"}'/>`)[0], /'at' is "soon"/, "the other field's value is the seam's to judge");
  assert.match(checked(`<input type="range" min="0" max="8" wb-control="voice.bend" wb-value='{"at": 0.5, "velocity": "hard"}'/>`)[0], /'velocity' is "hard"/, "a field with a default is still judged when it is given");
  assert.deepEqual(checked(`<input type="range" min="0" max="8" wb-control="voice.bend" wb-value='{"at": 0.5, "value": "junk"}'/>`), [], "the bound field's own entry in wb-value is replaced by the input's value before anything is sent");
});

// issue 04M7fS: two mutations of the judge survived the suite, each a way for it to pass what control throws.
test("judge with no phase judges a commit, as control with no phase is one: a wired Control's commit to an argument that no build can check", () => {
  const noBuild = (to) => (to.startsWith("arg.") ? "an argument is checked by building the part, and this page has no build" : null);
  const { c, logged } = desk({ buildProblem: noBuild });
  const said = c.judge("voice.ratio", { value: 2 });
  assert.ok(said instanceof Error, "the default is a commit, which no build can check");
  assert.match(said.message, /this page has no build/);
  assert.equal(said.message, thrown(c, "voice.ratio", { value: 2 })?.message, "as control with no phase throws");
  assert.equal(c.judge("voice.ratio", { value: 2 }, { phase: "commit" })?.message, said.message);
  assert.deepEqual(logged, [], "refused before anything is logged");
  // what must still work: its preview plays, on both sides
  assert.equal(c.judge("voice.ratio", { value: 2 }, { phase: "preview" }), null);
  assert.equal(thrown(c, "voice.ratio", { value: 2 }, { phase: "preview" }), null);
});

test("judge refuses a record with no value to write back, as control throws it: a Control with to writes its record's value", () => {
  const { c } = desk();
  for (const phase of ["commit", "preview"]) {
    const said = c.judge("voice.ratio", {}, { phase });
    assert.ok(said instanceof TypeError, phase);
    assert.match(said.message, /the Control 'voice\.ratio' writes its record's value back to arg\.voice\.osc:0, and \{\} has none/);
    assert.equal(said.message, thrown(desk().c, "voice.ratio", {}, { phase })?.message, `${phase}: the judge's answer is control's own`);
  }
  // what must still work: a record with its value
  assert.equal(c.judge("voice.ratio", { value: 2 }), null);
});
