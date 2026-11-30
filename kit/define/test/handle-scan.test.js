// scanHandleTests reports S301 for any test or comparison of a handle (a member chain ending .out.X, .in.X or
// .frame.X), at its line: an object is always truthy and never equal to undefined or null, so a file's branch would
// silently take one side. Arithmetic and ordering are caught at run time by the handle's toPrimitive trap.
import { test } from "node:test";
import assert from "node:assert/strict";
import { scanHandleTests } from "../index.js";

/** @param {string} body @returns {Array<[string, number]>} */
const s301 = (body) => scanHandleTests(`\n\n${body}`, "workbench.js").map((d) => [d.code, d.loc.start.line]);

test("S301 for a param handle tested, as for a port's", () => {
  assert.deepEqual(s301("if (level.param.depth) { c.show(level); }"), [["S301", 3]]);
  assert.deepEqual(s301("const x = level.param.depth === undefined;"), [["S301", 3]]);
});

test("S301 for each form of a handle tested or compared, at its line", () => {
  const forms = [
    "if (level.out.picked) { c.show(level); }",
    "const x = level.in.burst ? 1 : 2;",
    "const x = !level.out.picked;",
    "const x = level.out.picked && 1;",
    "const x = level.out.picked || 1;",
    "const x = level.out.picked ?? 1;",
    "const x = level.out.picked !== undefined;",
    "const x = undefined === level.out.picked;",
    "const x = level.out.picked === null;",
    "const x = level.out.picked != null;",
    "const x = level.out.picked == null;",
    "const x = level.frame.cell === level.frame.px;",
    "while (level.out.picked) { break; }",
    "for (; level.out.picked; ) { break; }",
    "do { break; } while (level.out.picked);",
    "const x = typeof level.out.picked;",
    "const x = level.out?.picked ? 1 : 2;",
    'const x = level.out["picked"] ? 1 : 2;',
    "const x = !!level.out.picked;",
    "const x = parts.level.out.picked ? 1 : 2;",
  ];
  for (const f of forms) assert.deepEqual(s301(`\n${f}\n`), [["S301", 4]], f);
});

test("S301 for a handle in a switch, an in or instanceof, a sequence, or inside a compared logical or ternary", () => {
  const forms = [
    "switch (level.out.picked) { case 1: break; }",
    "switch (x) { case level.out.picked: break; }",
    "const y = level.out.picked in obj;",
    "const y = key in level.out.picked;",
    "const y = level.out.picked instanceof Object;",
    "const y = (0, level.out.picked) ? 1 : 2;",
    "if ((a, level.out.picked)) {}",
    "const y = !(a, level.out.picked);",
    "const y = (flag && level.out.picked) === 1;",
    "const y = 1 === (flag || level.out.picked);",
    "const y = (flag ? level.out.picked : other) === 1;",
    "const y = ((0, level.out.picked) && flag) === 1;",
    "if ((flag ? level.out.picked : other)) {}",
  ];
  for (const f of forms) assert.deepEqual(s301(`\n${f}\n`), [["S301", 4]], f);
  const fine = [
    "const h = (0, level.out.picked);",
    "const y = (flag && 1) === 1;",
    "switch (x) { case 1: break; }",
    "const y = key in obj;",
    "c.wire((flag ? level.out.picked : other), fx.in.burst);",
  ];
  for (const f of fine) assert.deepEqual(s301(`\n${f}\n`), [], f);
});

test("a logical's right operand is the result, not a tested value: only a logical in a test position tests it", () => {
  // `flag && level.out.picked` selects a handle at build time, which is correct (the handle is the value of the
  // expression, never tested); its left operand is always tested.
  const fine = [
    "const h = flag && level.out.picked;",
    "const h = override || level.out.picked;",
    "const h = override ?? level.out.picked;",
    "const x = 1 && level.out.picked;",
    "const h = a && (b || level.out.picked);",
    "const h = flag ? level.out.picked : level.out.other;",
    "const h = flag ? (a && level.out.picked) : null;",
  ];
  for (const f of fine) assert.deepEqual(s301(`\n${f}\n`), [], f);
  const flagged = [
    "if (1 && level.out.picked) {}",
    "if (a && (b || level.out.picked)) {}",
    "const x = (a || level.out.picked) ? 1 : 2;",
    "const x = !(a && level.out.picked);",
    "while (a ?? level.out.picked) { break; }",
    "if ((level.out.picked && a) && b) {}",
    "const x = typeof (a && level.out.picked);",
  ];
  for (const f of flagged) assert.deepEqual(s301(`\n${f}\n`), [["S301", 4]], f);
});

test("S301 is reported once, at the handle chain's own line", () => {
  assert.deepEqual(s301("\nif (\n  a &&\n  level.out.picked\n) {}\n"), [["S301", 6]]);
  assert.deepEqual(s301("\nconst x = a\n  ? 1\n  : 2;\nconst y = (\n  level.out.picked\n) ? 1 : 2;\n"), [["S301", 8]]);
  assert.deepEqual(s301("\nconst x = level.frame.cell ===\n  level.frame.px;\n"), [["S301", 4]]);
});

test("S301 carries file, line, message and tip, and a member handle is one", () => {
  const d = scanHandleTests("\n\n\nif (level.out.picked) {}\n", "w.js")[0];
  assert.deepEqual([d.code, d.severity, d.file, d.loc.start.line], ["S301", "error", "w.js", 4]);
  assert.match(d.message, /level\.out\.picked is tested or compared at build time; a handle is not a value/);
  assert.match(d.tip, /where a handle goes/);
  for (const text of ["if (r.out.send.low.ring) {}", "const x = a.out.send.feet.stomp.up === 1;", "r.in.cue.kick ? 1 : 2;"]) {
    assert.deepEqual(s301(text), [["S301", 3]], text);
  }
});

test("an ordinary file passes: handles as arguments, ordinary tests, other members named in/out", () => {
  const ok = [
    "const c = workbench('x').part(level).wire(level.out.picked, fx.in.burst).edge(level.frame.cell, fx.frame.px, 'fit');",
    "const w = true; if (w) { c.show(level); }",
    "const x = w ? level : fx;",
    "const y = a === null || b !== undefined;",
    "const z = level.out;",
    "const n = fx.in.burst.toString().length > 3;",
    "const t = [level.out.picked, fx.in.burst].length > 1;",
    "const u = other.outer.picked ? 1 : 2;",
    "const v = `${level.out}` ? 1 : 2;",
  ];
  for (const f of ok) assert.deepEqual(s301(`\n${f}\n`), [], f);
});

test("the scan's fix also says what to do when the chain is a field of the author's own", () => {
  const [d] = scanHandleTests("const f = (s) => s.view.open ? 1 : 0;", "e.js");
  assert.match(String(d.tip), /a field of your own named in, out, frame, param or view.*rename it/);
});
