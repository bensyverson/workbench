// The render check: a view's `render` called on the snapshots of a real run, with no browser. It fails, naming the
// view and what to fix, on a throw (W001), a result that is not a string (W002), markup that is not well formed
// (W003), an enabled Grip with no handle (W004), a gesture attribute naming what the part does not declare (W005), a
// render that is not pure (W006), gesture attributes or framed markup the shell cannot use (W007), and a gesture that
// sends what the host refuses (W009). What it cannot see: pixels. A view whose markup is sound and whose picture is
// wrong passes.
//
// W009 judges what the markup itself sends by the host's own rules (kit/seam's valueProblem, kit/run's
// controlRangeProblem, kit/define's misfit), never by a rule of its own: the fuzzer sends events made from the
// declarations, not from the markup, so nothing else reads a click's wb-value or which input is bound to what.

import { parseMarkup } from "./markup.js";
import { gesturesOf, inputSends } from "./gestures.js";
import { walkMarkup } from "./markup.js";
import { land } from "./land.js";
import { parseSeam, printSeam, valueProblem } from "../seam/index.js";
import { TEXT_MAX, controlRangeProblem } from "../run/control-input.js";
import { misfit } from "../define/params.js";

/** @typedef {{ code: string, severity: "error", message: string, fix: string }} ViewDiagnostic */
/** @typedef {{ min?: number, max?: number } | { maxLength: number }} Limit  what the host holds a value to: a number's range (a side it does not declare is open), or a text's length in code points */
/** @typedef {{ seam: any | null, decl: Record<string, any>, keyed: boolean }} Judged  how the host judges a Control's record: by its record seam (null for a part-local Control, which is no page input) and by its declaration's range (not a keyed one's, whose range is each instance's) */
/**
 * @typedef {{ grips: string[], controls: Record<string, string[]>, params: string[], limits?: Record<string, Limit>, judged?: Record<string, Judged>, paramDecls?: Record<string, Record<string, unknown>> }} Declared
 *   a part's Grips, each Control's record fields, its params, each number or text Control's limit, how the host judges
 *   each Control's record, and each param's declaration
 */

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
  /** @type {Record<string, Judged>} */
  const judged = {};
  for (const [name, c] of Object.entries(/** @type {Record<string, any>} */ (ui?.controls ?? {}))) {
    const seam = typeof c?.seam === "string" ? parseSeam(c.seam) : null;
    const of = seam && seam.ok ? /** @type {any} */ (seam.type).of : null;
    controls[name] = of?.kind === "record" ? Object.keys(of.fields) : [];
    const decl = c?.decl ?? c ?? {};
    if (c?.kind === "number" && typeof decl.min === "number" && typeof decl.max === "number") limits[name] = { min: decl.min, max: decl.max };
    if (c?.kind === "text") limits[name] = { maxLength: typeof decl.max === "number" ? decl.max : TEXT_MAX };
    judged[name] = { seam: of?.kind === "record" && !c?.local ? of : null, decl: { kind: c?.kind, ...decl }, keyed: !!c?.keyed || decl.each !== undefined };
  }
  /** @type {Record<string, Record<string, unknown>>} */
  const paramDecls = {};
  for (const [name, d] of Object.entries(/** @type {Record<string, any>} */ (record?.params ?? {}))) if (d !== null && typeof d === "object") paramDecls[name] = d;
  return { grips: Object.keys(ui?.grips ?? {}), controls, params: Object.keys(record?.params ?? {}), limits, judged, paramDecls };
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

/** What each kind of native input sends, as a message says it, and the input to bind for each. */
const A = /** @type {const} */ ({ number: "a number", boolean: "a bool", string: "a string" });
const BIND = /** @type {const} */ ({ number: 'bind an <input type="range" …/> or an <input type="number" …/>', boolean: 'bind an <input type="checkbox" …/>', string: "bind a text <input …/>, a <select> or a <textarea>" });
/** The type of JS value a record's field takes from a native input, or null when none sends it (a vector, a list). @param {any} f  the field's seam */
const takesOf = (f) => (f.kind === "scalar" ? (f.of === "bool" ? "boolean" : f.of === "str" ? "string" : "number") : f.kind === "quantity" || (f.kind === "point" && f.dims === 1) ? "number" : f.kind === "enum" ? "string" : null);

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
    // the shell makes each element by its name as written (patch.js), and HTML's names are lower case: SVG's own
    // mixed-case names (from an <svg> down, until a foreignObject) are as they are
    walkMarkup(parsed.nodes, (n, ancestors) => {
      let svg = false;
      for (const a of ancestors) svg = a.tag === "svg" || (svg && a.tag !== "foreignObject");
      const lower = n.tag.toLowerCase();
      if (!svg && n.tag !== "svg" && n.tag !== lower) add("W007", `case ${n.tag}`, `${view}: <${n.tag}> is written in upper case, and the shell makes an element by its name as written: the page gets an unknown element, not <${lower}>`, `write it in lower case: <${lower} …>`);
    });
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

  /** A native input's tag, its type and its attributes as a browser reads them: an HTML name in any letter case. @param {import("./markup.js").MarkupNode} node */
  function native(node) {
    const attrs = Object.fromEntries(Object.entries(node.attrs).map(([k, v]) => [k.toLowerCase(), v]));
    const tag = node.tag.toLowerCase();
    return { tag, attrs, type: tag === "input" ? (attrs.type ?? "text").toLowerCase() : tag, sends: inputSends(tag, attrs.type) };
  }
  /** A sending element as a message names it. @param {Exclude<import("./gestures.js").Gesture, { kind: "grip" }>} g */
  function shown(g) {
    const n = native(g.node);
    return `${view}: <${g.node.tag}${n.tag === "input" && g.kind === "bind" ? ` type="${n.type}"` : ""} ${g.event}="${g.name}">`;
  }

  /**
   * W009: a bound input must hold what the host holds. The host refuses a value outside the declaration and never
   * clamps, so an input that lets more through sends events that are dropped. A side the declaration leaves open
   * (a param with no max) asks nothing of the input.
   * @param {Extract<import("./gestures.js").Gesture, { kind: "bind" }>} g @param {Limit | undefined} lim @param {string} what  the target, as a message names it
   */
  function limit(g, lim, what) {
    const { attrs, type } = native(g.node);
    if (!lim || type === "select" || type === "checkbox" || type === "radio") return;
    const where = shown(g);
    if ("maxLength" in lim) {
      if (type === "range" || type === "number") return;
      const has = "maxlength" in attrs ? Number(attrs.maxlength) : null;
      if (has === null || !(has <= lim.maxLength)) add("W009", `${g.name} maxlength`, `${where} has ${has === null ? "no maxlength" : `maxlength="${attrs.maxlength}"`}, and the ${what} takes at most ${lim.maxLength} characters: a longer text is refused, not cut`, `write maxlength="${lim.maxLength}" (or less)`);
      return;
    }
    if (type !== "range" && type !== "number") return;
    const lo = typeof lim.min === "number" ? lim.min : -Infinity, hi = typeof lim.max === "number" ? lim.max : Infinity;
    const sides = /** @type {const} */ (["min", "max"]).filter((k) => typeof lim[k] === "number");
    for (const k of sides) {
      // an empty min or max is none to a browser, and to the shell's clampInput
      const has = k in attrs && attrs[k].trim() !== "" ? Number(attrs[k]) : null;
      if (has !== null && has >= lo && has <= hi) continue;
      add("W009", `${g.name} ${k}`, `${where} has ${has === null ? `no ${k}` : `${k}="${attrs[k]}"`}, and the ${what} takes ${Number.isFinite(lo) ? lo : "any number"} to ${Number.isFinite(hi) ? hi : "any number"}: a value outside it is refused, not clamped`, `write ${sides.map((s) => `${s}="${lim[s]}"`).join(" ")} (or a range inside it)`);
    }
  }


  /**
   * W009: what a gesture sends a Control, judged as the host judges it. A click's record is whole in the markup, so
   * the host's own checks run on it. A bound input's value is a person's, so its type is judged (a select sends a
   * string, a checkbox a bool) and that the record's other fields are given.
   * @param {Exclude<import("./gestures.js").Gesture, { kind: "grip" }>} g
   */
  function refused(g) {
    const j = declared.judged?.[g.name];
    if (!j) return;
    const where = shown(g);
    if (g.kind === "send") {
      const bad = (j.seam ? valueProblem(j.seam, g.value) : null) ?? (j.keyed ? null : controlRangeProblem(j.decl, /** @type {Record<string, any>} */ (g.value)));
      if (bad) add("W009", `sends ${g.name} ${JSON.stringify(g.value)}`, `${where} sends ${JSON.stringify(g.value)}, which the host refuses: ${bad}`, "send a record the Control takes: every field of its record, each of its type, a number inside the Control's min and max");
      return;
    }
    if (!j.seam || g.field === null) return;
    const f = j.seam.fields[g.field], takes = takesOf(f), { sends } = native(g.node);
    if (takes !== sends) {
      add("W009", `type ${g.name}.${g.field} ${sends}`, `${where} sends ${A[sends]}, and the field ${g.field} of the Control ${g.name} takes ${takes ? `${A[takes]} (${printSeam(f)})` : `${printSeam(f)}, which no native input sends`}`, takes ? BIND[takes] : "send it with a click: wb-value on an element that is no native input");
      return;
    }
    const given = g.value ?? {};
    for (const [k, v] of Object.entries(given)) {
      const bad = k === g.field ? null : valueProblem(j.seam.fields[k], v, k);
      if (bad) add("W009", `field ${g.name}.${k} ${JSON.stringify(v)}`, `${where} sends ${k} = ${JSON.stringify(v)} in its wb-value, which the host refuses: ${bad}`, "give each other field a value of its type");
    }
    const left = Object.keys(j.seam.fields).filter((k) => k !== g.field && !Object.hasOwn(given, k) && !Object.hasOwn(j.seam.defaults ?? {}, k));
    if (left.length) add("W009", `fields ${g.name} ${left.join(" ")}`, `${where} fills ${g.field} and leaves out ${left.join(", ")}, which the Control ${g.name}'s record also holds: the host refuses a record with a field missing`, `give the other fields in wb-value: wb-value='{${left.map((k) => `"${k}": <value>`).join(", ")}}'`);
  }

  /**
   * W009: what a gesture sends a param, held to the param's declaration as the run holds it (N008).
   * @param {Exclude<import("./gestures.js").Gesture, { kind: "grip" }>} g @param {string} param @param {Record<string, unknown>} decl
   */
  function refusedParam(g, param, decl) {
    const where = shown(g);
    if (g.kind === "send") {
      const bad = misfit(g.value, decl);
      if (bad) add("W009", `sends ${g.name} ${JSON.stringify(g.value)}`, `${where} sends ${JSON.stringify(g.value)}, which the host refuses: ${param} ${bad}`, "send a value the param's declaration takes: of its type, inside its min and max, one of its options");
      return;
    }
    const { sends } = native(g.node), takes = typeof decl.value;
    if (takes !== "number" && takes !== "boolean" && takes !== "string") return;
    if (takes !== sends) { add("W009", `type ${g.name} ${sends}`, `${where} sends ${A[sends]}, and the param ${param} takes ${A[takes]}`, BIND[takes]); return; }
    if (takes === "number") limit(g, { ...(typeof decl.min === "number" ? { min: decl.min } : {}), ...(typeof decl.max === "number" ? { max: decl.max } : {}) }, `param ${param}`);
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
      let known = true;
      if (g.kind === "bind" && g.field !== null && !fields.includes(g.field)) { known = false; add("W005", `field ${g.name}.${g.field}`, `${view}: wb-field="${g.field}" is no field of the Control ${g.name}'s record.${didYouMean(g.field, fields)} Its record's fields: ${listed(fields)}`, `name one of them: wb-field="<field>"`); }
      const given = g.value !== null && typeof g.value === "object" ? Object.keys(g.value) : [];
      if (g.kind === "bind" && g.field === "value") limit(g, declared.limits?.[g.name], `Control ${g.name}`);
      for (const f of given) if (!fields.includes(f)) { known = false; add("W005", `value ${g.name}.${f}`, `${view}: wb-value has the field '${f}', which is no field of the Control ${g.name}'s record.${didYouMean(f, fields)} Its record's fields: ${listed(fields)}`, "send only the record's fields"); }
      // a field the record lacks is said above, once: the host's own check would only say it again
      if (known) refused(g);
      return;
    }
    const param = g.event === "wb-param" ? g.name : g.name.startsWith("param.") ? g.name.slice(6) : null;
    if (param !== null && !declared.params.includes(param)) add("W005", `param ${g.name}`, `${view}: ${g.event}="${g.name}" names no param of the Program.${didYouMean(param, declared.params)} Its params: ${listed(declared.params)}`, "name a param the Program declares");
    else if (param === null && !g.name.startsWith("arg.")) add("W005", `edit ${g.name}`, `${view}: wb-edit="${g.name}" is no target: a target is arg.<address> or param.<name>`, "take the address from the state, where the runtime put it");
    else if (param !== null && declared.paramDecls?.[param]) refusedParam(g, param, declared.paramDecls[param]);
  }
}
