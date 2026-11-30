// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// What a review of kit/workbench found: where it said less than it should, and what passed for a workbench that
// is none.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineGrammar, name } from "../../define/index.js";
import { bell, board, sender } from "../../define/fixtures/families.js";
import { page, isWorkbench, composedOf } from "../index.js";
import { check, codes, errors, here, one, tiny, out, workbench } from "./helpers.js";

const A = tiny("prod", { out: { o: out("f64") } });

test("a .leave of a member whose input is no part is its B003 alone: the member is not also uncovered", () => {
  const low = bell()("low"), feet = board()("feet").pedal("up", { travel: 1 });
  const r = sender()("r").instrument(low).instrument(feet).route("one", low.in.ring).route("two", feet.in.stomp.up);
  const ds = workbench("w").part(r).part(low).wire(r.out.send.low.ring, low.in.ring).leave(r.out.send.feet.stomp.up).show(r).check();
  assert.deepEqual(codes(ds), ["B003"]);
});

test("a workbench is no part of a workbench: nesting is not built", () => {
  const x = A("x"), a = A("a");
  const inner = workbench("inner").part(x).show(x);
  const line = here(); const w = workbench("t").part(inner).part(a).show(a);
  one(errors(check(w)), "S102", line, /'inner'/, /workbench/);
  assert.throws(() => w.build(), /S102/);
});

test("another Grammar over the workbench's Dialect makes no workbench", () => {
  const forged = defineGrammar(workbench.dialect, { root: "workbench", constructs: { workbench: { opens: [name()], slots: {} } } });
  const record = forged("t").build();
  assert.equal(isWorkbench(record), false);
  assert.throws(() => composedOf(record), /workbench\(…\) Program/);
});

// Not fixed (uuskMX A): `page.out.<control>` is plain data, not a handle, so no read of it as a value is seen and
// no S301 is said. Whether the page word should record its reads is an open design choice.
test.skip("a page Control read as a value in the file's code is S301", () => {
  const G = tiny("knob", { in: {} });
  const text = `${page.out.volume}`;
  const a = G("a");
  const ds = workbench("t").part(a).show(a).check();
  assert.ok(text);
  assert.deepEqual(codes(ds), ["S301"]);
});

// Not fixed (uuskMX B): the other sides of `page` are undefined, so reading a name of one throws a TypeError, with no code.
test.skip("a side the page does not have is refused with a code, not a TypeError", () => {
  assert.doesNotThrow(() => page.in.volume);
});
