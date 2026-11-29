// SPIKE (leaves lE1NU0 and wPQDbH, 2026-11-29): a workbench Program's record handed to kit/compose. Not kept code.
//
// This file is the part of a "workbench Dialect" the Definition API has no place for. A Dialect's meaning is its
// lambdas (lowered to Kernels) and its runtime (init and step over its own state); a workbench Program's meaning is a
// composition of OTHER Programs, checked against THEIR declarations. So this is hand-written: it turns each call of
// the record back into the kit/compose call it stands for, made at the place of the workbench Program's own call
// (kit/define's siteOf has one for every builder call; stack.js's placedAt hands it to kit/compose), so every S
// diagnostic, and a line one message cites from another call, is the workbench Program's.
import { compose, page, tabs, split, stack } from "../../kit/compose/index.js";
import { siteOf, clockOf } from "../../kit/define/index.js";
import { placedAt } from "./stack.js";

/**
 * A workbench Program as built: its record (the generated builder's) and each part's builder by name (surface.js).
 * @typedef {{ record: Record<string, any>, parts: Map<string, any> }} Built
 */

/**
 * kit/compose's messages in the one-file surface's words. Its handles and its `.part`, `.wire` and `.show` are spelled
 * as the surface spells them; what differs is the edge verb and the layout, which are functions there and named
 * nodes here. Only the codes run.js raises were read (S111, S112, S120, S201, S251): the rest pass through.
 * @param {string | undefined} text
 */
const spoken = (text) => text?.replaceAll(".frame(", ".edge(").replace(/\bstack\(([^()]*)\)/g, '.stack("<node>", [$1])').replace(/\bcompose\(/g, "workbench(");

/**
 * The composition a workbench Program stands for, checked: kit/compose's own diagnostics, then the declared clock
 * judged against the parts' runtimes.
 * @param {Built} built @param {Record<string, any>} options  kit/compose's
 */
export function elaborate({ record, parts }, options) {
  const tag = record.name;
  const at = (/** @type {string} */ target) => siteOf(record, `arg.${tag}.${target}`);
  /** @type {any[]} */
  const problems = [];
  /** @param {any} h */
  const handle = (h) => ("control" in h ? /** @type {any} */ (page).out[h.control] : parts.get(h.part)?.[h.side]?.[h.name]);
  const names = Object.keys(record.part ?? {});
  const composition = placedAt(at("part#0:1") ?? at("show:0"), () => compose(tag));
  names.forEach((n, i) => placedAt(at(`part#${i}:1`), () => composition.part(parts.get(n))));
  (record.edge ?? []).forEach((/** @type {any[]} */ e, /** @type {number} */ i) => placedAt(at(`edge#${i}:2`), () => composition.frame(handle(e[0]), handle(e[1]), e[2])));
  (record.wire ?? []).forEach((/** @type {any[]} */ w, /** @type {number} */ i) => placedAt(at(`wire#${i}:0`), () => (w[2] === undefined ? composition.wire(handle(w[0]), handle(w[1])) : composition.wire(handle(w[0]), handle(w[1]), w[2]))));
  const nodes = { tabs: record.tabs ?? {}, split: record.split ?? {}, stack: record.stack ?? {} };
  /** A layout item as kit/compose takes it. A node may be named above its own declaration, so a loop is possible: G109. @param {any} it @param {string[]} path @returns {any} */
  const item = (it, path) => {
    if (typeof it !== "string") return handle(it);
    const kind = /** @type {const} */ (["tabs", "split", "stack"]).find((k) => it in nodes[k]);
    if (!kind) return it;
    if (path.includes(it)) { problems.push({ code: "G109", message: `the layout node '${it}' holds itself: ${[...path.slice(path.indexOf(it)), it].join(" holds ")}`, target: "show:0", fix: "a node holds views and other nodes, never itself" }); return "text"; }
    const inside = (/** @type {any[]} */ list) => list.map((x) => item(x, [...path, it]));
    if (kind === "tabs") return tabs(...inside(nodes.tabs[it]));
    if (kind === "stack") return stack(...inside(nodes.stack[it]));
    const [direction, fractions, items] = nodes.split[it];
    return split(direction, fractions, ...inside(items));
  };
  // kit/compose judges a whole layout at its one .show call; the node that lists a view is where its mistake is written
  /** @type {Map<string, string>} */
  const listedAt = new Map();
  for (const kind of /** @type {const} */ (["tabs", "split", "stack"])) Object.values(nodes[kind]).forEach((v, i) => {
    for (const it of kind === "split" ? v[2] : v) if (typeof it !== "string" && "part" in it && !listedAt.has(`${it.part}.${it.name}`)) listedAt.set(`${it.part}.${it.name}`, `${kind}#${i}:${kind === "split" ? 3 : 1}`);
  });
  const shown = at("show:0");
  /** @param {any} d */
  const placed = (d) => {
    const view = d.loc?.start?.line === shown?.loc.start?.line ? /(\w+)\.view\.(\w+)/.exec(d.message) ?? /part '(\w+)' \([^)]*\) has no view '(\w+)'/.exec(d.message) : null;
    const node = view && listedAt.get(`${view[1]}.${view[2]}`);
    return (node && at(node)?.loc) || d.loc;
  };
  if (record.show !== undefined) placedAt(at("show:0"), () => composition.show(item(record.show, [])));
  problems.push(...clockProblems(record, parts, options));
  const line = (/** @type {any} */ loc) => loc?.start?.line ?? loc?.line ?? 0;
  const diagnostics = [
    ...problems.map((p) => ({ severity: "error", ...p, file: at(p.target)?.file, line: line(at(p.target)?.loc) })),
    ...composition.check(options).map((/** @type {any} */ d) => ({ ...d, message: spoken(d.message), fix: spoken(d.fix), line: line(placed(d)) })),
  ];
  const ok = !diagnostics.some((/** @type {any} */ d) => d.severity === "error");
  return { composition, diagnostics, composed: ok ? composition.build(options) : null, plan: ok ? composition.plan(options) : [] };
}

/**
 * The clock source the view contract draft designed ("Clocks"): the Program declares it, and the parts' runtimes must
 * agree. "none" with a part that ticks or steps on frames, and "audio" (no audio runner exists), are refused. The
 * check needs each part's runtime, which no Grammar check can see.
 * @param {Record<string, any>} record @param {Map<string, any>} parts @param {Record<string, any>} options
 */
function clockProblems(record, parts, options) {
  const target = "clock:0";
  const clock = record.clock ?? "display";
  if (clock === "audio") return [{ code: "G202", message: "the audio clock is designed, not built (the view contract draft, \"Clocks\")", target, fix: '.clock("display")' }];
  if (clock !== "none") return [];
  const found = [];
  for (const [n, b] of parts) {
    const runtime = (options.runtimes ?? []).find((/** @type {any} */ r) => r.dialect.name === b.out["?"].dialect);
    if (!runtime) continue;
    let built;
    try { built = b.build(options.build); } catch { continue; }
    const c = clockOf(runtime, built);
    if (c.ok && c.clock.kind !== "demand") found.push({ code: "G201", message: `the workbench declares no clock, and part '${n}' steps on a ${c.clock.kind} clock`, target, fix: '.clock("display"), or a package whose runtime says clock: () => ({ demand: true })' });
  }
  return found;
}
