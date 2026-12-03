// The workbench Grammar's root check: the analysis of a workbench. It reads the parts (parts.js), the page's Controls,
// the frame graph (frames.js), each wire (wire-check.js, cover.js), the wires together and the clock (whole.js) and
// what the page shows (place.js), says every diagnostic at its call, and keeps the composed record and the plan beside
// the record that is built (composed.js reads them).

import { keepBeside, checkedProgram, isStray } from "../define/held.js";
import { aloneOf } from "./alone.js";
import { printValue } from "../seam/index.js";
import { CLOCK_DEFAULT, isClock } from "./clock.js";
import { viewControls } from "./view-controls.js";
import { PAGE, isScoped, pageControls, scopedName } from "./page.js";
import { readParts, createEnds, handleForm, controlForm } from "./parts.js";
import { frameGraph } from "./frames.js";
import { createWires } from "./wire-check.js";
import { cover } from "./cover.js";
import { requiredInputs, loops, timing, isStill } from "./whole.js";
import { shown } from "./place.js";
import { reportOf, atCall, atPart } from "./report.js";

/** @import { Options, Wire } from "./wire-check.js" */
/** @import { Composed, PlacedNode } from "./types.js" */

/** A workbench's name is an address (`lab:<name>#…`). */
const WORKBENCH_NAME = /^[a-z][a-z0-9-]*$/;

/**
 * A wire's options filled in; null when they did not fit their shape, which the kit said (B004).
 * @param {unknown} written @param {(shape: string, value: unknown) => boolean} shaped @returns {Options | null}
 */
function optionsOf(written, shaped) {
  if (written === undefined) return { rename: {}, set: {}, delay: false, overflow: null };
  if (!shaped("wireOptions", written)) return null;
  const o = /** @type {Record<string, any>} */ (written);
  return { rename: { ...(o.rename ?? {}) }, set: { ...(o.set ?? {}) }, delay: o.delay === true, overflow: o.overflow ?? null };
}

/**
 * A wire into an input the part lacks is B003 already, so S120 must not offer the wire just tried: from a page Control,
 * of that Control's input; from a part's output, of any, since which input was meant is not known. A Control's input is
 * an Event, never required, so this says nothing of S113.
 * @param {import("./parts.js").Part} part @param {string | null} control  the page Control the wire is from
 * @param {Set<string>} attempted
 */
function mistaken(part, control, attempted) {
  for (const [n, c] of Object.entries(/** @type {Record<string, any>} */ (part.ui?.controls ?? {}))) {
    if (control === null || control === n || control === `${part.name}.${n}`) attempted.add(`${part.name}.${c.input}`);
  }
}

/**
 * @param {Record<string, any>} record  the workbench's @param {any} ctx
 * @param {(shape: string, value: unknown) => boolean} shaped  whether a value fits one of the Grammar's named shapes
 */
export function checkWorkbench(record, ctx, shaped) {
  const report = reportOf(record, ctx);
  const name = record.name;
  if (!WORKBENCH_NAME.test(name)) report.error(undefined, "S102", `workbench(${JSON.stringify(name)}): a workbench's name is lowercase letters, digits and -, since it is an address`, 'workbench("<name>")');

  const parts = readParts(record, ctx, report);
  const withUI = [...parts.values()].filter((p) => p.ui).map((p) => ({ name: p.name, dialectName: p.dialectName, ui: p.ui }));
  // read from every wire before any is judged, so the order of the calls decides nothing
  const named = new Set(/** @type {unknown[][]} */ (record.wire ?? []).flatMap((args) => controlForm(args[0]) ?? []));
  const { controls, clashes, sharedKeys } = pageControls(withUI, named);
  for (const c of clashes) report.error(atPart(c.second.part), "S119", `the Control '${c.name}' is declared by part '${c.first.part}' (${c.first.dialect}) as ${JSON.stringify(c.first.decl)} and by part '${c.second.part}' (${c.second.dialect}) as ${JSON.stringify(c.second.decl)}: one name is one Control on the page, so two parts may share it only with equal declarations (a keyed one, or one with to, would be each part's own)`, `give one part its own copy: .wire(page.out[${JSON.stringify(scopedName(c.second.part, c.name))}], ${c.second.part}.in.${c.name}); or rename one part's Control (and its Event input), or make the two declarations equal`);
  for (const k of sharedKeys) {
    const copy = k.controls.some((n) => named.has(n) && !isScoped(controls[n].decl));
    report.warn(undefined, "S121", `the key ${k.code} is bound by two Controls, '${k.controls[0]}' and '${k.controls[1]}': one keyboard has one meaning per key, so '${k.controls[0]}', declared first, takes it`, copy ? "the Control of the part handed to .part first is declared first: reorder the .part calls to give the other the key, or override the key map in the host" : `give '${k.controls[1]}' another code, or override the key map in the host`);
  }

  const ends = createEnds(parts, controls, ctx, report);

  const edges = /** @type {unknown[][]} */ (record.edge ?? []).flatMap((args, index) => {
    const at = atCall("edge", index);
    const a = ends.end(args[0], ["frame"], at, ".edge"), b = ends.end(args[1], ["frame"], at, ".edge");
    // an edge written with a stray handle joins nothing, as one that did not fit its shape: no wire across it is S251
    const sound = !isStray(args[0]) && !isStray(args[1]) && shaped("anyEdge", args[2]);
    return a && b ? [{ a, b, given: sound ? args[2] : undefined, index }] : [];
  });
  const frames = frameGraph(parts, edges, report);

  const { wires, join } = createWires(frames, report);
  /** The inputs some call wires, however the wire fared: a wire refused for its producer is that wire's problem, not a missing one. @type {Set<string>} */
  const attempted = new Set();
  /** Each member some `.wire` starts from. @type {Set<string>} */
  const wired = new Set();
  let hasPage = false;
  /** @type {unknown[][]} */ (record.wire ?? []).forEach((args, index) => {
    const at = atCall("wire", index);
    const source = handleForm(args[0]), target = handleForm(args[1]);
    if (controlForm(args[0]) !== null) hasPage = true;
    if (source?.member !== undefined && parts.has(source.part)) wired.add(`${source.part}.${source.name}.${source.member}`);
    const into = target?.side === "in" && !target.family ? parts.get(target.part) : undefined;
    if (into) {
      const input = `${target?.name}${target?.member !== undefined ? `.${target.member}` : ""}`;
      attempted.add(`${into.name}.${input}`);
      if (!Object.hasOwn(into.ports.in, input)) mistaken(into, controlForm(args[0]), attempted);
    }
    // refused already; what it was meant to wire counts as attempted above
    if (isStray(args[0]) || isStray(args[1])) return;
    const a = ends.producer(args[0], target?.part ?? null, at, ".wire");
    const b = ends.end(args[1], ["in", "param"], at, ".wire");
    if (target?.side === "param" && args[2] !== undefined) {
      report.error(at, "S102", `.wire(…, ${target.part}.param.${target.name}, …): a param wire takes no options: it sets the param to the output's value, between instants`, "remove the options", ends.sides(a, b));
      return;
    }
    const options = optionsOf(args[2], shaped);
    if (a && b && options) join(at, a, b, options);
  });

  const covered = cover(parts, ends, ctx, report, {
    wired,
    attempted,
    each: record.wireEach ?? [],
    left: record.leave ?? [],
    options: (args) => optionsOf(args[1], shaped),
  });
  for (const w of covered) join(w.at, w.from, w.to, w.options);

  const alone = aloneOf(checkedProgram(ctx));
  requiredInputs(parts, attempted, report, alone !== undefined);
  loops(parts, wires, report);
  timing(parts, wires, controls, isStill(record.clock), report);

  // a tree its shapes refused is B004 already, and holds nothing to read
  const { show, layout } = shaped("cell", record.show) ? shown(record.show, { parts, frames, report }) : { show: null, layout: null };
  keepBeside(ctx, composedFrom({ name, clock: isClock(record.clock) ? record.clock : CLOCK_DEFAULT, parts, page: hasPage ? ends.page : null, withUI, wires, frames: frames.frames, show, layout, alone }));
}

/**
 * The composed record and the plan: each wire that planned, as text.
 * @param {{ name: string, clock: Composed["clock"], parts: Map<string, import("./parts.js").Part>, page: ReturnType<typeof createEnds>["page"] | null, withUI: Array<{ name: string, ui: any }>, wires: Wire[], frames: Composed["frames"], show: string | null, layout: PlacedNode | null, alone: import("./alone.js").Alone | undefined }} w
 * @returns {{ composed: Composed, plan: string[] }}
 */
function composedFrom({ name, clock, parts, page, withUI, wires, frames, show, layout, alone }) {
  const live = wires.filter((w) => w.ok);
  const renamed = alone?.renamed;
  /** @type {Composed["parts"]} */
  const listed = [...parts.values()].map((p) => ({ name: p.name, ...(renamed?.part === p.name ? { program: renamed.program } : {}), dialect: p.dialectName, ...(p.version ? { version: p.version } : {}), record: p.record }));
  if (page) listed.unshift({ name: PAGE, dialect: PAGE, record: page.record, controls: Object.fromEntries(Object.entries(page.controls).map(([n, { parts: _, ...c }]) => [n, /** @type {any} */ (c)])) });
  /** @type {Composed} */
  const composed = {
    name,
    ...(alone ? { alone: true } : {}),
    clock,
    // only the page's wires play a Control
    viewControls: viewControls(withUI, page ? live.map((w) => ({ from: w.from.text, to: w.to.text })) : []),
    parts: listed,
    wires: live.map((w) => {
      // a param wire's `to` is `<part>.param.<name>`: kit/run applies it between instants
      const consumer = w.into === "in" ? w.to.part.ports.in[w.to.name] : null;
      return { from: w.from.text, to: w.to.text, ...(w.from.of ? { fromMember: w.from.of } : {}), ...(w.to.of ? { toMember: w.to.of } : {}), convert: w.convert.map(({ text: _, ...c }) => c), rename: w.rename, delay: w.delay, ...(w.overflow ? { overflow: w.overflow } : {}), dropped: w.dropped, ...(Object.keys(w.fill).length ? { fill: { ...w.fill } } : {}), ...(Object.keys(w.set).length ? { set: structuredClone(w.set) } : {}), ...(consumer?.delivery ? { delivery: consumer.delivery } : {}) };
    }),
    frames,
    show,
    ...(layout ? { layout } : {}),
  };
  const values = (/** @type {Record<string, unknown>} */ o) => Object.entries(o).map(([k, v]) => `${k} = ${printValue(/** @type {any} */ (v))}`).join(", ");
  const plan = live.map((w) => `${w.from.text} → ${w.to.text}: ${w.convert.map((c) => c.text).join("; ") || "unchanged"}${w.dropped.length ? `; drops ${w.dropped.join(", ")}` : ""}${Object.keys(w.fill).length ? `; fills ${values(w.fill)}` : ""}${Object.keys(w.set).length ? `; sets ${values(w.set)}` : ""}${w.into === "param" ? "; sets the param between instants" : ""}${w.delay ? "; delayed" : ""}${w.overflow ? `; overflow ${w.overflow}` : ""}`);
  return { composed, plan };
}

