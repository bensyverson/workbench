// The module cache keys on a program's shape, not its spans or its params' build-time values
// (leaf 7ifUxY): a param's literal edited, as a slider's preview edits it, moves every later span
// and changes the build-time value, and still runs on the module the first text made. Every answer
// is held to bench-eval: a trap's place is the edited text's, and a param reference's copy of the
// build-time value (in the image and read back, held in a state) is the edited one.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

/** A function program: `boost`'s literal is `b`, so every span after it moves with its width. */
const FNS = (b) => `bench 1
let boost = param(${b}, in: 0...10000)
record Cfg { speed: Param<int>, k: int = 1 }
let cfgs: [Cfg] = [Cfg(speed: boost), Cfg(speed: boost, k: 2)]
fn pick(i: int) -> int {
  let xs = [1, 2, 3]
  return xs[i] + boost.value + cfgs[i % 2].speed.value
}
fn get(i: int) -> Cfg { return cfgs[i] }
`;

test("a param's literal edited runs on the module made before, agreeing with bench-eval, a trap's place included", () => {
  const core = load();
  let first = true;
  for (const b of [10, 1000, 10, 9999]) {
    for (const [entry, args] of [["pick", [1]], ["pick", [7]], ["get", [0]], ["get", [1]]]) {
      const r = ask(core, { src: FNS(b), entry, args, ...(first ? { fresh: true } : {}) });
      first = false;
      assert.ok(r.startsWith("ok compiled"), `boost ${b} ${entry}(${args}): ${r}`);
    }
  }
  assert.equal(core.counters.instantiate, 2, "one module per entry, for every text");
});

/** A Program whose state holds `boost` and whose step stores into a map (a cell: none left traps). */
const PROGRAM = (b) => `bench 1
let boost = param(${b}, in: 0...10000)
record State { n: int = 0, held: Param<int>, m: [String: int] = [String: int]() }
pub builder B { x: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(held: boost) }
  fn step(st: inout State, p: B, t: Time) {
    st.n += boost.value
    st.m["k{st.n % 3}"] = st.n
  }
  fn text(st: State, p: B) -> String { return "n {st.n} held {st.held.value}" }
}
pub let b = B()
`;

function askSession(core, req) {
  const x = core.x;
  const bytes = new TextEncoder().encode(JSON.stringify(req));
  const p = x.check_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const n = x.check_session(p, bytes.length);
  return new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.check_out(), n).slice());
}

test("a session on a param's literal edited opens on the module made before: its states hash and its trap lands as bench-eval's", () => {
  const core = load();
  const a = askSession(core, { src: PROGRAM(10), steps: 20 });
  assert.match(a, /^ok steps=20 /, a);
  const made = core.counters.instantiate;
  const b = askSession(core, { src: PROGRAM(1000), steps: 20 });
  assert.match(b, /^ok steps=20 /, b);
  assert.notEqual(b, a, "the edited value is in the state");
  const trap = askSession(core, { src: PROGRAM(9999), steps: 5, cells: 0 });
  assert.match(trap, /^trap cells step=0 discarded=true refused=true next=true$/, trap);
  assert.equal(core.counters.instantiate, made, "no module was made for the edited texts");
});
