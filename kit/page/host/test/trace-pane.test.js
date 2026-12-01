// i3JLFj: a closed Traces pane draws nothing, as the State pane draws nothing closed; an open one draws each trace from
// the history's bounded view. And `chart` finds its extent without spreading a long series into Math.min.
import { test } from "node:test";
import assert from "node:assert/strict";
import { traceRows } from "../trace-pane.js";
import { extent } from "../views.js";

const traces = [{ path: "a.x", value: 1 }, { path: "b", value: 2 }];

test("i3JLFj. a closed Traces pane reads no series and gives no rows", () => {
  let reads = 0;
  assert.equal(traceRows(false, "cave", traces, () => { reads += 1; return []; }), null);
  assert.equal(reads, 0, "no history read for a pane nobody sees");
});

test("i3JLFj. an open pane gives each trace its value and its history, read under the part's key", () => {
  /** @type {string[]} */
  const keys = [];
  const rows = traceRows(true, "cave", traces, (k) => { keys.push(k); return [{ T: 0, y: 1 }]; });
  assert.deepEqual(keys, ["cave/a.x", "cave/b"]);
  assert.deepEqual(rows, [{ path: "a.x", value: 1, pts: [{ x: 0, y: 1 }] }, { path: "b", value: 2, pts: [{ x: 0, y: 1 }] }]);
});

test("i3JLFj. extent of a series too long to spread into Math.min is its true extent", () => {
  const n = 1_000_000;
  const pts = Array.from({ length: n }, (_, i) => ({ x: i, y: i === 500_000 ? 9 : 1 }));
  assert.throws(() => Math.min(...pts.map((p) => p.x)), RangeError, "the spread this replaces does throw at this length");
  assert.deepEqual(extent(pts), { x0: 0, x1: n - 1, y0: 0, y1: 9 });
  assert.deepEqual(extent([{ x: 2, y: -3 }, { x: 1, y: 4 }]), { x0: 1, x1: 2, y0: -3, y1: 4 });
});
