// lirfix56 (ynqFqB): a budget below a top-level constant's initializer traps in the compiled
// engine as it does in bench-eval (the host runs the initializers first, then resets the counts).
// `ask` compares each run, and each count cut one short, with the tree walker's.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const SRC = "bench 1\nlet K: int = 3 * 4\nlet TWICE: int = double(K)\nfn double(x: int) -> int { return x * 2 }\nfn main() -> int { return TWICE }\n";

test("a budget below a constant's initializer traps as bench-eval does, through real wasm", () => {
  const core = load();
  for (const steps of [1000, 50]) {
    for (let round = 0; round < 2; round++) {
      const got = ask(core, { src: SRC, entry: "main", args: [], steps, depth: 50, cells: 1000 });
      assert.ok(got.startsWith("ok compiled"), `steps ${steps} round ${round}: ${got}`);
    }
  }
});
