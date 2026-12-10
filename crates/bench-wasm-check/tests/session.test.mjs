// Resident sessions through the real wasm (leaf efz4L8): a Program's hooks compiled as the entries
// of one module, the state kept in a region that outlives each call and hashed from the module's
// memory by the layout reader, held to bench-eval (the hash of its state, and its trap).
import assert from "node:assert/strict";
import test from "node:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { load, root } from "./harness.mjs";

const SRC = `bench 1
union Tree { leaf(n: int), node(l: Tree, r: Tree) }
record Osc { level: f64, xs: [int] }
let boost = param(10, in: 0...100)
name Voice
name Key<T in f64, int, String> shared
pub builder B { x: int = 0, voice: [Voice: f64], bag: [Key<f64>: f64], ints: [Key<int>: int] }
record State {
  osc: Osc,
  n: int = 0,
  out gain = osc.level,
  held: Param<int>,
  tree: Tree = .leaf(n: 0),
  seen: Set<int> = Set<int>(),
  counts: [String: int] = [String: int](),
  pos: vec3 = vec3(0.0, 1.0, 2.0),
  pair: (int, String) = (1, "a"),
  maybe: int? = none,
  raw: Bytes = Bytes([1, 2, 3]),
  names: [String] = [String](),
  cur: Voice,
  table: [Key<T>: T],
}
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State {
    var t: [Key<T>: T] = []
    for (k, v) in p.bag { t[k] = v }
    for (k, v) in p.ints { t[k] = v }
    return State(osc: Osc(level: 1.5, xs: [int]()), held: boost, cur: p.voice.keys[0], table: t)
  }
  fn step(st: inout State, p: B, t: Time) {
    st.n += 1
    st.osc.level += 0.5
    st.osc.xs = [st.n, st.n + 1]
    st.seen.insert(st.n % 5)
    st.counts["k{st.n % 4}"] = st.n
    st.tree = .node(l: .leaf(n: st.n), r: .leaf(n: 1))
    st.pair = (st.n, "n{st.n % 3}")
    st.maybe = st.n
    st.names = ["x{st.n % 2}", "y"]
  }
  fn text(st: State, p: B) -> String { return "n {st.n} gain {st.held.value}" }
}
pub let b = B().voice(lead, 1.0).voice(pad, 2.0).bag(gain, 0.5).ints(count, 3)
`;

function askSession(core, req) {
  const x = core.x;
  const bytes = new TextEncoder().encode(JSON.stringify(req));
  const p = x.check_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const n = x.check_session(p, bytes.length);
  return new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.check_out(), n).slice());
}

test("a session runs init then 10,000 steps with a steady live-block count and bench-eval's hashes", () => {
  const core = load();
  const got = askSession(core, { src: SRC, steps: 10000 });
  assert.match(got, /^ok steps=10000 live=\d+ steady=true hash=[0-9a-f]{64}$/, got);
  assert.doesNotMatch(got, /live=0 /, "the state's blocks are live");
});

test("two sessions in a row on one core agree: the first one's region and module are let go of", () => {
  const core = load();
  const a = askSession(core, { src: SRC, steps: 50 });
  const b = askSession(core, { src: SRC, steps: 50 });
  assert.ok(a.startsWith("ok "), a);
  assert.equal(b, a);
});

test("a trapped step discards the session and traps as bench-eval does; the next session runs", () => {
  const core = load();
  // The step stores into a map, which charges a cell: none left traps there.
  const got = askSession(core, { src: SRC, steps: 5, cells: 0 });
  assert.match(got, /^trap cells step=0 discarded=true refused=true next=true$/, got);
  // The core is usable afterwards, and the session after the trap agrees with a fresh one.
  assert.ok(askSession(core, { src: SRC, steps: 20 }).startsWith("ok "));
});

// `[decide.value-write]`: a `<Name>.Value` written under an untyped name that carries another type
// traps `name-type` in the compiled session's step, as bench-eval does, and the session is
// discarded; a fresh session still runs.
const NAME_TYPE_SRC = `bench 1
name Col<T in f64, String> shared
type Cells = [Col<T>: T]
union Decl { number(c: new Col<f64>), text(c: new Col<String>) }
record State { row: Cells, n: int }
pub builder Sheet { column: [Decl min 1] }
fn declared(d: Decl) -> Col {
  return match d {
    .number(c) => c
    .text(c) => c
  }
}
pub language Sheet {
  fn init(p: Sheet) -> State {
    var row: Cells = []
    for d in p.column {
      match d {
        .number(c) => { row[c] = 1.5 }
        .text(c) => { row[c] = "a" }
      }
    }
    return State(row: row, n: 0)
  }
  fn step(st: inout State, p: Sheet, t: Time) {
    let cols = p.column.map(declared)
    if st.n > 0 {
      let v = st.row[cols[1]]
      if v != none {
        st.row[cols[0]] = v
      }
    }
    st.n += 1
  }
  fn text(st: State, p: Sheet) -> String { return "{st.n}" }
}
pub let a = Sheet().number(x).text(label)
`;

test("a value written under a name of another type traps name-type compiled", () => {
  const core = load();
  const got = askSession(core, { src: NAME_TYPE_SRC, steps: 2 });
  assert.equal(got, "trap name-type step=1 discarded=true refused=true next=true", got);
});

test("generated states of every kind hash alike from the module's memory, and read back", () => {
  const core = load();
  const got = askSession(core, { src: SRC, steps: 30, generate: 150 });
  assert.match(got, /^ok steps=30 /, got);
});

test("the seeded scenario's state type hashes alike through its clock, init and text hooks (its step runs in run_parity.test.mjs)", () => {
  const core = load();
  const text = readFileSync(`${root}crates/wb-run/tests/seeded/mod.rs`, "utf8");
  const src = text.match(/pub const SOURCE: &str = r#"([\s\S]*?)"#;/)?.[1];
  assert.ok(src?.startsWith("bench 1"), "the seeded source is found");
  const got = askSession(core, { src, steps: 0, hooks: ["clock", "init", "text"], generate: 100 });
  assert.match(got, /^ok steps=0 /, got);
});

/** A dogfood leg as a request: its Program file, the files beside it, `data/` and `packages/*`. */
function leg(name, entry) {
  const dir = `${root}scripts/bench-pkg-dogfood/legs/${name}`;
  const texts = (d, ext) =>
    Object.fromEntries(readdirSync(d).filter((f) => f.endsWith(ext)).map((f) => [f, readFileSync(`${d}/${f}`, "utf8")]));
  const packages = {};
  for (const p of existsSync(`${dir}/packages`) ? readdirSync(`${dir}/packages`) : []) packages[p] = texts(`${dir}/packages/${p}`, ".bench");
  const data = {};
  for (const f of existsSync(`${dir}/data`) ? readdirSync(`${dir}/data`) : []) data[`data/${f}`] = readFileSync(`${dir}/data/${f}`, "utf8");
  return { entry, files: texts(dir, ".bench"), data, packages };
}

test("the stage 2 legs' states hash alike from the module's memory: init, text, checkpoints and generated states", () => {
  const core = load();
  for (const [name, entry] of [
    ["data-sonnet", "sales.bench"],
    ["data-haiku", "sales.bench"],
    ["langplay-sonnet", "playground.bench"],
    ["langplay-haiku", "playground.bench"],
  ]) {
    const got = askSession(core, { ...leg(name, entry), steps: 0, generate: 60 });
    assert.match(got, /^ok steps=0 /, `${name}: ${got}`);
  }
});

test("a discarded session's id, called or closed again, does not disturb a newer session on the module", () => {
  const core = load();
  const got = askSession(core, { src: SRC, steps: 5, cells: 0, stale: 1 });
  assert.equal(got, "stale b=true b_runs=true third=true");
});

test("two sessions of one module run side by side: each keeps its own allocator state and hashes as bench-eval's own state does", () => {
  const core = load();
  const got = askSession(core, { src: SRC, twin: 1, rounds: 40 });
  assert.match(got, /^ok live=\d+,\d+$/, got);
  // Both held a state's blocks, and B stepped twice as often as A.
  assert.doesNotMatch(got, /live=0,|,0$/, got);
});

test("a checkpoint that cannot be written is refused and discards the session; a new session runs", () => {
  const core = load();
  const got = askSession(core, { src: SRC, steps: 3, bad_state: 1 });
  assert.equal(got, "bad_state refused=true discarded=true next=true sessions=0");
});

test("rev59b probe: sessions of one module in every order (set_state on the one not current, counts, discard beside the current, close of the current, eviction)", () => {
  const core = load();
  const got = askSession(core, { src: SRC, interleave: 1 });
  assert.equal(got, "ok sessions=0", got);
});
