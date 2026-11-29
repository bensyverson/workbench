// The render check: a view's `render` called on the snapshots of a real run, with no browser. It fails, naming the
// view and what to fix, on a throw (W001), a result that is not a string (W002), markup that is not well formed
// (W003), an enabled Grip with no handle (W004), a gesture attribute naming what the part does not declare (W005), a
// render that is not pure (W006), and gesture attributes or framed markup the shell cannot use (W007). What it cannot
// see: pixels. A view whose markup is sound and whose picture is wrong passes.

import { parseMarkup } from "./markup.js";
import { gesturesOf } from "./gestures.js";
import { land } from "./land.js";
import { parseSeam } from "../seam/index.js";
import { TEXT_MAX } from "../run/control-input.js";

/** @typedef {{ code: string, severity: "error", message: string, fix: string }} ViewDiagnostic */
/** @typedef {{ min: number, max: number } | { maxLength: number }} Limit  what the host holds a Control's `value` to: a number's range, or a text's length in code points */
/** @typedef {{ grips: string[], controls: Record<string, string[]>, params: string[], limits?: Record<string, Limit> }} Declared  a part's Grips, each Control's record fields, its params, and each number or text Control's limit */

/**
 * What a part declares that a gesture attribute may name: its UI's Grips, each of its Controls with its record's
 * fields (from the Control's seam), and its Program's params.
 * @param {any} ui  the part's UI (kit/define's defineUI value), or null @param {any} record  the part's record
 * @returns {Declared}
 */
export function declaredOf(ui, record) {
  /** @type {Record<string, string[]>} */
  const controls = {};
  /** @type {Record<string, Limit>} */
  const limits = {};
  for (const [name, c] of Object.entries(/** @type {Record<string, any>} */ (ui?.controls ?? {}))) {
    const seam = typeof c?.seam === "string" ? parseSeam(c.seam) : null;
    const of = seam && seam.ok ? /** @type {any} */ (seam.type).of : null;
    controls[name] = of?.kind === "record" ? Object.keys(of.fields) : [];
    const decl = c?.decl ?? c ?? {};
    if (c?.kind === "number" && typeof decl.min === "number" && typeof decl.max === "number") limits[name] = { min: decl.min, max: decl.max };
    if (c?.kind === "text") limits[name] = { maxLength: typeof decl.max === "number" ? decl.max : TEXT_MAX };
  }
  return { grips: Object.keys(ui?.grips ?? {}), controls, params: Object.keys(record?.params ?? {}), limits };
}

/** The closest of `names` to `name`, as a hint. @param {string} name @param {string[]} names */
function didYouMean(name, names) {
  /** @param {string} a @param {string} b */
  const distance = (a, b) => {
    let row = Array.from({ length: b.length + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) {
      const next = [i];
      for (let j = 1; j <= b.length; j++) next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
      row = next;
    }
    return row[b.length];
  };
  const best = names.map((n) => ({ n, d: distance(name, n) })).sort((a, b) => a.d - b.d)[0];
  return best && best.d <= Math.max(1, Math.floor(name.length / 2)) ? ` Did you mean '${best.n}'?` : "";
}
/** @param {string[]} names */
const listed = (names) => (names.length ? names.join(", ") : "none");

/**
 * Checks one view's render against snapshots of a run. A problem that repeats on every snapshot is said once.
 * @param {{ view: string, render: unknown, snapshots: any[], declared: Declared }} o  `view` as a diagnostic names it (`<part>.view.<view>`)
 * @returns {ViewDiagnostic[]}
 */
export function checkRender(o) {
  const { view, declared } = o;
  /** @type {ViewDiagnostic[]} */
  const found = [];
  const said = new Set();
  /** @param {string} code @param {string} key  what makes this problem the same one @param {string} message @param {string} fix */
  const add = (code, key, message, fix) => { if (said.has(`${code} ${key}`)) return; said.add(`${code} ${key}`); found.push({ code, severity: "error", message, fix }); };
  const render = o.render;
  if (typeof render !== "function") {
    add("W008", "", `${view}'s module has no render export that is a function`, "export function render(snapshot) { return `<markup>`; }");
    return found;
  }
  for (const snapshot of o.snapshots) {
    /** @type {unknown} */
    let text;
    try { text = render(snapshot); } catch (e) {
      const m = e instanceof Error ? e.message : String(e);
      add("W001", m, `${view}'s render threw at T = ${snapshot?.T}: ${m}`, "render is total: guard what may be empty (a list with no items, a read that is { error }, a null frame) and return markup for every state");
      continue;
    }
    if (typeof text !== "string") {
      const what = text === null ? "null" : Array.isArray(text) ? "an array" : typeof text === "object" ? "an object" : typeof text === "undefined" ? "undefined" : `a ${typeof text}`;
      add("W002", what, `${view}'s render returned ${what}, not a string`, "return the markup as one string: `<svg> … </svg>`");
      continue;
    }
    /** @type {unknown} */
    let again;
    try { again = render(snapshot); } catch { again = null; }
    if (again !== text) add("W006", "", `${view}'s render is not pure: the same snapshot (T = ${snapshot?.T}) gave different markup twice`, "compute the markup from the snapshot alone: no clock, no random number, no counter or cache outside the function");
    const parsed = parseMarkup(text);
    if (!parsed.ok) {
      add("W003", parsed.message, `${view}'s markup is not well formed at line ${parsed.line}, column ${parsed.column}: ${parsed.message}`, "close every tag (<input …/>), quote every attribute's value, and write < and & in text as &lt; and &amp;");
      continue;
    }
    const { gestures, problems } = gesturesOf(parsed.nodes);
    for (const p of [...problems, ...land(parsed.nodes, snapshot?.frame?.extent ?? null).problems]) add("W007", p.message, `${view}: ${p.message}`, p.fix);
    for (const g of gestures) names(g);
    for (const grip of /** @type {any[]} */ (snapshot?.grips ?? [])) {
      if (grip.disabled || gestures.some((g) => g.kind === "grip" && g.grip === grip.id && g.index === grip.index)) continue;
      add("W004", `${grip.id} ${grip.index}`, `the Grip ${grip.id} [${grip.index}] is enabled in the snapshot at T = ${snapshot.T}, and no element of ${view}'s markup is its handle`,
        `draw one for each of snapshot.grips: <circle wb-grip="${grip.id}" wb-index="${grip.index}" wb-at="${grip.at?.[0]} ${grip.at?.[1]}" r="<pixels>"/>`);
    }
  }
  return found;

  /**
   * W009: a bound input must hold what the host holds. The host refuses a Control's value outside its declaration
   * and never clamps, so an input that lets more through sends events that are dropped.
   * @param {Extract<import("./gestures.js").Gesture, { kind: "bind" }>} g
   */
  function limit(g) {
    const lim = declared.limits?.[g.name];
    const { tag, attrs } = g.node;
    const type = tag === "input" ? attrs.type ?? "text" : tag;
    if (!lim || type === "select" || type === "checkbox" || type === "radio") return;
    const where = `${view}: <${tag}${tag === "input" ? ` type="${type}"` : ""} wb-control="${g.name}">`;
    if ("maxLength" in lim) {
      if (type === "range" || type === "number") return;
      const has = "maxlength" in attrs ? Number(attrs.maxlength) : null;
      if (has === null || !(has <= lim.maxLength)) add("W009", `${g.name} maxlength`, `${where} has ${has === null ? "no maxlength" : `maxlength="${attrs.maxlength}"`}, and the Control ${g.name} takes at most ${lim.maxLength} characters: a longer text is refused, not cut`, `write maxlength="${lim.maxLength}" (or less)`);
      return;
    }
    if (type !== "range" && type !== "number") return;
    for (const k of /** @type {const} */ (["min", "max"])) {
      const has = k in attrs ? Number(attrs[k]) : null;
      const ok = has !== null && (k === "min" ? has >= lim.min && has <= lim.max : has <= lim.max && has >= lim.min);
      if (!ok) add("W009", `${g.name} ${k}`, `${where} has ${has === null ? `no ${k}` : `${k}="${attrs[k]}"`}, and the Control ${g.name} takes ${lim.min} to ${lim.max}: a value outside it is refused, not clamped`, `write min="${lim.min}" max="${lim.max}" (or a range inside it)`);
    }
  }

  /** W005: what a gesture names that the part does not declare. @param {import("./gestures.js").Gesture} g */
  function names(g) {
    if (g.kind === "grip") {
      if (!declared.grips.includes(g.grip)) add("W005", `grip ${g.grip}`, `${view}: wb-grip="${g.grip}" names no Grip of the part.${didYouMean(g.grip, declared.grips)} Its Grips: ${listed(declared.grips)}`, "name a Grip the UI declares, as the snapshot's grips give it: wb-grip=\"<grip>\"");
      return;
    }
    const controls = Object.keys(declared.controls);
    if (g.event === "wb-control") {
      if (!Object.hasOwn(declared.controls, g.name)) { add("W005", `control ${g.name}`, `${view}: wb-control="${g.name}" names no Control of the part.${didYouMean(g.name, controls)} Its Controls: ${listed(controls)}`, "name a Control the UI declares (controls: { <input>: { … } })"); return; }
      const fields = declared.controls[g.name];
      if (g.kind === "bind" && g.field !== null && !fields.includes(g.field)) add("W005", `field ${g.name}.${g.field}`, `${view}: wb-field="${g.field}" is no field of the Control ${g.name}'s record.${didYouMean(g.field, fields)} Its record's fields: ${listed(fields)}`, `name one of them: wb-field="<field>"`);
      const given = g.value !== null && typeof g.value === "object" ? Object.keys(g.value) : [];
      if (g.kind === "bind" && g.field === "value") limit(g);
      for (const f of given) if (!fields.includes(f)) add("W005", `value ${g.name}.${f}`, `${view}: wb-value has the field '${f}', which is no field of the Control ${g.name}'s record.${didYouMean(f, fields)} Its record's fields: ${listed(fields)}`, "send only the record's fields");
      return;
    }
    const param = g.event === "wb-param" ? g.name : g.name.startsWith("param.") ? g.name.slice(6) : null;
    if (param !== null && !declared.params.includes(param)) add("W005", `param ${g.name}`, `${view}: ${g.event}="${g.name}" names no param of the Program.${didYouMean(param, declared.params)} Its params: ${listed(declared.params)}`, "name a param the Program declares");
    else if (param === null && !g.name.startsWith("arg.")) add("W005", `edit ${g.name}`, `${view}: wb-edit="${g.name}" is no target: a target is arg.<address> or param.<name>`, "take the address from the state, where the runtime put it");
  }
}
