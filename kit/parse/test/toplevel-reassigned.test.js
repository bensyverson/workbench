// Which top-level function declarations a module's own code may rebind (leaf MUg1QY): a function whose binding can
// change has a text that vouches for nothing, and nothing but the module's own code can change it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { reassignedFunctions, topLevelRefs } from "../toplevel.js";

const HEAD = "function f() {}\nfunction g() {}\n";

for (const [name, code, expected] of /** @type {Array<[string, string, string[]]>} */ ([
  ["nothing assigns", "f(); const h = f; g.x = 1; f.count++;", []],
  ["an assignment", "f = () => 2;", ["f"]],
  ["a compound and a logical assignment", "f += 1; g ||= 2;", ["f", "g"]],
  ["an update", "f++; --g;", ["f", "g"]],
  ["destructuring", "[f] = [1]; ({ a: g = 2 } = {});", ["f", "g"]],
  ["rest and shorthand", "[...f] = []; ({ g } = {});", ["f", "g"]],
  ["a for-of and a for-in target", "for (f of []) ; for (g in {}) ;", ["f", "g"]],
  ["inside a function, a block and a class", "function h() { f = 1; } { class C { m() { g = 2; } } }", ["f", "g"]],
  ["a local of the same name", "function h(f) { f = 1; let g; g = 2; } { let f; f++; }", []],
  ["a var of the same name", "const h = () => { f = 1; var f; };", []],
  ["a function expression's own name", "const h = function f() { f = 1; };", []],
  ["a loop and a catch variable", "for (let f = 0; f < 1; f++) ; try {} catch (g) { g = 1; }", []],
  ["a parameter default does not see the body's var", "function h(a = (f = 1)) { var f; }", ["f"]],
  ["direct eval reaches every binding", "const h = (s) => { eval(s); };", ["f", "g"]],
  ["a property named eval does not", "const o = {}; o.eval(\"f = 1\");", []],
])) {
  test(`reassignedFunctions: ${name}`, () => {
    assert.deepEqual(reassignedFunctions(`${HEAD}${code}\n`), expected);
  });
}

test("topLevelRefs: a parameter default's read is not hidden by the body's declarations", () => {
  assert.deepEqual(topLevelRefs("(a = k) => { const k = 1; return a; }", ["k"]), ["k"]);
});

test("reassignedFunctions: a var in a class's static block is that block's own", { skip: "ENVk6v: freenames does not scope a static block's var" }, () => {
  assert.deepEqual(reassignedFunctions(`${HEAD}class C { static { var f; f = 1; } }\n`), []);
});
