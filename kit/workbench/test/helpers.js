// @ts-nocheck: handles and builder chains are generated, which TypeScript cannot see.
// What the workbench tests share: small parts that declare the ports and frames they are given, and how a test reads
// the diagnostics. No test lives here.
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, defineRuntime, exact, vector, struct, list, name, ref, data, lambda, program } from "../../define/index.js";
import { workbench, formatDiagnostic, WORKBENCH_CODES } from "../index.js";

/** Every diagnostic a test saw, for the last test of its file. */
export const seen = [];
export const check = (w) => { const ds = w.check(); seen.push(...ds); return ds; };
export const codes = (ds) => ds.map((d) => d.code);
export const errors = (ds) => ds.filter((d) => d.severity === "error");
/** The line this is called on. */
export const here = () => Number(/:(\d+):\d+\)?$/.exec(String(new Error().stack).split("\n")[2])?.[1]);

/**
 * One diagnostic: its code, at `line` of the test's file, its message and tip, as printed.
 * @returns the diagnostic
 */
export function one(ds, code, line, ...says) {
  assert.deepEqual(codes(ds), [code], ds.map((d) => formatDiagnostic(d)).join("\n"));
  const [d] = ds;
  if (line !== null) assert.equal(d.loc.start.line, line, `${code} at ${d.file}:${d.loc.start.line}: ${d.message}`);
  assert.match(d.file, /\.test\.js$/, "placed in the author's file");
  for (const s of says) assert.match(`${d.message}\n${d.tip}`, s);
  return d;
}

export const px = { dims: 2, note: "pixels", extent: () => ({ min: [0, 0], max: [10, 10] }) };

/** A package of one part: these ports, frames and Dialect edges. */
export function tiny(n, ports, frames = { px }, edges, more = {}) {
  const d = defineDialect({
    name: n, numberType: "f64", text: () => "",
    types: { v2: vector(2, "f64"), v3: vector(3, "f64") },
    spaces: { s: { pure: true } },
    objects: { In: { label: "the inputs (inp)", members: {} } },
    globals: { inp: "In" },
    targets: { js: { accepts: "*", compare: exact() } },
    slots: { k: { params: [], returns: "f64", space: "s" } },
    state: { t: "f64", at: "v2", name: "str", rows: list("f64", 8), here: struct({ at: "v2" }) },
    frames, ...(edges ? { edges } : {}),
    ports, inputs: { object: "In", name: "inp" },
    ...more,
  });
  return defineGrammar(d, { root: n, params: { slot: "param" }, constructs: { [n]: { opens: [name()], slots: {
    k: { kind: "decl", args: [lambda("k")] },
    param: { kind: "decl", args: [name("param"), data({ value: "number" })], as: "params" },
    use: { kind: "decl", args: [program("used")] },
  } } } });
}

/** What an output of a value seam is read from. @param {string} seam */
const fromOf = (seam) => (seam.startsWith("list") ? "rows" : seam === "str" ? "name" : seam.startsWith("point2") || seam.startsWith("vec2") ? "at" : "t");

/** A value output. */
export const out = (seam) => (seam.startsWith("'") ? { seam, note: "n", declared: () => seam.split("'")[1] } : { seam, note: "n", from: fromOf(seam) });
/** A value input: with a default when it is a number, else required. */
export const port = (seam) => ({ seam, note: "n", ...(seam === "f64" ? { default: 0 } : { required: true }) });
export const event = (seam) => ({ seam: `Event<${seam}>`, note: "n" });

/** A runtime with this clock and per-step maxes. */
export const runtimeOf = (grammar, events = {}, clock = () => ({ demand: true })) => defineRuntime(grammar, { clock, init: () => ({ t: 0, at: [0, 0], here: { at: [0, 0] } }), step: (s) => s, events });

/** A producer `a` with output `o` and a consumer `b` with input `i`. */
export function ends(o, i, x = {}) {
  const A = tiny("prod", { out: { o } }, x.fa), B = tiny("cons", { in: { i } }, x.fb);
  return { A, B, a: A("a"), b: B("b") };
}

/** `a.o` wired to `b.i`, the frames related by `rel` when given: the workbench, with `a` shown. */
export function pair(o, i, x = {}) {
  const { a, b } = ends(o, i, x);
  let w = workbench("t").part(a).part(b);
  if (x.rel !== undefined) w = w.edge(a.frame.px, b.frame.px, x.rel);
  return w.wire(a.out.o, b.in.i, x.opts).show(a);
}

/** Every S diagnostic that names two sides prints both. */
export const twoSides = (d) => assert.match(formatDiagnostic(d), /\n {2}from: [\s\S]*\n {2}to: {3}/);

/** No message or tip of the workbench says a word of the language it replaced. */
export function spokenInItsOwnWords() {
  for (const d of seen) assert.doesNotMatch(`${d.message}\n${d.tip}`, /compose\(|\.frame\(|\bglue\b/i, `${d.code} ${d.message} ${d.tip}`);
}

export const listed = (code) => Object.hasOwn(WORKBENCH_CODES, code);

export { ref, workbench };
