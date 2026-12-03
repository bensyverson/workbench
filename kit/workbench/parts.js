// The parts of a workbench as its check reads them: each held Program as plain data, from `ctx.programs` (what a
// language offers another) and the kit-only read (what only the run needs); and a handle, as the record keeps it, read
// as the end of a wire or an edge. The kit's own diagnostics have judged a handle that names nothing already (B003,
// B004), so such an end is null here and nothing more is said of it.

import { held, holdsSame } from "../define/held.js";
import { isKitValue } from "../define/programs.js";
import { paramSeam } from "../define/handles.js";
import { isPlainObject } from "../define/tags.js";
import { didYouMean } from "../define/codes.js";
import { GENERATED_VIEWS } from "../define/ui/layout.js";
import { parseSeam } from "../seam/index.js";
import { inputName, portName } from "./members.js";
import { PAGE, isScoped, pageControlFor, scopedName, scopedOf, sharesName, pagePorts } from "./page.js";
import { atPart } from "./report.js";
import { isWorkbench } from "./composed.js";

/** @import { Seam } from "../seam/seam.js" */
/** @import { Box, Edge } from "../seam/frames.js" */
/** @import { Runtime } from "../define/runtime.js" */
/** @import { Report, At, Sides } from "./report.js" */
/** @import { Side } from "./types.js" */

/** @typedef {{ name: string, seam: Seam, seamText: string, required?: boolean, default?: unknown, delivery?: any, declared?: true, of?: { port: string, member: string }, to?: import("./members.js").To }} Port */
/** @typedef {{ family: "each" | "to", members: Record<string, { to?: import("./members.js").To }> }} Family */
/**
 * One part: `ports` holds the Dialect's ports and one port per family member, `<port>.<member>`.
 * @typedef {{ name: string, dialectName: string, version?: string, record: Record<string, any>, ui: any, runtime: Runtime | null, ports: { in: Record<string, Port>, out: Record<string, Port> }, families: { in: Record<string, Family>, out: Record<string, Family> }, frames: Record<string, { dims: number }>, extents: Record<string, Box>, edges: Array<{ from: string, to: string, edge: Edge }>, params: Record<string, unknown>, at: At | undefined }} Part
 */
/** A wire's or an edge's end: its part, side and name (a family member's is `<port>.<member>`), and how messages write it; a page end's `spelled` is the Control name the call wrote, and `framed` the part whose frames its seam names, when it is not `part`. @typedef {{ part: Part, side: "out" | "in" | "param" | "frame", name: string, spelled?: string, of?: { port: string, member: string }, framed?: Part, text: string }} End */

/** A plain copy of what a check was handed: a read by a name that is not there is refused there, and not here. @param {any} v @returns {any} */
function plain(v) {
  if (Array.isArray(v)) return v.map(plain);
  if (v === null || typeof v !== "object") return v;
  return Object.fromEntries(Object.keys(v).map((k) => [k, plain(v[k])]));
}

/** One side's ports and families, a family's members as ports of their own. @param {Record<string, any>} side */
function sideOf(side) {
  /** @type {Record<string, Port>} */
  const ports = {};
  /** @type {Record<string, Family>} */
  const families = {};
  const port = (/** @type {string} */ name, /** @type {any} */ p, /** @type {Record<string, unknown>} */ more = {}) => {
    const parsed = /** @type {{ ok: true, type: Seam }} */ (parseSeam(p.seam));
    ports[name] = /** @type {Port} */ ({ name, seam: parsed.type, seamText: p.seam, ...("required" in p ? { required: p.required } : {}), ...("default" in p ? { default: p.default } : {}), ...("delivery" in p ? { delivery: p.delivery } : {}), ...("value" in p ? { declared: true } : {}), ...more });
  };
  for (const [n, p] of Object.entries(side)) {
    if (!("members" in p)) { port(n, p); continue; }
    families[n] = { family: p.family, members: Object.fromEntries(Object.entries(p.members).map(([m, x]) => [m, /** @type {any} */ (x).to ? { to: /** @type {any} */ (x).to } : {}])) };
    for (const [m, x] of Object.entries(p.members)) port(portName(n, m), x, { of: { port: n, member: m }, ...(families[n].members[m]) });
  }
  return { ports, families };
}

/**
 * Every part, by name, in the order of the `.part` calls. A part named `page` or as a generated view is, and a part
 * that is itself a workbench, is refused (S102) and left out.
 * @param {Record<string, any>} record  the workbench's @param {any} ctx @param {Report} report
 * @returns {Map<string, Part>}
 */
export function readParts(record, ctx, report) {
  const offered = ctx.programs;
  const kit = held(ctx);
  /** @type {Map<string, Part>} */
  const parts = new Map();
  for (const name of Object.keys(record.part ?? {})) {
    if (!Object.hasOwn(kit, name)) continue;
    if (name === PAGE) { report.error(atPart(name), "S102", `.part(${name}): '${PAGE}' is the built-in page's name (page.out.<control>), so no part takes it`, `rename the Program: ${record.part[name].dialect}("<name>")`); continue; }
    if (GENERATED_VIEWS.includes(name)) { report.error(atPart(name), "S102", `.part(${name}): '${name}' is a generated view's name in the page tree, so a part of that name could not be told from it`, `rename the Program: ${record.part[name].dialect}("<name>")`); continue; }
    const mine = kit[name];
    if (isWorkbench(mine.record)) { report.error(atPart(name), "S102", `.part(${name}): '${name}' is a workbench, and a workbench is no part of another: nesting is not built`, "hand .part each of its parts, and write its wires in this workbench"); continue; }
    const p = plain(offered[name]);
    const ins = sideOf(p.in), outs = sideOf(p.out);
    parts.set(name, {
      name, dialectName: p.dialect, ...(mine.version ? { version: mine.version } : {}), record: mine.record, ui: mine.ui, runtime: mine.runtime,
      ports: { in: ins.ports, out: outs.ports }, families: { in: ins.families, out: outs.families },
      frames: Object.fromEntries(Object.entries(p.frame).map(([n, f]) => [n, { dims: /** @type {any} */ (f).dims }])),
      extents: Object.fromEntries(Object.entries(p.frame).flatMap(([n, f]) => ("extent" in /** @type {any} */ (f) ? [[n, /** @type {any} */ (f).extent]] : []))),
      edges: p.edges.map((/** @type {any} */ e) => ({ from: e.from, to: e.to, edge: { scale: e.scale, offset: e.offset } })),
      params: p.param, at: atPart(name),
    });
  }
  return parts;
}

/** The page as a part, with the Controls the parts declare as its outputs. @param {Record<string, any>} controls @returns {Part & { controls: Record<string, any> }} */
export const pagePart = (controls) => ({
  name: PAGE, dialectName: PAGE, record: { name: PAGE }, ui: null, runtime: null, controls,
  ports: { in: {}, out: /** @type {any} */ (pagePorts(controls)) }, families: { in: {}, out: {} }, frames: {}, extents: {}, edges: [], params: {}, at: undefined,
});

/** A part's side of a diagnostic, with no port. @param {Part} p @returns {Side} */
export const partSide = (p) => ({ part: p.name, dialect: p.dialectName, ...(p.version ? { version: p.version } : {}) });

/** An end's side of a diagnostic. @param {End} e @returns {Side} */
export function sideOfEnd(e) {
  const p = partSide(e.part);
  if (e.side === "frame") return { ...p, frame: e.name, dims: e.part.frames[e.name].dims };
  const seam = e.side === "param" ? paramSeam(e.part.params[e.name]) : e.part.ports[e.side][e.name].seamText;
  return { ...p, port: `${e.side}.${e.name}`, ...(seam ? { seam } : {}) };
}

/** A handle as the record keeps it: `{ part, side, name, member?, family? }`; null for anything else. @param {unknown} v @returns {{ part: string, side: string, name: string, member?: string, family?: boolean } | null} */
export const handleForm = (v) => (!isKitValue(v) && isPlainObject(v) && typeof v.part === "string" && typeof v.side === "string" && typeof v.name === "string" ? /** @type {any} */ (v) : null);

/** A page Control as a wire's producer names it, `{ control }`; null for anything else. @param {unknown} v @returns {string | null} */
export const controlForm = (v) => (!isKitValue(v) && isPlainObject(v) && typeof v.control === "string" && Object.keys(v).length === 1 ? v.control : null);

/** A handle form as messages write it. @param {{ part: string, side: string, name: string, member?: string }} h */
export const formText = (h) => `${h.part}.${h.side}.${h.name}${h.member !== undefined ? `.${h.member}` : ""}`;

/**
 * What reads the ends of a workbench's calls.
 * @param {Map<string, Part>} parts @param {Record<string, any>} controls  the page's @param {any} ctx @param {Report} report
 */
export function createEnds(parts, controls, ctx, report) {
  const page = pagePart(controls);

  /**
   * The end a handle form names among the side `want`, or null: nothing of it to judge, since the kit said it already,
   * or after a diagnostic of this one.
   * @param {unknown} v @param {string[]} want @param {At} at @param {string} call
   * @returns {End | null}
   */
  function end(v, want, at, call) {
    const h = handleForm(v);
    const p = h && parts.get(h.part);
    if (!h || !p || h.family || !want.includes(h.side)) return null;
    const side = /** @type {End["side"]} */ (h.side);
    const name = h.member !== undefined ? portName(h.name, h.member) : h.name;
    const has = side === "frame" ? p.frames : side === "param" ? p.params : p.ports[side];
    if (!Object.hasOwn(has, name)) return null;
    const of = h.member !== undefined ? { port: h.name, member: h.member } : undefined;
    const to = of && /** @type {Port} */ (/** @type {any} */ (has)[name]).to;
    if (to && !holdsSame(ctx, p.name, to.part)) {
      const twin = parts.has(to.part);
      report.error(at, "B003", `${call}: ${formText(h)} names ${to.part}.in.${inputName(to)}, and '${to.part}' is not a part of this workbench${twin ? ` (the part of that name is another Program than the one '${p.name}' holds)` : ""}: every Program a member names is a part`, twin ? `hand .part and '${p.name}' the same Program: .part(${to.part}) with the value '${p.name}' was given` : `add the Program '${p.name}' holds: .part(${to.part})`);
      return null;
    }
    return { part: p, side, name, ...(of ? { of } : {}), text: formText(h) };
  }

  /**
   * Says why `page.out["<part>.<control>"]` names no Control, when `<part>` is a part: it declares none of the name,
   * or a part-local one, which has no input to wire from. False when this is neither.
   * @param {string} name @param {At} at @param {string} call
   */
  function saidOfPart(name, at, call) {
    const dot = name.indexOf(".");
    const p = dot < 0 ? undefined : parts.get(name.slice(0, dot));
    if (!p) return false;
    const control = name.slice(dot + 1);
    const declared = /** @type {Record<string, any>} */ (p.ui?.controls ?? {});
    const none = `${call}: the page has no Control '${name}': part '${p.name}' (${p.dialectName})`;
    if (Object.hasOwn(declared, control)) {
      if (!declared[control].local) return false;
      report.error(at, "S111", `${none} declares '${control}', which writes ${declared[control].decl.to} and plays no input, so nothing wires from it`, `remove the wire: the person plays '${control}' without one`);
      return true;
    }
    const others = [...parts.values()].filter((q) => q.ui?.controls?.[control] && !q.ui.controls[control].local && !sharesName(controls, q.name, control)).map((q) => `page.out[${JSON.stringify(scopedName(q.name, control))}]`);
    if (Object.hasOwn(controls, control)) others.push(`page.out.${control}`);
    const has = Object.keys(declared);
    const declare = `declare it in the UI of ${p.name}'s package: controls: { ${control}: { kind: <kind> } }`;
    report.error(at, "S111", `${none} declares no Control '${control}'.${didYouMean(control, has)} Its Controls: ${has.length ? has.join(", ") : "none"}`, others.length ? `name a Control there is: ${others.join(" or ")}, or ${declare}` : declare);
    return true;
  }

  /**
   * A wire's producer: an output, or a page Control. `page.out.<control>` into a part that has that Control as its own
   * (keyed, with `to`, a record Control, automatic, or named by its own page name) is that part's, but for a shared
   * name wired into another input (`pageControlFor`).
   * @param {unknown} v @param {string | null} consumer  the part the wire feeds @param {At} at @param {string} call
   * @param {string | null} [input]  the input it feeds
   * @returns {End | null}
   */
  function producer(v, consumer, at, call, input = null) {
    const control = controlForm(v);
    if (control === null) return end(v, ["out"], at, call);
    const n = pageControlFor(controls, control, consumer, input);
    if (n !== null) {
      // a record Control's record is its own part's input's, so the frames it names are that part's: the page has none
      const framed = controls[n].kind === "record" ? parts.get(/** @type {string} */ (controls[n].part)) : undefined;
      return { part: page, side: "out", name: n, spelled: control, text: `${PAGE}.out.${n}`, ...(framed ? { framed } : {}) };
    }
    const scoped = scopedOf(controls, control);
    // a part whose input is hidden or fed by a part has no Control until a wire takes one by its own name
    const declaring = [...parts.values()].filter((p) => p.ui?.controls?.[control] && !p.ui.controls[control].local);
    const own = scoped.length ? scoped : declaring.map((p) => scopedName(p.name, control));
    if (own.length) {
      const why = scoped.length ? `${scoped.map((s) => `'${s}'`).join(" and ")} ${scoped.length === 1 ? "is" : "are"} each one part's own (a Control no wire shares, or its own copy of a shared one)` : "every input a Control of that name plays is hidden or fed by a part";
      const sharer = declaring.find((p) => !isScoped(p.ui.controls[control].decl));
      const share = sharer ? `; or share one: also write .wire(page.out.${control}, ${sharer.name}.in.${sharer.ui.controls[control].input}), in place of any .hide or wire already on that input` : "";
      report.error(at, "S111", `${call}: the page has no Control '${control}' for this wire: ${why}, and page.out.${control} names one only in a wire into a part that declares it, or once a part shares it`, `wire a part's own by its page name: ${own.map((s) => `page.out[${JSON.stringify(s)}]`).join(" or ")}${share}`);
      return null;
    }
    if (saidOfPart(control, at, call)) return null;
    // listed from the declarations, since which Controls are on the page depends on the wires, this one among them
    const dotted = control.includes(".");
    const has = [...new Set([...parts.values()].flatMap((p) => Object.entries(/** @type {Record<string, any>} */ (p.ui?.controls ?? {})).filter(([, c]) => !c.local).map(([n]) => (dotted ? scopedName(p.name, n) : n))))];
    const declare = `declare it in the UI of a part's package: controls: { ${control}: { kind: <kind> } }`;
    const spelled = has.map((n) => (dotted ? `page.out[${JSON.stringify(n)}]` : `page.out.${n}`));
    report.error(at, "S111", `${call}: the page has no Control '${control}'.${didYouMean(control, has)} Its Controls: ${has.length ? has.join(", ") : "none"}`, has.length ? `use one of: ${spelled.join(", ")}, or ${declare}` : declare);
    return null;
  }

  /** The sides of a diagnostic about two ends, as far as they are known. @param {End | null} a @param {End | null} b @returns {Sides} */
  const sides = (a, b) => ({ ...(a ? { from: sideOfEnd(a) } : {}), ...(b ? { to: sideOfEnd(b) } : {}) });

  return { end, producer, sides, page };
}
