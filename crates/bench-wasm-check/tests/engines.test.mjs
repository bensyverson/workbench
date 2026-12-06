// `wb bench run <file> <fn> --engine wasm` in wasm (the check cdylib hosts `wb_commands::run_cli`
// with the compiled engine) prints the same result rows as `--engine tree`, and so do `lir` and
// `ir`: same stdout, same exit code, same trap text. A refused form runs on the IR interpreter and
// stderr says so.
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

const SRC = [
  "bench 1",
  "fn half(x: int) -> int fails { if x % 2 != 0 { fail(\"odd\") }\nreturn x / 2 }",
  "fn bad(z: int) -> int { return 10 / z }",
  "fn spin() { while true { } }",
  "record P { x: int, tag: String }",
  "fn mk(n: int) -> P { return P(x: n * 2, tag: \"t\") }",
  "fn xs() -> [String] { return [\"a\", \"bc\"] }",
  "fn near(x: f64, y: f64) -> f64 { return hypot(x, y) + sin(x) }",
  "fn table() -> int { let m: [Set<int>: int] = [Set([1]): 2]\nreturn m.count }",
  "",
].join("\n");

const CALLS = [
  ["half", "[4]"], ["half", "[3]"], ["bad", "[0]"], ["bad", "[5]"], ["spin", null],
  ["mk", "[21]"], ["xs", null], ["near", "[3.0, 4.0]"],
];

test("--engine lir, wasm and ir print the tree walker's rows, failures and traps", () => {
  const core = load();
  for (const [fn, args] of CALLS) {
    const run = (engine) => cli(core, ["bench", "run", "f.bench", fn, ...(args ? [args] : []), "--engine", engine, "--steps", "20000"], SRC);
    const want = run("tree");
    for (const engine of ["ir", "lir", "wasm"]) {
      const got = run(engine);
      assert.equal(got.stdout, want.stdout, `${fn} ${args} on ${engine}`);
      assert.equal(got.code, want.code, `${fn} ${args} on ${engine}`);
      assert.equal(got.stderr, want.stderr, `${fn} ${args} on ${engine}`);
    }
  }
});

test("a program the lowering refuses runs on the IR interpreter and the run says so", () => {
  const core = load();
  const tree = cli(core, ["bench", "run", "f.bench", "table", "--engine", "tree"], SRC);
  const wasm = cli(core, ["bench", "run", "f.bench", "table", "--engine", "wasm"], SRC);
  assert.equal(wasm.stdout, tree.stdout);
  assert.equal(wasm.code, 0);
  assert.match(wasm.stderr, /`table` ran on the IR interpreter: /, wasm.stderr);
});
