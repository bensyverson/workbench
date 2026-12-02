// @ts-nocheck: review probe. A keyed state Control's held record for key b is lost at a rebuild when a record for key a waits in the wire's queue.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRun } from "../index.js";
import { workbench, page } from "../../workbench/index.js";
import { defineUI, list } from "../../define/index.js";
import { tiny, composedFrom } from "./helpers.js";

test("a keyed Control's other keys come back at a rebuild even when one key's record is still queued", () => {
  const t = tiny("spell", {
    state: { ratios: list("str", 100) }, inputs: false,
    ports: { in: { ratio: { seam: "Event<{ key: str, value: f64 }>" } } },
  }, {
    clock: () => ({ tick: 1 / 4 }), events: { in: { ratio: 4 } },
    init: () => ({ ratios: [] }),
    step: (s, c) => ({ ratios: [...s.ratios, ...c.inputs.ratio.map((r) => `${r.key}=${r.value}`)] }),
  });
  defineUI(t.grammar, { controls: { ratio: { kind: "number", min: 0, max: 16, value: 1, each: () => [{ key: "a" }, { key: "b" }] } } });
  const p = t.grammar("sp");
  const composed = composedFrom(workbench("spell").part(p).wire(page.out.ratio, p.in.ratio).show("state"));
  const ratio = (key, value, T) => ({ kind: "control", T, part: "page", name: "sp.ratio", value: { key, value } });
  const rebuildAt = (T, n) => ({ kind: "rebuild", T, part: "sp", record: t.grammar("sp").size(n).build(), trigger: { kind: "glue", call: "sp.size" } });
  // b=3 was applied and stepped; a=9 arrives after the step at 0.5 and still waits when the rebuild lands at 0.6
  const run = createRun(composed, { runtimes: [t.runtime], inputs: [ratio("b", 3, 0.05), ratio("a", 2, 0.06), ratio("a", 9, 0.55), rebuildAt(0.6, 3)] });
  run.runUntil(1.2);
  assert.deepEqual([...run.state("sp").ratios].sort(), ["a=9", "b=3"]);
});
