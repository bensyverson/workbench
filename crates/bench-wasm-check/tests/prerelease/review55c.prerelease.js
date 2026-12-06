// Review 55c: a throw out of compiled code at many different depths inside a bridged call (the
// frame size shifts where the engine's stack runs out) must leave the core usable each time.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "../harness.mjs";

const pad = (k) => Array.from({ length: k }, (_, i) => `let p${i} = n + ${i}`).join("\n");
const sum = (k) => Array.from({ length: k }, (_, i) => `p${i}`).join(" + ") || "0";
const prog = (k) =>
  `bench 1\nfn down(n: int, s: String) -> int {\n${pad(k)}\nlet t = s.trim()\nif n == 0 { return t.chars.count }\nreturn down(n - 1, s) + 1 + (${sum(k)}) - (${sum(k)}) }\n`;
const GOOD = 'bench 1\nfn f(s: String) -> String { return s.split(" ").join("-") + s.trim().repeat(3) }\n';

test("throws at shifting depths inside bridged calls never poison the core", () => {
  const core = load();
  let threw = 0;
  let inBridge = 0;
  const thr = () => { const n = core.x.check_bridge(); return Number(new TextDecoder().decode(new Uint8Array(core.x.memory.buffer, core.x.check_out(), n).slice()).split(" ")[0]); };
  for (let k = 0; k < 40; k += 9) {
    const t0 = thr();
    const r = ask(core, { src: prog(k), entry: "down", args: [200000, " ab "], depth: 200010, steps: 400000000, bare: true });
    if (/compiled code threw/.test(r)) threw++;
    if (thr() > t0) inBridge++;
    const a = ask(core, { src: GOOD, entry: "f", args: ["x y z "] });
    assert.ok(a.startsWith("ok compiled"), `k=${k}: ${a}`);
    const b = ask(core, { src: prog(k), entry: "down", args: [5, " ab "], depth: 30 });
    assert.ok(b.startsWith("ok compiled"), `k=${k}: ${b}`);
  }
  console.log({ threw, inBridge });
  assert.ok(threw > 0);
});
