// @ts-nocheck: panels and the judge here are stand-ins written loosely on purpose.
// The check of a panel view with no host: layouts of a stock table, a mixer and a diagnostics list (none a game),
// judged by a stand-in judge. The real host's judge is held in kit/page/host/test/panel-view.test.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { checkPanel, checkPreviews, readPreviews, VIEW_CODES } from "../index.js";

const VIEW = "stock.view.list";
/** @param {Record<string, any>} [more] */
const declared = (more = {}) => ({ grips: [], controls: { order: ["sku", "count"], level: ["key", "value"] }, params: ["reorder"], judge: () => [], ...more });
/** @param {any} layout @param {Record<string, any>} [more] */
const check = (layout, more = {}) => checkPanel({ view: VIEW, layout, snapshot: { T: 0, state: { items: [{ sku: "a" }, { sku: "b" }] } }, declared: declared(more) });
const codes = (/** @type {any[]} */ found) => found.map((d) => d.code);
const one = (/** @type {any[]} */ found) => { assert.equal(found.length, 1, JSON.stringify(found, null, 1)); assert.ok(found[0].fix, "each says how to fix it"); return found[0]; };

test("a sound panel has nothing to say, and the judge is asked the events a view element sends", () => {
  /** @type {any[]} */
  const asked = [];
  const layout = (s, ui) => ui.col({}, ...s.state.items.map((i) => ui.button(i.sku, { key: i.sku, send: { control: "order", value: { sku: i.sku, count: 1 } } })),
    ui.button("less", { send: { param: "reorder", value: 3 } }), ui.row({ send: { edit: "arg.stock.item#0.count", value: 4 } }, ui.text("edit")));
  assert.deepEqual(check(layout, { judge: (type, detail) => { asked.push([type, detail]); return []; } }), []);
  assert.deepEqual(asked, [
    ["wb-control", { control: "order", value: { sku: "a", count: 1 }, phase: "commit", time: 0 }],
    ["wb-control", { control: "order", value: { sku: "b", count: 1 }, phase: "commit", time: 0 }],
    ["wb-param", { param: "reorder", value: 3, phase: "commit" }],
    ["wb-edit", { to: "arg.stock.item#0.count", value: 4, phase: "commit" }],
  ]);
});

test("W001, W002, W006: a layout that throws, returns no node, or is not pure", () => {
  const thrown = one(check((s) => s.state.nothing.length));
  assert.equal(thrown.code, "W001");
  assert.match(thrown.message, /stock\.view\.list's layout threw at T = 0/);
  assert.equal(one(check(() => "<p/>")).code, "W002");
  assert.equal(one(check(() => undefined)).code, "W002");
  assert.equal(one(check(async (s, ui) => ui.col({}))).code, "W002");
  let n = 0;
  assert.equal(one(check((s, ui) => ui.text(String(n++)))).code, "W006");
  assert.equal(one(check("nothing")).code, "W008");
});

test("W001: a layout cannot change its snapshot", () => {
  const found = checkPanel({ view: VIEW, layout: (s, ui) => { s.state.items.push(1); return ui.col({}); }, snapshot: Object.freeze({ T: 0, state: Object.freeze({ items: Object.freeze([]) }) }), declared: declared() });
  assert.equal(one(found).code, "W001");
});

test("kit/panel's G diagnostics are listed with their code and fix, one for a fault repeated across rows", () => {
  const found = check((s, ui) => ui.col({}, ...s.state.items.map((i) => ui.text(i.sku, { key: i.sku, color: "#ff0000" }))));
  const d = one(found);
  assert.equal(d.code, "G004");
  assert.match(d.message, /stock\.view\.list.*col\/text\[0\]/);
  assert.equal(d.severity, "error");
});

// since tools were built an act is a send's fourth shape, so it is no longer a G mistake: a part's view may not use it
test("W005: a part's view may not act, since act is a tool's send, and the judge is not asked", () => {
  let asked = 0;
  const found = check((s, ui) => ui.button("open", { send: { act: "reveal", with: {} } }), { judge: () => { asked++; return []; } });
  assert.deepEqual(codes(found), ["W005"]);
  assert.match(found[0].message, /act "reveal".*tool/s);
  assert.equal(asked, 0);
});

test("W005: a send naming what the part does not declare", () => {
  const cases = [
    [{ control: "ordr", value: { sku: "a" } }, /'ordr' names no Control.*Did you mean 'order'/],
    [{ control: "order", value: { skuu: "a" } }, /field 'skuu'.*Control order/],
    [{ param: "reordr", value: 1 }, /names no param.*Did you mean 'reorder'/],
    [{ edit: "param.reordr", value: 1 }, /names no param/],
  ];
  for (const [send, message] of cases) {
    const d = one(check((s, ui) => ui.col({}, ui.button("x", { send }), ui.button("y", { send, disabled: true }))));
    assert.equal(d.code, "W005");
    assert.match(d.message, message);
  }
  assert.equal(one(check((s, ui) => ui.slider({ min: 0, max: 1, value: 0, send: { control: "level", field: "vale", value: { key: "a" } } }))).code, "W005");
});

test("W009: what the judge refuses is said once for a target, with the host's code and message; a disabled box sends nothing", () => {
  const judge = (type, detail) => (detail.value.count > 5 ? [{ code: "N012", message: "count is above 5" }] : []);
  const layout = (s, ui) => ui.col({}, ...s.state.items.map((i) => ui.button(i.sku, { key: i.sku, send: { control: "order", value: { sku: i.sku, count: 9 } } })));
  const d = one(check(layout, { judge }));
  assert.equal(d.code, "W009");
  assert.match(d.message, /col\/button\[0\].*N012 count is above 5/);
  assert.deepEqual(check((s, ui) => ui.button("x", { disabled: true, send: { control: "order", value: { count: 9 } } }), { judge }), []);
});

test("W009: a slider is held to its target's range as a bound range input is: every step it can be dragged to", () => {
  /** @type {any[]} */
  const asked = [];
  const judge = (type, detail) => { asked.push([detail.value, detail.phase]); return detail.value.value > 1 ? [{ code: "N012", message: "above 1" }] : []; };
  const slider = (props) => (s, ui) => ui.slider({ value: 0, send: { control: "level", value: { key: "kick" } }, ...props });
  assert.deepEqual(check(slider({ min: 0, max: 1, step: 0.5 }), { judge }), []);
  assert.deepEqual(asked.filter(([, p]) => p === "commit").map(([v]) => v), [{ key: "kick", value: 0 }, { key: "kick", value: 0.5 }, { key: "kick", value: 1 }]);
  assert.ok(asked.some(([, p]) => p === "preview"), "a drag previews");
  const d = one(check(slider({ min: 0, max: 2, step: 1 }), { judge }));
  assert.equal(d.code, "W009");
  assert.match(d.message, /slider.*"value":2.*N012 above 1/);
  assert.match(d.fix, /min.*max/);
});

test("W009: a slider with no step can be dragged to any number in its range, so a target of whole numbers refuses it", () => {
  const judge = (type, detail) => (Number.isInteger(detail.value) ? [] : [{ code: "N008", message: "not a whole number" }]);
  const layout = (step) => (s, ui) => ui.slider({ min: 0, max: 8, value: 0, ...(step ? { step } : {}), send: { param: "reorder" } });
  assert.deepEqual(check(layout(1), { judge }), []);
  const d = one(check(layout(), { judge }));
  assert.equal(d.code, "W009");
  assert.match(d.fix, /step/);
});

test("the check throws without a judge: a send nobody judged must not read as one that passed", () => {
  assert.throws(() => checkPanel({ view: VIEW, layout: () => null, snapshot: {}, declared: { grips: [], controls: {}, params: [] } }), /judge/);
});

test("a caller that keeps `said` hears a problem on every snapshot once", () => {
  const said = new Set();
  const o = { view: VIEW, layout: () => 1, declared: declared(), said };
  assert.equal(checkPanel({ ...o, snapshot: { T: 0 } }).length, 1);
  assert.equal(checkPanel({ ...o, snapshot: { T: 1 } }).length, 0);
});

test("readPreviews: the states a panel names, each with its sample data and its size if it gives one", () => {
  const read = readPreviews(VIEW, { empty: { snapshot: { state: { items: [] } } }, "two-items": { size: [200, 100], snapshot: { state: { items: [1, 2] } } } });
  assert.deepEqual(read.diagnostics, []);
  assert.deepEqual(read.states.map((s) => [s.name, s.size]), [["empty", null], ["two-items", { width: 200, height: 100 }]]);
  assert.ok(Object.isFrozen(read.states[1].snapshot.state.items), "sample data is frozen, as a run's snapshot is");
  for (const none of [undefined, {}]) assert.deepEqual(readPreviews(VIEW, none), { states: [], diagnostics: [] });
});

test("W011: previews that cannot be read, each with what to write", () => {
  const bad = [
    [[1], /not an object/],
    [{ a: 1 }, /'a'.*not an object/],
    [{ a: {} }, /'a'.*no snapshot/],
    [{ a: { snapshot: 3 } }, /'a'.*snapshot/],
    [{ a: { snapshot: {}, size: [0, 10] } }, /'a'.*size/],
    [{ a: { snapshot: {}, size: "360x240" } }, /'a'.*size/],
    [{ a: { snapshot: {}, siz: [1, 1] } }, /'a'.*siz/],
    [{ "a b": { snapshot: {} } }, /'a b'.*name/],
    [{ a: { snapshot: { f: () => 1 } } }, /'a'.*data/],
  ];
  for (const [previews, message] of bad) {
    const { states, diagnostics } = readPreviews(VIEW, previews);
    const d = one(diagnostics);
    assert.equal(d.code, "W011");
    assert.match(d.message, message);
    assert.deepEqual(states, [], "a state that cannot be read is not previewed");
  }
  assert.ok(VIEW_CODES.W011);
});

test("checkPreviews lays each state out: throws, G codes and names, and asks no judge about sample data", () => {
  let asked = 0;
  const layout = ({ state }, ui) => (state.items.length
    ? ui.col({}, ui.button("x", { send: { control: "order", value: { count: 999 } } }))
    : ui.col({}, ui.button("add", { send: { control: "ordr", value: {} } })));
  const found = checkPreviews({ view: VIEW, layout, previews: { full: { snapshot: { state: { items: [1] } } }, empty: { snapshot: { state: { items: [] } } }, broken: { snapshot: {} } }, declared: declared({ judge: () => { asked++; return []; } }) });
  assert.deepEqual(codes(found).sort(), ["W001", "W005"]);
  assert.match(found.find((d) => d.code === "W001").message, /preview broken/);
  assert.match(found.find((d) => d.code === "W005").message, /preview empty/);
  assert.equal(asked, 0);
});

test("W001, W011: a thrown value with no text form, and previews that throw when read, are said and do not throw", () => {
  assert.equal(one(check(() => { throw Object.create(null); })).code, "W001");
  const { states, diagnostics } = readPreviews(VIEW, { get a() { throw new Error("no sample"); } });
  assert.deepEqual(states, []);
  assert.equal(one(diagnostics).code, "W011");
  assert.match(diagnostics[0].message, /no sample/);
});

test("W006: a layout that throws only when called again is not pure", () => {
  let n = 0;
  assert.equal(one(check((s, ui) => { if (n++) throw new Error("again"); return ui.col({}); })).code, "W006");
});

test("W005: a disabled box's names are checked though it sends nothing", () => {
  assert.equal(one(check((s, ui) => ui.button("x", { disabled: true, send: { param: "reordr", value: 1 } }))).code, "W005");
});

test("the judge is not asked about a send already refused: a name the part lacks, or a box with a mistake", () => {
  let asked = 0;
  const judge = () => { asked++; return [{ code: "N012", message: "refused" }]; };
  assert.deepEqual(codes(check((s, ui) => ui.button("x", { send: { param: "reordr", value: 1 } }), { judge })), ["W005"]);
  assert.deepEqual(codes(check((s, ui) => ui.slider({ min: 0, max: 1, value: 2, send: { param: "reorder" } }), { judge })), ["G003"]);
  assert.equal(asked, 0);
});

test("a slider that names its field sets that field of the record", () => {
  /** @type {any[]} */
  const asked = [];
  const judge = (type, detail) => { asked.push(detail.value); return []; };
  assert.deepEqual(check((s, ui) => ui.slider({ min: 0, max: 1, step: 1, value: 0, send: { control: "level", field: "key", value: { value: 5 } } }), { judge }), []);
  assert.deepEqual(asked.at(-1), { value: 5, key: 1 });
});
