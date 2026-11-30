// defineTool: a package that is a tool declares what it reads and what it does
// (project/2026-11-30-tool-package-draft.md). Neither workbench served here is a game: a survey's diagnostics list and
// a lesson's errors list.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineTool, isTool, DefinitionError, UI_VIEW_CODES } from "../index.js";
import { factProblem, actionProblem, TOOL_FACTS, TOOL_ACTIONS } from "../tool-contract.js";

const VIEWS = { list: { panel: "./list.js", label: "Problems" } };
const refusal = (/** @type {() => unknown} */ make) => {
  try { make(); } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return /** @type {any} */ (e).diagnostics;
  }
  return assert.fail("accepted");
};

test("a tool holds its name, what it reads, what it does and its views, frozen", () => {
  const tool = defineTool("notes", { reads: ["diagnostics"], acts: ["reveal"], views: VIEWS });
  assert.ok(isTool(tool));
  assert.equal(isTool({ ...tool }), false, "a look-alike is no tool");
  assert.equal(tool.name, "notes");
  assert.deepEqual([tool.reads, tool.acts], [["diagnostics"], ["reveal"]]);
  assert.deepEqual(tool.views, VIEWS);
  assert.ok(Object.isFrozen(tool) && Object.isFrozen(tool.views) && Object.isFrozen(tool.views.list) && Object.isFrozen(tool.reads));
});

test("reads and acts may be left out: a tool may only show, or only act", () => {
  const tool = defineTool("plain", { views: { v: { panel: "./v.js" } } });
  assert.deepEqual([tool.reads, tool.acts], [[], []]);
});

test("tool.view.<view> is what a workbench places: plain data naming the tool and the view", () => {
  const tool = defineTool("notes", { views: VIEWS });
  assert.deepEqual(tool.view.list, { tool: "notes", view: "list", panel: "./list.js", label: "Problems" });
  assert.deepEqual(tool.view.nope, { tool: "notes", view: "nope", has: ["list"] }, "the workbench's check says the name is no view");
  assert.equal(Object.getPrototypeOf(tool.view.list), Object.prototype);
});

test("U024 for a name, a key, a fact, an action or a view that is not allowed", () => {
  const bad = /** @type {Array<[string, any, RegExp]>} */ ([
    ["Notes", { views: VIEWS }, /name/],
    ["page", { views: VIEWS }, /page/],
    ["t", null, /declaration/],
    ["t", { views: VIEWS, extra: 1 }, /extra/],
    ["t", { reads: ["selection"], views: VIEWS }, /selection.*diagnostics/s],
    ["t", { reads: "diagnostics", views: VIEWS }, /reads/],
    ["t", { acts: ["pause"], views: VIEWS }, /pause.*reveal/s],
    ["t", { reads: ["diagnostics"] }, /views/],
    ["t", { views: {} }, /views/],
    ["t", { views: { "two words": { panel: "./a.js" } } }, /identifier/],
    ["t", { views: { diagnostics: { panel: "./a.js" } } }, /generated/],
    ["t", { views: { a: { render: "./a.js" } } }, /panel/],
    ["t", { views: { a: { panel: "a.js" } } }, /panel/],
    ["t", { views: { a: { panel: "./a.js", frame: "px" } } }, /frame/],
    ["t", { views: { a: { panel: "./a.js", label: 3 } } }, /label/],
  ]);
  for (const [name, decl, says] of bad) {
    const ds = refusal(() => defineTool(name, decl));
    assert.deepEqual([...new Set(ds.map((/** @type {any} */ d) => d.code))], ["U024"], `${name} ${JSON.stringify(decl)}`);
    assert.match(ds.map((/** @type {any} */ d) => d.message).join("\n"), says);
    assert.ok(ds.every((/** @type {any} */ d) => d.tip));
  }
  assert.ok(Object.hasOwn(UI_VIEW_CODES, "U024"));
});

test("the facts and actions are a closed set, each with a shape the kit checks", () => {
  assert.deepEqual(Object.keys(TOOL_FACTS), ["diagnostics"]);
  assert.deepEqual(Object.keys(TOOL_ACTIONS), ["reveal"]);
  const d = { source: "composition", code: "S113", severity: "error", message: "m", text: "S113 m" };
  assert.equal(factProblem("diagnostics", []), null);
  assert.equal(factProblem("diagnostics", [d, { ...d, severity: "warning", fix: "f", file: "a.js", line: 3 }]), null);
  for (const [value, says] of /** @type {Array<[unknown, RegExp]>} */ ([
    [{}, /a list/],
    [[1], /\[0\]/],
    [[{ ...d, text: undefined }], /text/],
    [[{ ...d, severity: "info" }], /severity/],
    [[{ ...d, line: 0 }], /line/],
    [[{ ...d, file: 3 }], /file/],
    [[{ ...d, part: "p" }], /part/],
  ])) assert.match(String(factProblem("diagnostics", value)), says);

  assert.equal(actionProblem("reveal", { file: "workbench.js", line: 1 }), null);
  for (const value of [undefined, 3, {}, { file: "a.js" }, { line: 2 }, { file: "", line: 2 }, { file: "a.js", line: 0 }, { file: "a.js", line: 1.5 }, { file: "a.js", line: "2" }, { file: "a.js", line: 2, column: 1 }]) {
    assert.match(String(actionProblem("reveal", value)), /\S/, JSON.stringify(value));
  }
});
