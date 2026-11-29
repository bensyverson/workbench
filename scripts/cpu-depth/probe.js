// How deep a CPU-tier recursion the reference interpreter can run before the engine's own stack runs out: the figure
// the depth budget's default is set from (kit/ir/trap.js, DEFAULT_BUDGET.depth; the CPU tier draft, section 5). A
// browser-safe module: measure.js runs it under node (V8) and page.html under any browser (sleepy's WebKit).

import { defineDialect, defineGrammar, name, lambda, exact } from "../../kit/define/index.js";
import { run } from "../../kit/interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../kit/emit/js/index.js";
import { DEFAULT_BUDGET } from "../../kit/ir/index.js";

/** A one-slot CPU-tier Dialect and a Program that recurses `n` deep through a helper. */
function kernels() {
  const d = defineDialect({
    name: "depthProbe", numberType: "f64", text: () => "",
    spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } },
    slots: { go: { params: ["f64"], returns: "f64", space: "s", tier: "cpu" } },
  });
  const g = defineGrammar(d, { root: "p", constructs: { p: { opens: [name()], slots: { fn: { kind: "unit", unit: "fn" }, go: { kind: "decl", args: [lambda("go")], once: true } } } } });
  const low = g.lower({ name: "p", go: "(n) => down(n)", units: [{ name: "down", kind: "fn", src: "(n) => { if (n <= 0) return 0; return 1 + down(n - 1); }" }] });
  const bad = low.diagnostics.filter((/** @type {any} */ x) => x.severity === "error");
  if (bad.length) throw new Error(`the probe does not lower: ${bad.map((/** @type {any} */ x) => `${x.code} ${x.message}`).join("; ")}`);
  const go = /** @type {import("../../kit/ir/ir.js").Kernel} */ (low.lambdas[0].result.kernel);
  const down = /** @type {import("../../kit/ir/ir.js").Kernel} */ (/** @type {any} */ (low.helpers.find((/** @type {any} */ h) => h.name === "down")).result.kernel);
  return { go, down };
}

/**
 * The largest `n` for which `ok(n)` holds, by doubling then bisecting, below `cap`.
 * @param {(n: number) => boolean} ok @param {number} cap
 */
function largest(ok, cap) {
  let lo = 0, hi = 1;
  while (hi < cap && ok(hi)) { lo = hi; hi *= 2; }
  if (hi >= cap && ok(cap)) return cap;
  while (hi - lo > 1) {
    const mid = Math.floor((lo + hi) / 2);
    if (ok(mid)) lo = mid; else hi = mid;
  }
  return lo;
}

/** Whether `f` returns, rather than overflowing the engine's stack (any other throw is a failure of the probe). @param {() => unknown} f */
function fits(f) {
  try { f(); return true; } catch (e) {
    if (e instanceof RangeError || /stack|recursion/i.test(String(/** @type {Error} */ (e)?.message))) return false;
    throw e;
  }
}

/**
 * The deepest Kernel call nesting the interpreter runs before the engine's stack runs out (it uses several JS frames
 * per Kernel call, so it binds; emitted JS is one frame per call), counted as the budget counts depth: the Kernel
 * `go` at depth 0, so `down(n)` reaches depth n + 1. And whether emitted JS runs a recursion as deep as the current
 * default without the engine stopping it first.
 * @returns {{ interp: number, default: number, emittedAtDefault: boolean, interpAtDefault: boolean }}
 */
export function measure() {
  const { go, down } = kernels();
  const env = { helpers: { down }, maxDepth: 1e9, maxSteps: 1e9 };
  const interp = largest((n) => fits(() => run(go, [n], env)), 1 << 22) + 1;
  const fn = instantiate(emitKernel(go), emitHelpers([emitKernel(down)]));
  const at = DEFAULT_BUDGET.depth - 1;
  return { interp, default: DEFAULT_BUDGET.depth, emittedAtDefault: fits(() => fn(at)), interpAtDefault: fits(() => run(go, [at], { helpers: { down } })) };
}
