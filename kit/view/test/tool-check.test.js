// @ts-nocheck: layouts and previews are written loosely on purpose.
// The check of a tool's view, with no browser: its previews are all there is to lay out. The tool is a lesson's errors
// list, which no game has.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineTool } from "../../define/index.js";
import { checkTool } from "../index.js";

const tool = defineTool("errors", { reads: ["diagnostics"], acts: ["reveal"], views: { list: { panel: "./list.js" } } });
const quiet = defineTool("quiet", { reads: ["diagnostics"], views: { list: { panel: "./list.js" } } });
const D = { source: "composition", code: "S113", severity: "error", message: "no wire", file: "lesson.js", line: 4, text: "S113 no wire" };
const PREVIEWS = { clean: { snapshot: { diagnostics: [] } }, one: { size: [200, 100], snapshot: { diagnostics: [D] } } };
const LIST = ({ diagnostics }, ui) => ui.col({}, ...diagnostics.map((d) => ui.button(d.code, { send: { act: "reveal", with: { file: d.file, line: d.line } } })));
const check = (layout, previews = PREVIEWS, of = tool) => checkTool({ view: "errors.view.list", layout, previews, tool: of });
const codes = (found) => found.map((d) => d.code);
const one = (found, code, says) => { assert.deepEqual(codes(found), [code], JSON.stringify(found, null, 1)); assert.match(found[0].message, says); assert.ok(found[0].fix); };

test("a sound tool view has nothing to say", () => {
  assert.deepEqual(check(LIST), []);
});

test("a tool's view must have a preview: with none, or none that can be read, W011", () => {
  one(checkTool({ view: "errors.view.list", layout: LIST, previews: undefined, tool }), "W011", /no previews/);
  one(check(LIST, {}), "W011", /no previews/);
  assert.deepEqual(codes(check(LIST, { x: { size: [1], snapshot: {} } })), ["W011"]);
});

test("W011: a preview's snapshot holds the facts the tool reads, each of its shape, and no other", () => {
  one(check(LIST, { a: { snapshot: {} } }), "W011", /preview 'a'.*no 'diagnostics'/s);
  one(check(LIST, { a: { snapshot: { diagnostics: [], selection: null } } }), "W011", /'selection'.*does not read/s);
  one(check(LIST, { a: { snapshot: { diagnostics: [{ ...D, severity: "bad" }] } } }), "W011", /diagnostics\[0\].*severity/s);
});

test("the layout is handed only the declared facts, frozen", () => {
  let seen;
  check((s, ui) => { seen = s; return ui.col({}); }, { a: { snapshot: { diagnostics: [] } } });
  assert.deepEqual(Object.keys(seen), ["diagnostics"]);
  assert.ok(Object.isFrozen(seen) && Object.isFrozen(seen.diagnostics));
});

test("W001, W002, W006, W008 and G codes, for a preview", () => {
  one(check((s) => s.diagnostics[0].code, { a: { snapshot: { diagnostics: [] } } }), "W001", /for preview a/);
  assert.deepEqual(codes(check(() => "x")), ["W002"]);
  let n = 0;
  assert.deepEqual(codes(check((s, ui) => ui.text(String(n++)))), ["W006"]);
  assert.deepEqual(codes(check("nothing")), ["W008"]);
  assert.deepEqual(codes(check((s, ui) => ui.text("x", { color: "#fff" }))), ["G004"]);
});

test("W005: a control, param or edit send, since a tool has no part", () => {
  for (const send of [{ control: "c", value: {} }, { param: "p", value: 1 }, { edit: "arg.a", value: 1 }]) {
    one(check((s, ui) => ui.col({ send })), "W005", /a tool has no part/);
  }
});

test("W005: an act the tool does not declare, and one there is none of", () => {
  const button = (act) => (s, ui) => ui.button("x", { send: { act, with: { file: "a.js", line: 1 } } });
  one(check(button("reveal"), PREVIEWS, quiet), "W005", /act "reveal".*acts does not name/s);
  one(check(button("pause")), "W005", /"pause" is no action.*reveal/s);
});

test("W009: a with of the wrong shape, disabled or not for a name, and a disabled box's data is not judged", () => {
  one(check((s, ui) => ui.button("x", { send: { act: "reveal", with: { file: "a.js" } } })), "W009", /needs line/);
  assert.deepEqual(check((s, ui) => ui.button("x", { send: { act: "reveal", with: {} }, disabled: true })), []);
  assert.deepEqual(codes(check((s, ui) => ui.button("x", { send: { act: "nope", with: {} }, disabled: true }))), ["W005"]);
});

test("one problem on several previews is said once", () => {
  assert.equal(check((s, ui) => ui.col({ send: { param: "p", value: 1 } })).length, 1);
});
