// `withScope` moves nothing of the author's text (leaf MUg1QY): it only appends, so every line and column of the file
// is where the author wrote it, which write-back and diagnostics rest on. What a function declaration's text vouches
// for is read from the module's text instead of captured at run time.
import { test } from "node:test";
import assert from "node:assert/strict";
import { withScope, moduleScope, SCOPE_EXPORT } from "../index.js";

/** @param {string} src */
const load = (src) => import(`data:text/javascript,${encodeURIComponent(src)}`);

for (const [name, text] of /** @type {Array<[string, string]>} */ ([
  ["code and a function on line 1", "const a = 1; function f() { return a; }\n"],
  ["a call of a function before its declaration, while the module is evaluating", "const a = f(); function f() { return 1; }\n"],
  ["a trailing line comment and no final newline", "function f() { return 1; }\nconst a = f(); // done"],
  ["a last statement that a following line could continue", "function f() { return 1; }\nconst a = f\n"],
  ["a hashbang", "#!/usr/bin/env node\nfunction f() { return 1; }\nconst a = f();\n"],
])) {
  test(`withScope only appends: ${name}`, async () => {
    const out = withScope(text);
    assert.equal(out.slice(0, text.length), text);
    const mod = await load(out);
    const s = mod[SCOPE_EXPORT]();
    assert.equal(typeof s.f, "function");
    assert.ok("a" in s);
    assert.ok(Object.hasOwn(moduleScope(text, mod).sources ?? {}, "f"), "an untouched declaration vouches");
  });
}

test("a function the module's own code may rebind does not vouch, whenever the rebinding runs", async () => {
  const text = "function f() { return 1; }\nfunction g() { return 2; }\nfunction h() { return 3; }\nconst swap = () => { g = () => 4; };\nswap();\n";
  const options = moduleScope(text, await load(withScope(text)));
  assert.deepEqual(Object.keys(options.sources ?? {}).sort(), ["f", "h", "swap"]);
});
