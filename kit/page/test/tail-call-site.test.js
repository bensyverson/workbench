// @ts-nocheck: builder chains and records are generated, which TypeScript cannot follow here.
// WebKit (JavaScriptCore) runs ES proper tail calls: a module is strict, so the last call of an arrow's chain,
// `($) => g("s").k(1).k(2)`, replaces the arrow's frame, and the stack the builder reads at `.k(2)` holds no frame of
// the Program at all. callSite then took the next frame outside kit/define, the Program function's caller (kit/page's
// preset.js:50:39 on the host page), so siteOf placed the last call there and write-back refused its Grip (leaf
// 4x0Ogz). V8 has no tail calls, so these tests drop that frame themselves through Error.prepareStackTrace and print
// the stack the way JavaScriptCore does (`name@url:line:column`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { writeBack, targetProblem } from "../index.js";
import { run, siteOf } from "../../define/index.js";
import { HERE } from "../fixtures/synth-program.js";
import { textFile } from "./text-file.js";

const HEAD = `import { g } from "${HERE}";\n`;

/**
 * Builds a Program text with the frames at `drop` (line and 1-based column of the tail call in the text) elided,
 * as JavaScriptCore elides a frame that made a call in tail position. `columns` is whose column a frame of the text
 * carries: V8's, or JavaScriptCore's.
 * @param {string} body @param {Array<[number, number]>} drop @param {"v8" | "jsc"} [columns]
 */
async function builtWithTailCalls(body, drop, columns = "v8") {
  const text = HEAD + body;
  const url = `data:text/javascript;base64,${Buffer.from(text).toString("base64")}`;
  const fn = (await import(url)).default;
  const lines = text.split("\n");
  // JavaScriptCore puts a call at its `(` (measured in the jsc shell, 2026-11-29), V8 at the callee name's start
  const column = (f) => (columns === "jsc" && f.getFileName() === url ? lines[f.getLineNumber() - 1].indexOf("(", f.getColumnNumber() - 1) + 1 : f.getColumnNumber());
  const before = Error.prepareStackTrace;
  Error.prepareStackTrace = (err, frames) => [String(err), ...frames
    .filter((f) => !(f.getFileName() === url && drop.some(([l, c]) => f.getLineNumber() === l && f.getColumnNumber() === c)))
    .map((f) => `${f.getFunctionName() ?? ""}@${f.getFileName()}:${f.getLineNumber()}:${column(f)}`)].join("\n");
  try {
    const r = run(fn);
    assert.deepEqual(r.diagnostics.filter((d) => d.severity === "error"), []);
    return { text, url, record: r.record };
  } finally {
    Error.prepareStackTrace = before;
  }
}

/**
 * The 1-based line and column V8 gives a call at the needle's `nth` occurrence: the method name of `.<method>(`, or a
 * plain callee's first character. @param {string} text @param {string} needle
 */
function at(text, needle, nth = 0) {
  let i = -1;
  for (let k = 0; k <= nth; k++) i = text.indexOf(needle, i + 1);
  const skip = needle.startsWith(".") ? 1 : 0;
  const before = text.slice(0, i);
  return /** @type {[number, number]} */ ([before.split("\n").length, i + skip - before.lastIndexOf("\n")]);
}

test("4x0Ogz: the last call of a chain made in tail position is placed in the Program's text, and its argument writes back", async () => {
  const body = `export default ($) => g("s")\n  .k(1)\n  .k(2);\n`;
  const text = HEAD + body;
  const b = await builtWithTailCalls(body, [at(text, ".k(", 1)]);
  const site = siteOf(b.record, "arg.s.k#1:0");
  assert.equal(site.file, b.url, "the tail call is in the Program's file, not its caller's");
  assert.equal(site.calls, 1, "one call at its place: the call before it is another place");
  assert.equal(siteOf(b.record, "arg.s.k#0:0").calls, 1);
  assert.equal(targetProblem(b.text, b.record, "arg.s.k#1:0", textFile(b.text)), null);
  const r = writeBack(b.text, b.record, "arg.s.k#1:0", 5, textFile(b.text));
  assert.equal(r.ok, true, r.message);
  assert.equal(r.text, text.replace(".k(2)", ".k(5)"));
  const first = writeBack(b.text, b.record, "arg.s.k#0:0", 4, textFile(b.text));
  assert.equal(first.ok, true, first.message);
  assert.equal(first.text, text.replace(".k(1)", ".k(4)"), "the call before the tail call still writes at its own place");
});

test("4x0Ogz: a tail call on one line with the call before it, and in a helper's chain, writes back", async () => {
  const body = `const two = (b) => b.k(3).k(4);\nexport default ($) => two(g("s").k(1).k(2));\n`;
  const text = HEAD + body;
  // the helper's `.k(4)` and the Program's `two(…)` are both tail calls
  const b = await builtWithTailCalls(body, [at(text, ".k(", 1), at(text, "two(", 1)]);
  assert.equal(writeBack(b.text, b.record, "arg.s.k#1:0", 9, textFile(b.text)).text, text.replace(".k(2)", ".k(9)"));
  const r = writeBack(b.text, b.record, "arg.s.k#3:0", 7, textFile(b.text));
  assert.equal(r.ok, true, r.message);
  assert.equal(r.text, text.replace(".k(4)", ".k(7)"));
});

test("4x0Ogz: a tail call that is not chained on the call before it is refused, not written somewhere else", async () => {
  const body = `export default ($) => { const b = g("s").k(1); return b.k(2); };\n`;
  const text = HEAD + body;
  const b = await builtWithTailCalls(body, [at(text, ".k(", 1)]);
  const r = writeBack(b.text, b.record, "arg.s.k#1:0", 5, textFile(b.text));
  assert.equal(r.ok, false);
  assert.match(r.code, /^H01[12]$/);
  assert.equal(writeBack(b.text, b.record, "arg.s.k#0:0", 4, textFile(b.text)).text, text.replace(".k(1)", ".k(4)"), "the call before it still writes");
});

for (const columns of /** @type {const} */ (["v8", "jsc"])) {
  test(`bZ1loy: a Program's only slot call, a tail call on the root's opening, writes back (${columns} columns)`, async () => {
    // the call before it is the Grammar's builder, a plain call and no method: write-back found no call there (H012)
    const body = `export default ($) => g("s").k(2);\n`;
    const text = HEAD + body;
    const b = await builtWithTailCalls(body, [at(text, ".k(")], columns);
    assert.equal(targetProblem(b.text, b.record, "arg.s.k#0:0", textFile(b.text)), null);
    const r = writeBack(b.text, b.record, "arg.s.k#0:0", 5, textFile(b.text));
    assert.equal(r.ok, true, r.message);
    assert.equal(r.text, text.replace(".k(2)", ".k(5)"));
  });

  test(`bZ1loy: a tail call after a plain call that it is not chained on is refused (${columns} columns)`, async () => {
    const body = `export default ($) => { const b = g("s"); return b.k(2); };\n`;
    const text = HEAD + body;
    const b = await builtWithTailCalls(body, [at(text, ".k(")], columns);
    const r = writeBack(b.text, b.record, "arg.s.k#0:0", 5, textFile(b.text));
    assert.equal(r.ok, false);
    assert.equal(r.code, "H012");
  });

  test(`bZ1loy: a chain's tail call writes back with the engine's own columns (${columns} columns)`, async () => {
    const body = `export default ($) => g("s").k(1).k(1)\n  .k(1);\n`;
    const text = HEAD + body;
    const b = await builtWithTailCalls(body, [at(text, ".k(", 2)], columns);
    assert.equal(writeBack(b.text, b.record, "arg.s.k#2:0", 5, textFile(b.text)).text, text.replace("  .k(1)", "  .k(5)"));
    assert.equal(writeBack(b.text, b.record, "arg.s.k#1:0", 5, textFile(b.text)).text, text.replace(".k(1).k(1)", ".k(1).k(5)"));
    assert.equal(writeBack(b.text, b.record, "arg.s.k#0:0", 5, textFile(b.text)).text, text.replace(".k(1).k(1)", ".k(5).k(1)"));
  });
}
