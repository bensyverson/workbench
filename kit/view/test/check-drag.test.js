// @ts-nocheck: snapshots and judges are made up, which TypeScript cannot follow here.
// The render check of a drag (project/2026-11-30-view-drag-draft.md, "The check"): the names it may use (W005), the
// attributes it can read (W007), every record the markup can send asked of the host's judge (W009), a drag that can
// never send (W012), and the sample above the cap (W013). A board of cards (not a game) and a map.
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkRender, DRAG_RECORD_CAP } from "../check.js";
import { VIEW_CODES } from "../codes.js";

const RECORDS = {
  move: { fields: ["card", "column", "stage"], required: ["card", "stage"] },
  place: { fields: ["unit", "to", "stage"], required: ["unit", "to", "stage"] },
};
const declared = (judge = () => []) => ({
  grips: [], params: [], judge,
  controls: { move: RECORDS.move.fields, place: RECORDS.place.fields, gain: ["value"] },
  records: RECORDS,
});
const FRAME = { extent: { min: [0, 0], max: [100, 50] } };
function run(markup, { judge, frame = null, said } = {}) {
  const sent = [];
  const found = checkRender({ view: "p.view.v", render: () => markup, snapshots: [{ T: 0, grips: [], frame }], declared: declared((type, d) => { sent.push([type, d]); return judge ? judge(type, d) : []; }), ...(said ? { said } : {}) });
  return { found, sent, codes: found.map((d) => d.code), text: found.map((d) => d.message).join("\n") };
}
const card = (id) => `<div wb-drag="move" wb-value='{"card":${id}}' wb-phase="stage"/>`;
const column = (n) => `<div wb-over='{"column":${n}}'/>`;

test("every record a drag can send is judged: each handle, each target, each phase", () => {
  const r = run(`<div>${card(1)}${card(2)}${column(0)}${column(1)}</div>`);
  assert.deepEqual(r.codes, []);
  const records = r.sent.map(([type, d]) => `${type} ${d.control} ${d.phase} ${JSON.stringify(d.value)}`);
  assert.equal(records.length, 2 * 2 * 4, "2 handles, 2 targets, 4 phases");
  assert.ok(records.includes(`wb-control move preview {"card":2,"column":1,"stage":"outside"}`), records.join("\n"));
  assert.ok(records.includes(`wb-control move commit {"card":1,"column":0,"stage":"cancel"}`));
  assert.ok(records.includes(`wb-control move preview {"card":1,"column":0,"stage":"preview"}`));
});

test("a point drag is judged at the frame's corners and center, in the phases it can send", () => {
  const r = run(`<svg><g wb-drag="place" wb-value='{"unit":1}' wb-point="to" wb-phase="stage" wb-at="1 1"/></svg>`, { frame: FRAME });
  assert.deepEqual(r.codes, []);
  assert.deepEqual([...new Set(r.sent.map(([, d]) => JSON.stringify(d.value.to)))].sort(), ["[0,0]", "[0,50]", "[100,0]", "[100,50]", "[50,25]"]);
  assert.deepEqual([...new Set(r.sent.map(([, d]) => d.value.stage))].sort(), ["cancel", "commit", "preview"], "it needs no target, so there is no outside");
});

test("without wb-phase, one commit per record", () => {
  const r = run(`<div><div wb-drag="move" wb-value='{"card":1,"stage":"commit"}'/>${column(0)}</div>`);
  assert.deepEqual(r.sent.map(([, d]) => d.phase), ["commit"]);
});

test("W005: an unknown Control, one that is no record Control, and fields its record lacks", () => {
  assert.match(run(`<div><div wb-drag="mvoe"/></div>`).text, /wb-drag="mvoe".*Did you mean 'move'\?/s);
  assert.match(run(`<div><div wb-drag="gain"/></div>`).text, /gain.*no record Control/s);
  for (const markup of [`<div wb-drag="move" wb-value='{"crad":1}' wb-phase="stage"/>`, `<div wb-drag="move" wb-value='{"card":1}' wb-phase="stag"/>`]) {
    const r = run(`<div>${markup}</div>`);
    assert.deepEqual([...new Set(r.codes)], ["W005"], r.text);
    assert.equal(r.sent.length, 0, "what names nothing is not also judged");
  }
  assert.match(run(`<svg><g wb-drag="place" wb-value='{"unit":1}' wb-point="at" wb-phase="stage"/></svg>`, { frame: FRAME }).text, /wb-point="at"/);
  const stray = run(`<div>${card(1)}${column(0)}<div wb-over='{"colunm":1}'/></div>`);
  assert.deepEqual(stray.codes, ["W005"]);
  assert.match(stray.text, /colunm/);
  assert.deepEqual(run(`<div>${column(0)}</div>`).codes, [], "targets with nothing to drag onto them");
});

test("W007: a point in a view with no frame, and a field a target names too", () => {
  const noFrame = run(`<div><div wb-drag="place" wb-value='{"unit":1}' wb-point="to" wb-phase="stage"/></div>`);
  assert.deepEqual(noFrame.codes, ["W007"]);
  assert.match(noFrame.text, /wb-point.*no frame/);
  const twice = run(`<div>${card(1)}<div wb-over='{"card":2,"column":1}'/></div>`);
  assert.deepEqual(twice.codes, ["W007"]);
  assert.match(twice.text, /'card' is named twice.*wb-over/);
  assert.deepEqual(run(`<div><input wb-drag="move"/></div>`).codes, ["W007"]);
  assert.deepEqual(run(`<div><div wb-phase="stage"/></div>`).codes, ["W007"]);
});

test("W009: what the host refuses, one diagnostic for each input and reason, with how many records", () => {
  const judge = (_t, d) => (d.value.column === 1 ? [{ code: "N012", message: "no column 1" }] : []);
  const r = run(`<div>${card(1)}${card(2)}${column(0)}${column(1)}</div>`, { judge });
  assert.deepEqual(r.codes, ["W009"]);
  assert.match(r.found[0].message, /wb-drag="move".*"column":1.*N012 no column 1.*7 more of the 16/s);
  assert.equal(r.found[0].severity, "error");
});

test("the missing field: a drag that lacks a field with no default is W012 naming it, and a click that does is the judge's W009", () => {
  const judge = (_t, d) => ("stage" in d.value ? [] : [{ code: "N012", message: "'stage' is missing and has no default" }]);
  const r = run(`<div><div wb-control="move" wb-drag="move" wb-value='{"card":1,"column":2}'/></div>`, { judge });
  assert.deepEqual(r.codes.sort(), ["W009", "W012"]);
  assert.match(r.text, /'stage' has no default/);
  assert.match(r.text, /'stage' is missing/);
});

test("W012: a drag that needs a target in markup where no wb-over completes its record can never send", () => {
  assert.ok(VIEW_CODES.W012);
  const r = run(`<div><div wb-drag="move" wb-value='{"card":1}'/></div>`);
  assert.deepEqual(r.codes, ["W012"]);
  assert.match(r.text, /'stage'/);
  assert.match(r.found[0].fix, /wb-over|default/);
  assert.equal(r.sent.length, 0);
});

test(`above ${2000} records for one view the check judges a sample and says how many it did not (W013, a warning)`, () => {
  assert.equal(DRAG_RECORD_CAP, 2000);
  const cards = Array.from({ length: 40 }, (_, i) => card(i)).join("");
  const columns = Array.from({ length: 20 }, (_, i) => column(i)).join("");
  const r = run(`<div>${cards}${columns}</div>`);
  assert.deepEqual(r.codes, ["W013"]);
  assert.equal(r.found[0].severity, "warning");
  assert.equal(r.sent.length, 2000);
  assert.match(r.text, /3200 records.*1200/s);
  assert.ok(new Set(r.sent.map(([, d]) => d.value.card)).size === 40, "the sample is spread over the handles");
  assert.ok(new Set(r.sent.map(([, d]) => d.value.column)).size === 20, "and over the targets");
  assert.equal(new Set(r.sent.map(([, d]) => d.value.stage)).size, 4, "and over the phases");
});

test("a click and a drag on one element are each judged", () => {
  const r = run(`<div><div wb-control="move" wb-drag="move" wb-value='{"card":1}' wb-phase="stage"/>${column(0)}</div>`);
  assert.deepEqual(r.codes, []);
  assert.ok(r.sent.some(([, d]) => JSON.stringify(d.value) === '{"card":1}'), "the click's record");
  assert.ok(r.sent.some(([, d]) => d.value.stage === "preview"), "the drag's");
});

test("wb-from on a point drag passes in a frame, and is W007 without wb-point or when it is no point", () => {
  const desk = (attrs) => run(`<svg><rect wb-drag="place" wb-value='{"unit":1}' wb-phase="stage" ${attrs}/></svg>`, { frame: FRAME });
  assert.deepEqual(desk('wb-point="to" wb-from="2 3"').codes, []);
  assert.ok(desk('wb-point="to" wb-from="2"').codes.includes("W007"));
  assert.ok(run(`<div><div wb-drag="move" wb-value='{"card":1}' wb-phase="stage" wb-from="1 1"/>${column(0)}</div>`).codes.includes("W007"));
});

test("W005: a wb-over that mixes fields of two record Controls fits no drag", () => {
  const mixed = run(`<div>${card(1)}${column(0)}<div wb-over='{"column":1,"unit":2}'/></div>`);
  assert.deepEqual(mixed.codes, ["W005"]);
  assert.match(mixed.text, /'column', 'unit'.*no one record Control.*fits no drag/s);
  const each = run(`<div>${card(1)}${column(0)}<div wb-over='{"unit":2}'/><div wb-over='{"stage":"commit","to":[0,0]}'/><div wb-over='{}'/></div>`);
  assert.deepEqual(each.codes.filter((c) => c === "W005"), [], "each within one record");
});
