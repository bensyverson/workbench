// The ported primitives through the real wasm: strings, formats and the blob reads, whose platform
// functions the web layer's generic rule resolves to the core's exports `rt_blob_size` and
// `rt_blob_copy`. Each case runs compiled and agrees with bench-eval on the budget and with steps,
// depth and cells each cut one short (the check cdylib compares). Every ported primitive runs on
// wasmi (crates/bench-wasmi/tests/it/ported.rs).
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const compiled = (core, request) => {
  const r = ask(core, request);
  assert.ok(r.startsWith("ok compiled"), `${request.src}: ${r}`);
};

const CASES = [
  ['fn f(s: String) -> [String] { return s.split(",") }', ["a,b,,c"]],
  ['fn f(s: String) -> String { return s.split(" ").join("-") }', ["x y z"]],
  ["fn f(s: String) -> String { return s.trim().repeat(2) }", ["  hi "]],
  ['fn f(s: String) -> String { return s.slice(1, 3) + s.replace("l", "L") }', ["héllo"]],
  ['fn f(x: f64) -> String { return "x = {x} and {x:.2}" }', [2.0 / 3.0]],
  ['fn f(n: int) -> String { return "{n:,} items {n:08X}" }', [1234567]],
  ["fn f(s: String) -> int? { return s.toInt() }", ["42"]],
  ["fn f(s: String) -> [Char] { return s.chars }", ["abc"]],
];

test("string primitives and formats run compiled and agree with bench-eval at every cut budget", () => {
  const core = load();
  for (const [body, args] of CASES) compiled(core, { src: `bench 1\n${body}\n`, entry: "f", args });
});

test("a cells trap inside split reports bench-eval's kind and place through the real wasm", () => {
  const core = load();
  const src = 'bench 1\nfn f(s: String) -> int { let xs = s.split(",")\nreturn xs.count }\n';
  // The check compares the trap's kind, place and function and the counts with bench-eval's.
  for (const cells of [2, 3, 5, 100]) compiled(core, { src, entry: "f", args: ["a,b,c,d,e,f"], cells });
  const g = 'bench 1\nfn f(n: int) -> int { return "abc".repeat(n).chars.count }\n';
  compiled(core, { src: g, entry: "f", args: [1000], cells: 100 });
});

test("a blob's reads run compiled over the core's platform functions", () => {
  const core = load();
  const text = "héllo, blob of more than sixteen bytes";
  const hash = createHash("sha256").update(text).digest("hex");
  for (const body of [
    `fn f() -> Bytes { return hostBlobRead("${hash}", 1, 20) }`,
    `fn f() -> Bytes { return hostBlobRead("${hash}", -1, 5) }`,
    `fn f() -> String? { return hostBlobText("${hash}") }`,
  ]) {
    compiled(core, { src: `bench 1\n${body}\n`, entry: "f", args: [], blobs: [text] });
  }
});

// The shown structures: what only the `view` package's generic gestures print. bench-eval keeps a
// structure as it is and does not print it, so the case's own comparison holds them to the IR
// interpreter instead; the list stays in Rust (`ported_cases`) and the Rust side runs it.
test("the shown structures run compiled on V8 and agree with the interpreter at every cut budget", () => {
  const core = load();
  const r = ask(core, { shown: true });
  assert.match(r, /^ok \d+$/, r);
  assert.ok(Number(r.split(" ")[1]) > 30, r);
});
