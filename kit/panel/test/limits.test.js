// What no real panel comes near, and what is said of one that passes it.

import assert from "node:assert/strict";
import { test } from "node:test";
import { checkPanel } from "../../view/index.js";
import { PANEL_CODES } from "../codes.js";
import { picture } from "../picture.js";
import { report } from "../report.js";
import { inspect, solve } from "../solve.js";
import { sendsOf, ui as typed } from "../ui.js";

const ui = /** @type {any} */ (typed);
const cell = { width: 200, height: 100 };
const send = { param: "p", value: 1 };

/** `deep` boxes one inside another: cols around a button. */
const nested = (/** @type {number} */ deep) => {
  let node = ui.button("go", { send });
  for (let i = 1; i < deep; i++) node = ui.col({}, node);
  return node;
};
const boxes = (/** @type {any} */ box) => /** @type {any[]} */ ([box, ...box.children.flatMap(boxes)]);

test("200 boxes one inside another are solved whole", () => {
  const solved = solve(nested(200), cell);
  assert.deepEqual(solved.diagnostics, []);
  assert.equal(boxes(solved.root).at(-1).type, "button");
  assert.equal(sendsOf(nested(200)).length, 1);
});

/** The most boxes one inside another in a tree as `ui` made it, found without recursion. */
const depth = (/** @type {any} */ root) => {
  let most = 0;
  const todo = [[root, 1]];
  for (let next = todo.pop(); next; next = todo.pop()) {
    most = Math.max(most, next[1]);
    for (const child of next[0].children) todo.push([child, next[1] + 1]);
  }
  return most;
};

test("a tree too deep is never built: what would pass the limit is left out, with a mistake and a fix", () => {
  for (const deep of [201, 3000, 50000]) {
    const tree = nested(deep);
    assert.ok(depth(tree) <= 200, String(depth(tree)));
    assert.doesNotThrow(() => JSON.stringify(tree));
    const solved = solve(tree, cell);
    assert.deepEqual(solved.diagnostics.map((d) => d.code), ["G009"], String(deep));
    const [d] = solved.diagnostics;
    assert.match(d.message, /more than 200 boxes deep/);
    assert.match(d.fix, /200/);
    const last = boxes(solved.root).at(-1);
    assert.deepEqual([last.type, last.text, last.path], ["text", "…", d.path]);
    assert.deepEqual(sendsOf(tree), []);
    const inspected = inspect(tree, cell);
    assert.equal(report(inspected).clean, false);
    assert.deepEqual(inspected.problems, []);
  }
  assert.ok(PANEL_CODES.G009);
});

test("grids and tabs count to the limit too, and a gridRow is never what is left out", () => {
  for (const levels of [132, 133, 134, 2000]) {
    let node = ui.text("x");
    for (let i = 0; i < levels; i++) node = i % 2 ? ui.tabs({ labels: ["a"] }, node) : ui.grid({ columns: ["fill"] }, ui.gridRow({}, node));
    assert.ok(depth(node) <= 200, `${levels}: ${depth(node)}`);
    const solved = solve(node, cell);
    assert.ok(solved.diagnostics.every((d) => d.code === "G009"), JSON.stringify(solved.diagnostics));
    assert.equal(solved.diagnostics.length > 0, 1 + levels + Math.ceil(levels / 2) > 200, String(levels));
  }
});

test("a node is written once as JSON, however grids are nested, and still says which column holds what", () => {
  let node = ui.text("needle");
  for (let i = 0; i < 12; i++) node = ui.grid({ columns: ["fill"] }, ui.gridRow({}, node));
  assert.equal(JSON.stringify(node).split("needle").length - 1, 1);
  const row = (/** @type {any[]} */ ...cells) => JSON.stringify(ui.gridRow({}, ...cells));
  assert.notEqual(row(ui.text("a"), null), row(null, ui.text("a")));
  assert.notEqual(JSON.stringify(ui.col({}, ui.text("a"))), JSON.stringify(ui.col({}, ui.text("b"))));
});

test("the check of a panel hears of a tree too deep, and of nothing thrown", () => {
  const declared = { grips: [], controls: {}, params: [], judge: () => [] };
  const check = (/** @type {any} */ layout) => checkPanel({ view: "log.view.list", layout, snapshot: { T: 0 }, declared });
  const deep = (/** @type {any} */ _, /** @type {any} */ made) => {
    let node = made.text("x");
    for (let i = 0; i < 20000; i++) node = made.col({}, node);
    return node;
  };
  const grids = (/** @type {any} */ _, /** @type {any} */ made) => {
    let node = made.text("x");
    for (let i = 0; i < 40; i++) node = made.grid({ columns: ["fill"] }, made.gridRow({}, node));
    return node;
  };
  assert.deepEqual(check(deep).map((d) => d.code), ["G009"]);
  assert.deepEqual(check(grids), []);
});

test("the pictures of tabs stop at 32, and the first says which tabs have none", async () => {
  const tabbed = (/** @type {number} */ n) => inspect(ui.tabs({ labels: Array.from({ length: n }, (_, i) => `${i}`) }, ...Array.from({ length: n }, () => ui.text("a"))), { width: 20, height: 40 });
  const whole = await picture(tabbed(32));
  assert.equal(whole.length, 32);
  assert.deepEqual(whole.flatMap((p) => p.undrawn), []);
  const capped = await picture(tabbed(35));
  assert.equal(capped.length, 32);
  assert.deepEqual(capped[0].undrawn, ["tab33", "tab34", "tab35"]);
  assert.deepEqual(capped.slice(1).flatMap((p) => p.undrawn), []);
});
