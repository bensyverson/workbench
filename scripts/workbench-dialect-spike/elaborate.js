// SPIKE (leaf lE1NU0, 2026-11-29): a workbench Program's record handed to kit/compose. Not kept code.
//
// This file is the part of a "workbench Dialect" the Definition API has no place for. A Dialect's meaning is its
// lambdas (lowered to Kernels) and its runtime (init and step over its own state); a workbench Program's meaning is a
// composition of OTHER Programs, checked against THEIR declarations. So this is hand-written: it turns each call of
// the record back into the kit/compose call it stands for, and puts every S diagnostic at the line of the workbench
// Program's call that caused it (kit/define's siteOf: every builder call has a site).
//
// Nesting (part 2): a part whose package is "workbench" is another workbench Program. It is FLATTENED here: its parts,
// edges and wires join the one composition, and the outer Program reaches it only through what it offers and accepts
// (`.offer("<name>", "<part>.out.<port>")`, `.accept("<name>", "<part>.in.<port>")`). One run, one clock, one log.
import { compose, page, tabs, split, stack } from "../../kit/compose/index.js";
import { siteOf, clockOf } from "../../kit/define/index.js";

const PAGE = "page";

/**
 * A loaded workbench Program: its record, and each part's builder or, for a part that is a workbench, its own tree.
 * @typedef {{ file: string, record: Record<string, any>, parts: Record<string, { builder: any } | { tree: Tree }> }} Tree
 */
/** @typedef {{ file: string, record: Record<string, any>, target: string, apply: (c: any) => any }} Call */

/** @param {Tree} tree @returns {{ calls: Call[], problems: any[], builders: Record<string, any>, item: (it: string) => any, handle: (text: string, target: string) => any }} */
export function callsOf(tree) {
  const { record, file } = tree;
  const tag = record.name;
  /** @type {Call[]} */
  const calls = [];
  /** @type {any[]} */
  const problems = [];
  /** @type {Record<string, any>} */
  const builders = {};
  /** @type {Record<string, ReturnType<typeof callsOf> & { tree: Tree }>} */
  const subs = {};
  const at = (/** @type {string} */ target) => ({ file, record, target });
  (record.part ?? []).forEach((/** @type {any[]} */ [n], /** @type {number} */ i) => {
    const target = `arg.${tag}.part#${i}:1`;
    const p = tree.parts[n];
    if (!p) return;
    if ("tree" in p) {
      const sub = callsOf(p.tree);
      subs[n] = { ...sub, tree: p.tree };
      calls.push(...sub.calls);
      problems.push(...sub.problems);
      Object.assign(builders, sub.builders);
      return;
    }
    builders[n] = p.builder;
    calls.push({ ...at(target), apply: (c) => c.part(p.builder) });
  });
  /**
   * A handle from its text: the builder's own (so kit/compose answers S111 for a name the part lacks). A handle of a
   * part that is a workbench goes through that workbench's offers and accepts, and nothing else of it is reachable.
   * @param {string} text @param {string} target @returns {any}
   */
  const handle = (text, target) => {
    const [part, side, ...rest] = text.split(".");
    if (part === PAGE) return /** @type {any} */ (page).out[rest.join(".")];
    const sub = subs[part];
    if (sub) {
      const table = side === "out" ? sub.tree.record.offer ?? [] : side === "in" ? sub.tree.record.accept ?? [] : null;
      const inner = (table ?? []).find((/** @type {any[]} */ o) => o[0] === rest.join("."));
      if (!inner) {
        const has = table ? `${side === "out" ? "offers" : "accepts"} ${table.map((/** @type {any[]} */ o) => o[0]).join(", ") || "nothing"}` : "has no frame, view or param of its own: only what it offers and accepts";
        problems.push({ code: "G310", message: `'${text}': the workbench '${part}' ${has}`, ...at(target) });
        return undefined;
      }
      return sub.handle(inner[1], target);
    }
    const b = /** @type {any} */ (tree.parts[part])?.builder;
    return rest.length ? b?.[side]?.[rest.join(".")] : b?.frame?.[side];
  };
  (record.edge ?? []).forEach((/** @type {any[]} */ f, /** @type {number} */ i) => { const t = `arg.${tag}.edge#${i}:0`; calls.push({ ...at(t), apply: (c) => c.frame(handle(f[0], t), handle(f[1], t), f[2]) }); });
  (record.wire ?? []).forEach((/** @type {any[]} */ w, /** @type {number} */ i) => { const t = `arg.${tag}.wire#${i}:0`; calls.push({ ...at(t), apply: (c) => (w[2] === undefined ? c.wire(handle(w[0], t), handle(w[1], t)) : c.wire(handle(w[0], t), handle(w[1], t), w[2])) }); });
  const nodes = { tabs: record.tabs ?? {}, split: record.split ?? {}, stack: record.stack ?? {} };
  /** A layout item; a part that is a workbench stands for what that workbench shows. @param {string} it @returns {any} */
  const item = (it) => {
    if (it.includes(".")) return handle(it, `arg.${tag}.show:0`);
    if (it in nodes.tabs) return tabs(...nodes.tabs[it].map(item));
    if (it in nodes.split) { const [direction, fractions, items] = nodes.split[it]; return split(direction, fractions, ...items.map(item)); }
    if (it in nodes.stack) return stack(...nodes.stack[it].map(item));
    if (subs[it]) return subs[it].item(subs[it].tree.record.show);
    return it;
  };
  return { calls, problems, builders, item, handle };
}

/**
 * The composition a workbench Program stands for, checked: kit/compose's own diagnostics, each placed at the workbench
 * Program's call that first brought it (found by checking each prefix of the calls, so no kit/compose change), then
 * the declared clock judged against the parts' runtimes.
 * @param {Tree} tree @param {Record<string, any>} options  kit/compose's
 */
export function elaborate(tree, options) {
  const { record } = tree;
  const { calls, problems, builders, item } = callsOf(tree);
  if (record.show !== undefined) calls.push({ file: tree.file, record, target: `arg.${record.name}.show:0`, apply: (c) => c.show(item(record.show)) });
  const upTo = (/** @type {number} */ n) => { const c = compose(record.name); for (const call of calls.slice(0, n)) call.apply(c); return c; };
  const composition = upTo(calls.length);
  const key = (/** @type {any} */ d) => `${d.code}\n${d.message}`;
  const final = composition.check(options);
  /** @type {Map<string, number>} */
  const firstAt = new Map();
  if (final.length) for (let n = 1; n <= calls.length; n++) for (const d of upTo(n).check(options)) if (!firstAt.has(key(d))) firstAt.set(key(d), n);
  const place = (/** @type {{ file: string, record: any, target: string }} */ at) => { const s = siteOf(at.record, at.target); return { file: at.file, line: s ? s.loc.start?.line ?? /** @type {any} */ (s.loc).line : 0, target: at.target }; };
  const diagnostics = final.map((/** @type {any} */ d) => {
    const own = /^part '/.test(d.message);   // a part's own B, L or D diagnostic keeps its own place, in its own Program file
    const n = firstAt.get(key(d));
    return own || n === undefined ? { ...d, line: d.loc?.start?.line ?? d.loc?.line } : { ...d, ...place(calls[n - 1]) };
  });
  const seen = new Set();   // callsOf's handle() runs once per prefix, so a problem it reports arrives several times
  for (const p of problems) if (!seen.has(key(p) + p.target)) { seen.add(key(p) + p.target); diagnostics.push({ severity: "error", ...p, ...place(p) }); }
  diagnostics.push(...clockProblems(record, builders, options).map((p) => ({ severity: "error", ...p, ...place({ file: tree.file, record, target: p.target }) })));
  const ok = !diagnostics.some((/** @type {any} */ d) => d.severity === "error");
  return { composition, diagnostics, composed: ok ? composition.build(options) : null, plan: ok ? composition.plan(options) : [] };
}

/**
 * The clock source the view contract draft designed ("Clocks"): the glue declares it, and the parts' runtimes must
 * agree. "none" with a part that ticks or steps on frames, and "audio" (no audio runner exists), are refused. The
 * check needs each part's runtime, which no Grammar check can see. A nested workbench's own .clock is not read: one
 * run has one clock, the outermost Program's.
 * @param {Record<string, any>} record @param {Record<string, any>} builders @param {Record<string, any>} options
 */
function clockProblems(record, builders, options) {
  const target = `arg.${record.name}.clock:0`;
  const clock = record.clock ?? "display";
  if (clock === "audio") return [{ code: "G202", message: "the audio clock is designed, not built (the view contract draft, \"Clocks\")", target, fix: '.clock("display")' }];
  if (clock !== "none") return [];
  const found = [];
  for (const [n, b] of Object.entries(builders)) {
    const runtime = (options.runtimes ?? []).find((/** @type {any} */ r) => r.dialect.name === b.out["?"].dialect);
    if (!runtime) continue;
    let built;
    try { built = b.build(options.build); } catch { continue; }
    const c = clockOf(runtime, built);
    if (c.ok && c.clock.kind !== "demand") found.push({ code: "G201", message: `the workbench declares no clock, and part '${n}' steps on a ${c.clock.kind} clock`, target, fix: '.clock("display"), or a package whose runtime says clock: () => ({ demand: true })' });
  }
  return found;
}
