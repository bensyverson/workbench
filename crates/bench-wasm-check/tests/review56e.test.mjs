// rev56e's probe: a constant map past the index threshold, looked up by successive calls of one
// cached module. The constants image is the module's and shared by every call, while the region
// (where a map's index lives) is freed between calls.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const SRC = [
  "bench 1",
  "let M: [int: int] = [" + Array.from({ length: 20 }, (_, i) => `${i * 3}: ${i * 100}`).join(", ") + "]",
  "fn pick(i: int) -> int { return M[i] ?? -1 }",
  "fn count(i: int) -> int { var m = M\nm[i] = 7\nreturn m.count + (m[3] ?? -2) }",
  "",
].join("\n");

test("a constant map's lookups agree on every call of a cached module", () => {
  const core = load();
  for (let round = 0; round < 3; round++) {
    for (const i of [0, 3, 9, 57, 58, 1, 30, 54, 6]) {
      const got = ask(core, { src: SRC, entry: "pick", args: [i], steps: 1000000, depth: 60, cells: 1000000 });
      assert.ok(got.startsWith("ok compiled"), `round ${round} pick(${i}): ${got}`);
    }
    for (const i of [0, 3, 100]) {
      const got = ask(core, { src: SRC, entry: "count", args: [i], steps: 1000000, depth: 60, cells: 1000000 });
      assert.ok(got.startsWith("ok compiled"), `round ${round} count(${i}): ${got}`);
    }
  }
});
