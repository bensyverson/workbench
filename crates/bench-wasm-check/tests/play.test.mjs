// `wb bench play --engine wasm` in wasm (leaf 4t2h3R): the Program's hooks run compiled, as a
// resident session of the page's compiler, and the run's record (the init hash, every step's
// instant and hash, the text, the outputs) is the tree walker's, which `--engine tree` prints.
// A Program the compiler refuses runs on the IR interpreter and the run says why.
import assert from "node:assert/strict";
import test from "node:test";
import { load } from "./harness.mjs";

function cli(core, argv, text) {
  const x = core.x;
  const req = new TextEncoder().encode([...argv, text].join("\0"));
  const p = x.check_alloc(req.length);
  new Uint8Array(x.memory.buffer, p, req.length).set(req);
  const n = x.check_cli(p, req.length);
  const out = new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.check_out(), n).slice());
  const [code, stderr, ...rest] = out.split("\n");
  return { code: Number(code), stderr: stderr.replaceAll("\\n", "\n"), stdout: rest.join("\n") };
}

const SRC = `bench 1
union Tree { leaf(n: int), node(l: Tree, r: Tree) }
record Osc { level: f64, xs: [int] }
let boost = param(10, in: 0...100)
pub builder B { x: int = 0 }
record State {
  osc: Osc,
  n: int = 0,
  out gain = osc.level,
  held: Param<int>,
  tree: Tree = .leaf(n: 0),
  seen: Set<int> = Set<int>(),
  counts: [String: int] = [String: int](),
  pair: (int, String) = (1, "a"),
}
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(osc: Osc(level: 1.5, xs: [int]()), held: boost) }
  fn step(st: inout State, p: B, t: Time) {
    st.n += 1
    st.osc.level += 0.5
    st.osc.xs = [st.n, st.n + 1]
    st.seen.insert(st.n % 5)
    st.counts["k{st.n % 4}"] = st.n
    st.tree = .node(l: .leaf(n: st.n), r: .leaf(n: 1))
    st.pair = (st.n, "n{st.n % 3}")
  }
  fn text(st: State, p: B) -> String { return "n {st.n} gain {st.held.value}" }
}
pub let b = B()
`;

const play = (core, engine, src = SRC) =>
  cli(core, ["bench", "play", "f.bench", "--program", "b", "--until", "20", "--json", "--engine", engine], src);

/** The run's JSON without the engine report, which differs by design. */
function record(out) {
  const j = JSON.parse(out.stdout);
  const { engine, ...rest } = j;
  return { engine, rest };
}

test("--engine wasm plays the hooks compiled and gives the tree walker's record", () => {
  const core = load();
  const tree = play(core, "tree");
  const wasm = play(core, "wasm");
  assert.equal(tree.code, 0, tree.stderr);
  assert.equal(wasm.code, 0, wasm.stderr);
  const [a, b] = [record(tree), record(wasm)];
  assert.equal(b.engine.used, "wasm", JSON.stringify(b.engine));
  assert.deepEqual(b.rest, a.rest);
  assert.ok(b.rest.steps.length >= 80, "a run of 80 steps");
});

test("a Program the compiler refuses plays on the IR interpreter and says why", () => {
  const core = load();
  // `==` on a `Param` is not compiled (bench-lir README, "Refusals").
  const src = SRC.replace('return "n {st.n} gain {st.held.value}"', 'return "n {st.n} gain {st.held.value} {st.held == boost}"');
  const tree = play(core, "tree", src);
  const wasm = play(core, "wasm", src);
  assert.equal(wasm.code, 0, wasm.stderr);
  const [a, b] = [record(tree), record(wasm)];
  assert.equal(b.engine.used, "ir");
  assert.match(b.engine.reason, /compiler cannot run it/);
  assert.deepEqual(b.rest, a.rest);
});

test("a step that draws from the Rng plays compiled with the tree walker's record", () => {
  const core = load();
  const src = SRC.replace("fn step(st: inout State, p: B, t: Time) {", "fn step(st: inout State, p: B, t: Time, rng: inout Rng) {\n    let r = rng.next()\n    st.n += int(r * 3.0)");
  const [a, b] = [record(play(core, "tree", src)), record(play(core, "wasm", src))];
  assert.equal(b.engine.used, "wasm", JSON.stringify(b.engine));
  assert.deepEqual(b.rest, a.rest);
});

test("a trapped compiled step stops the run with the tree walker's record: the last good state, text and hash", () => {
  const core = load();
  const src = SRC.replace("    st.n += 1\n", "    st.n += 1\n    if st.n == 6 {\n      let empty = [int]()\n      st.n = empty[3]\n    }\n");
  const [tree, wasm] = [play(core, "tree", src), play(core, "wasm", src)];
  const [a, b] = [record(tree), record(wasm)];
  assert.equal(b.engine.used, "wasm", JSON.stringify(b.engine));
  assert.ok(a.rest.stopped, "the tree's run stopped in a step");
  assert.deepEqual(b.rest, a.rest);
  assert.equal(wasm.code, tree.code);
});

const FM_SYNTH = `bench 1
pub builder Synth { ratio: f64 = 2.0, index: f64 = 1.5 }
record State { out n: int = 0, phase: f64 = 0.0, block: [f64] = [f64](), peak: f64 = 0.0 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State() }
  fn step(st: inout State, p: Synth, t: Time) {
    var out = [f64]()
    var ph = st.phase
    for _ in 0..<16 {
      let mod = sin(ph * p.ratio) * p.index
      let s = sin(ph + mod)
      out.push(s)
      if s > st.peak { st.peak = s }
      ph += 0.05
    }
    st.phase = ph
    st.block = out
    st.n += 1
  }
  fn text(st: State, p: Synth) -> String { return "block {st.n} peak {st.peak:.4}" }
}
pub let synth = Synth()
`;

test("an FM-shaped tick Program (a block of samples through an operator chain per step) plays compiled with the tree walker's record", () => {
  const core = load();
  const run = (engine) =>
    cli(core, ["bench", "play", "f.bench", "--program", "synth", "--until", "10", "--json", "--engine", engine], FM_SYNTH);
  const [a, b] = [record(run("tree")), record(run("wasm"))];
  assert.equal(b.engine.used, "wasm", JSON.stringify(b.engine));
  assert.deepEqual(b.rest, a.rest);
});
