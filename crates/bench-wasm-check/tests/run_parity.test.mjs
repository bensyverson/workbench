// wb-run's parity bar through the real wasm (leaf 4t2h3R, criteria GoR and mrr): a scripted run's
// record on the compiled engine (`EngineKind::Wasm`, the module instantiated by the web layer's
// imports), on the LIR interpreter and on the IR interpreter is the tree walker's, at the default
// budget and with each of steps, depth and cells cut one short; and the seeded scenario's text on the compiled
// engine is `crates/wb-run/tests/golden/seeded.txt`. The scripts are wb-run's own
// (`tests/parity/mod.rs`, which the check cdylib includes), and the comparing is Rust's: this file
// only hands over the legs' files and reads the verdict. A stale or missing build fails
// (harness.mjs), and so does a run that fell back from the compiled engine.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import test from "node:test";
import { load, root } from "./harness.mjs";

function askParity(core, req) {
  const x = core.x;
  const bytes = new TextEncoder().encode(JSON.stringify(req));
  const p = x.check_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const n = x.check_parity(p, bytes.length);
  return new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.check_out(), n).slice());
}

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

const stopped = (answer) => Number(/^ok stopped=(\d+)/.exec(answer)?.[1] ?? NaN);

test("the seeded scenario gives the golden text on the compiled engine through the real wasm", () => {
  const core = load();
  const golden = readFileSync(`${root}crates/wb-run/tests/golden/seeded.txt`, "utf8");
  assert.equal(askParity(core, { scenario: "seeded-text", engine: "wasm" }), golden);
  // The IR interpreter and the LIR engine in wasm give it too.
  for (const engine of ["ir", "lir"]) assert.equal(askParity(core, { scenario: "seeded-text", engine }), golden, engine);
});

test("the seeded scenario's record is the tree's on every engine at every cut budget", () => {
  const got = askParity(load(), { scenario: "seeded" });
  assert.ok(stopped(got) >= 1, got);
});

test("the FM-shaped fixtures give the tree's record on every engine at every cut budget", () => {
  const core = load();
  for (const scenario of ["fm-voices", "fm-synth"]) {
    const got = askParity(core, { scenario });
    assert.ok(stopped(got) >= 0, `${scenario}: ${got}`);
  }
});

test("the stage 2 legs give the tree's record on every engine at every cut budget", () => {
  const core = load();
  let cut = 0;
  for (const [name, entry, scenario, program] of [
    ["langplay-sonnet", "playground.bench", "playground", "lisp"],
    ["langplay-haiku", "playground.bench", "playground", "playground"],
    ["data-sonnet", "sales.bench", "data", "sales"],
    ["data-haiku", "sales.bench", "data", "sales"],
  ]) {
    const got = askParity(core, { ...leg(name, entry), scenario, program });
    assert.ok(stopped(got) >= 0, `${name}: ${got}`);
    cut += stopped(got);
  }
  assert.ok(cut >= 4, `the cuts stopped ${cut} runs in a step`);
});

test("a rebuild of an unchanged program stays on the compiled engine (the old epoch's session is closed first)", () => {
  const got = askParity(load(), { scenario: "rebuild-same" });
  assert.equal(got, "ok revision=2");
});

test("a run dropped while its compiler is borrowed still lets go of its session at the compiler's next use", () => {
  assert.equal(askParity(load(), { scenario: "drop-under-borrow" }), "ok left=0");
});

test("a build the compiler refuses falls back, and the parity check says so instead of passing", () => {
  const got = askParity(load(), { scenario: "refused" });
  assert.match(got, /^DIFF .*ran on Ir, not Wasm/, got);
});

test("rev59b probe: the compiled engine Rng draws are the trees at the sign bit, 0 and the wrap", () => {
  assert.equal(askParity(load(), { scenario: "rng-seeds" }), "ok");
});

test("a single Program's live run plays on the compiled engine and shows, sounds and commits what the tree walker does", () => {
  assert.equal(askParity(load(), { scenario: "live-program" }), "ok");
});
