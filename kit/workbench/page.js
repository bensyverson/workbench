// The page: a word of the workbench language, and the part the composed record lists for it. `page.out.<control>` is
// plain data, `{ control: "<control>" }`, taken where a wire's producer goes; the workbench check judges the name
// against the Controls the parts' UIs declare (the kit knows no Control of its own). A wire from it adds the page to
// the composed record's parts. The page has no step: kit/run delivers a page input in the log (a `control` input
// addressed to the part "page") to every wire from that Control at the input's own stamp. For queue sizing (S116) it
// counts as a frame part that sends each Control's `perFrame` records a display frame (`pageRuntimeFor`).

import { PAGE_NAME } from "../define/page-name.js";
import { parseSeam } from "../seam/index.js";
import { keyCodesOf } from "../define/ui/controls.js";

/** The page part's name and its Dialect's. */
export const PAGE = PAGE_NAME;

/**
 * Whether a composed part is the built-in page. No author's Dialect takes the name (kit/define's D007, a manifest's
 * K002), and the workbench check refuses a part of that name (S102).
 * @param {{ name: string, dialect: string }} part
 */
export const isPagePart = (part) => part.name === PAGE && part.dialect === PAGE;

/** The names a runtime or a test library probes on any object: they name no Control. */
const PROBED = new Set(["then", "toJSON", "constructor", "valueOf", "toString"]);

/** The page, as a workbench file names it: `page.out.<control>`, which is `{ control: "<control>" }`. */
export const page = Object.freeze({
  out: /** @type {Record<string, { readonly control: string }>} */ (new Proxy(Object.create(null), {
    get: (_, prop) => (typeof prop === "symbol" || PROBED.has(prop) ? undefined : Object.freeze({ control: prop })),
    set: () => false,
  })),
});

/**
 * One Control as the composed page records it: what kit/run checks a page input against (its seam), how its records
 * fold (state) or carry over (delta), and what a host builds its forms and key maps from (its declaration, with no
 * functions, so the record stays data). A part's own Control (keyed, with `to`, `record`, automatic, or its own copy
 * of a shared one) names the part that owns it and its declared name there (`part`, `control`); its page name is `<part>.<control>`.
 * @typedef {{ kind: string, seam: string, records: "state" | "delta", perFrame: number, latency?: string, keyed?: true, part?: string, control?: string, decl: Record<string, any> }} PageControl
 */

/**
 * The page Control `page.out.<name>` names when it feeds `consumer`: the consumer's own Control of that name
 * when it has one (its own wins over a shared Control of the name, which then reaches only the parts that share
 * it), else the name itself (a shared Control, or a scoped one spelled out as `page.out["<part>.<control>"]`), else
 * null. One exception: a wire into another input than the Control's own, from a part that shares the name too, is the
 * shared one, since the part's own is then only what the page plays into its own input by itself (`pageControls`).
 * @param {Record<string, PageControl & { parts?: Array<{ part: string }> }>} controls @param {string} name
 * @param {string | null} consumer  the part the wire feeds @param {string | null} [input]  the input it feeds
 */
export function pageControlFor(controls, name, consumer, input = null) {
  if (consumer !== null) {
    const own = scopedName(consumer, name);
    if (Object.hasOwn(controls, own) && controls[own].control === name) {
      const also = input !== null && input !== name && Object.hasOwn(controls, name) && controls[name].parts?.some((p) => p.part === consumer);
      return also ? name : own;
    }
  }
  return Object.hasOwn(controls, name) ? name : null;
}

/**
 * Whether the part takes the shared Control of this name as well as its own. A message must then offer no wire naming
 * the part's own by its page name: once it is named, every bare use of the name by that part means the own one.
 * @param {Record<string, { parts?: Array<{ part: string }> }>} controls  the page's @param {string} part @param {string} control  the declared name
 */
export const sharesName = (controls, part, control) => controls[control]?.parts?.some((p) => p.part === part) === true;

/** The scoped Controls declared under one name, by page name. @param {Record<string, PageControl>} controls @param {string} name */
export const scopedOf = (controls, name) => Object.keys(controls).filter((k) => controls[k].control === name);

/** A declaration as plain data: its functions (an `each`) left out. @param {unknown} decl */
const dataOf = (decl) => JSON.parse(JSON.stringify(decl, (_k, v) => (typeof v === "function" ? undefined : v)));

/**
 * The page's runtime, for queue sizing only (kit/run never steps the page): a frame part that sends each Control's
 * perFrame records a display frame.
 * @param {Record<string, { perFrame: number }>} controls
 */
export const pageRuntimeFor = (controls) => /** @type {any} */ ({
  dialect: { name: PAGE },
  clock: () => ({ frame: true }),
  events: { out: Object.fromEntries(Object.entries(controls).map(([n, c]) => [n, c.perFrame])), in: {} },
});

/**
 * Whether a declared Control belongs to its part (Ben's ruling of 2026-11-27, leaf ZNpW0f): a keyed one (`each`),
 * whose instances come from its own part's record, one with `to`, whose target is an address in its own part's
 * Program, and a `record` one, whose record is its own part's input's, in that part's frames. Each means something only for the part that declares it, so two instances of one package each keep
 * theirs. Any other Control is the part's own too unless a written wire shares it by name.
 * @param {{ each?: unknown, to?: unknown, kind?: unknown }} decl
 */
export const isScoped = (decl) => decl.each !== undefined || decl.to !== undefined || decl.kind === "record";

/** A part's own Control's name on the page: `<part>.<control>`. @param {string} part @param {string} control */
export const scopedName = (part, control) => `${part}.${control}`;

/**
 * What takes a part's Controls from the page: `named`, the page names the wires take as producers; `written`,
 * `<control> <part>` for each wire from the page into a real input of the part; `auto`, the page names the page plays
 * on its own (auto-wire.js).
 * @typedef {{ named: ReadonlySet<string>, written: ReadonlyMap<string, string[]>, auto: ReadonlySet<string> }} Taken
 */

/**
 * The page's Controls from the parts' UIs: each Control with an Event input that something takes, with the parts that
 * declare it. A part's own, named `<part>.<control>`, is a scoped one (`isScoped`), one whose own name a wire takes,
 * or one played automatically; it never clashes. A Control is shared, named by its declared name, by the parts a
 * written wire takes it into, and their declarations must be equal data; any other pair is a clash (S119). A part
 * whose own is only automatic, and that a written wire takes the name into (so into another input), has both: its
 * own, and a share. A Control nothing takes is not on the page, so it holds no key. Keys two different Controls bind
 * are S121's or S129's.
 * @param {Array<{ name: string, dialectName: string, ui: any }>} parts  the parts with a UI, in the order of their `.part` calls
 * @param {Taken} taken
 */
export function pageControls(parts, { named, written, auto }) {
  /** @type {Record<string, PageControl & { parts: Array<{ part: string, input: string }> }>} */
  const controls = {};
  /** @type {Array<{ name: string, first: { part: string, dialect: string, decl: unknown }, second: { part: string, dialect: string, decl: unknown } }>} */
  const clashes = [];
  /** @type {Map<string, { part: string, dialect: string, decl: unknown }>} */
  const firstBy = new Map();
  /** One part's Control on the page, as its own or as a share of the name. @param {{ name: string, dialectName: string }} p @param {string} n @param {any} c @param {boolean} scoped */
  const take = (p, n, c, scoped) => {
    const decl = dataOf(c.decl);
    const key = scoped ? scopedName(p.name, n) : n;
    const had = controls[key];
    if (had) {
      const first = /** @type {{ part: string, dialect: string, decl: unknown }} */ (firstBy.get(key));
      if (JSON.stringify(canonical(decl)) !== JSON.stringify(canonical(had.decl))) clashes.push({ name: n, first, second: { part: p.name, dialect: p.dialectName, decl } });
      else had.parts.push({ part: p.name, input: n });
      return;
    }
    firstBy.set(key, { part: p.name, dialect: p.dialectName, decl });
    controls[key] = /** @type {any} */ ({ kind: c.kind, seam: c.seam, records: c.records, perFrame: c.perFrame, ...(c.latency ? { latency: c.latency } : {}), ...(c.keyed ? { keyed: true } : {}), ...(scoped ? { part: p.name, control: n } : {}), decl, parts: [{ part: p.name, input: n }] });
  };
  for (const p of parts) {
    for (const [n, c] of Object.entries(/** @type {Record<string, any>} */ (p.ui.controls ?? {}))) {
      if (c.local) continue;
      const own = scopedName(p.name, n);
      if (!auto.has(own) && !named.has(own) && !written.has(`${n} ${p.name}`)) continue;
      const scoped = isScoped(c.decl) || auto.has(own) || named.has(own);
      take(p, n, c, scoped);
      if (auto.has(own) && !isScoped(c.decl) && !named.has(own) && written.has(`${n} ${p.name}`)) take(p, n, c, false);
    }
  }
  /** @type {Array<{ code: string, controls: string[] }>} */
  const sharedKeys = [];
  /** @type {Map<string, string>} */
  const byCode = new Map();
  for (const [n, c] of Object.entries(controls)) {
    for (const { code } of keyCodesOf(c.decl)) {
      const owner = byCode.get(code);
      if (owner === undefined) byCode.set(code, n);
      else if (owner !== n && !sharedKeys.some((s) => s.code === code && s.controls.includes(n))) sharedKeys.push({ code, controls: [owner, n] });
    }
  }
  return { controls, clashes, sharedKeys };
}

/** A value with its object keys sorted, for a canonical comparison. @param {unknown} v @returns {unknown} */
function canonical(v) {
  if (Array.isArray(v)) return v.map(canonical);
  if (v !== null && typeof v === "object") return Object.fromEntries(Object.keys(v).sort().map((k) => [k, canonical(/** @type {any} */ (v)[k])]));
  return v;
}

/**
 * The page's outputs as ports: one Event output per Control.
 * @param {Record<string, PageControl>} controls
 */
export function pagePorts(controls) {
  return Object.fromEntries(Object.entries(controls).map(([n, c]) => [n, { name: n, seam: /** @type {any} */ (parseSeam(c.seam)).type, seamText: c.seam }]));
}
