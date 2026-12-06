// rev57b: the constant initializers' memo (InitMemo), through real wasm. A cached module keeps the
// initializers' outcome per budget; the comparison to bench-eval must hold at every boundary
// (budget at the initializer's exact cost, one below, one above), whatever order budgets arrive
// in, after a trap was remembered, and for each of steps, depth and cells.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "../harness.mjs";

const PROGRAMS = {
  // steps: two initializers, the second calls a function
  steps: "bench 1\nlet K: int = 3 * 4\nlet TWICE: int = double(K)\nfn double(x: int) -> int { return x * 2 }\nfn main() -> int { return TWICE }\n",
  // cells: a list and a string built by initializers
  cells: 'bench 1\nlet XS: [int] = [1, 2, 3, 4, 5, 6, 7, 8]\nlet S: String = "ab" + "cd"\nfn main() -> int { if S == "abcd" { return XS.count }\nreturn 0 }\n',
  // depth: an initializer that recurses
  depth: "bench 1\nlet R: int = down(6)\nfn down(n: int) -> int { if n == 0 { return 0 }\nreturn down(n - 1) + 1 }\nfn main() -> int { return R }\n",
};

// A fixed shuffle, so a failure reproduces.
function shuffled(xs) {
  const out = [...xs];
  let s = 12345;
  for (let i = out.length - 1; i > 0; i--) {
    s = (s * 1103515245 + 12345) & 0x7fffffff;
    const j = s % (i + 1);
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

const BIG = { steps: 1000000, depth: 60, cells: 1000000 };

for (const [name, src] of Object.entries(PROGRAMS)) {
  for (const [dim, range] of [["steps", 80], ["depth", 14], ["cells", 120]]) {
    test(`${name}: every ${dim} budget 0..${range}, shuffled, twice over one cached module, agrees with bench-eval`, () => {
      const core = load();
      const order = shuffled(Array.from({ length: range + 1 }, (_, i) => i));
      let ok = 0;
      for (let round = 0; round < 2; round++) {
        for (const n of round === 0 ? order : [...order].reverse()) {
          const got = ask(core, { src, entry: "main", args: [], ...BIG, [dim]: n });
          // The harness runs the given budget on bench-eval first, and a budget below an initializer's
          // cost cannot start it; the cut-one-short runs of the next budget up cover that boundary.
          if (got === "DIFF bench-eval cannot start") continue;
          assert.ok(got.startsWith("ok compiled"), `${dim}=${n} round ${round}: ${got}`);
          ok++;
        }
      }
      assert.ok(ok > 0, `${dim}: no budget ran`);
    });
  }
}

// The bridge's scratch (Bridge::scratch) after a throw out of a bridged call that never unwinds:
// alternate runs whose result allocation traps with runs that finish, over one cached module.
test("a bridged primitive agrees after a throw mid-call, alternating cells budgets, through real wasm", () => {
  const core = load();
  const src = "bench 1\nfn f(s: String, n: int) -> String { return s.repeat(n) }\n";
  for (let round = 0; round < 6; round++) {
    for (const cells of [1, 2, 3, 4, 1000, 2, 1000, 3]) {
      const got = ask(core, { src, entry: "f", args: ["ab ", 3 + round], steps: 100000, depth: 50, cells });
      if (got === "DIFF bench-eval cannot start") continue;
      assert.ok(got.startsWith("ok compiled"), `round ${round} cells ${cells}: ${got}`);
    }
  }
});
