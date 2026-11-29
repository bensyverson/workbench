// The render check: a view's `render` called on the snapshots of a real run, with no browser. It fails, naming the
// view and what to fix, on a throw (W001), a result that is not a string (W002), markup that is not well formed
// (W003), an enabled Grip with no handle (W004), a gesture attribute naming what the part does not declare (W005), a
// render that is not pure (W006), gesture attributes or framed markup the shell cannot use (W007), a gesture that
// can send what the host refuses (W009), and a bound input it cannot judge (W010). What it cannot see: pixels. A view
// whose markup is sound and whose picture is wrong passes.
//
// W009 is not a rule of this file. For every event a piece of markup can send, the check builds that event as the
// shell builds it (gestures.js's sendDetail and bindDetail, on inputValue and clampInput of each state input-states.js
// lists for a bound input) and asks the judge the host asks at event time (`declared.judge`: kit/page/host's
// session.viewJudge). So what is refused here is what that judge refuses, for each event the check builds. That is
// less than "the check and the host cannot disagree", which this header said until issue 04M7fS: the check asks about
// the states input-states.js lists for an input, a sample and a model of what a browser can leave it at, not every
// value (issues 72sFJb, bT7OZm, bm7IOu hold the known gaps); the judge answers for the run as it stands when asked,
// and an event arrives later; and the judge is the host's own code, with its own faults. The fuzzer sends events made
// from the declarations, not from the markup, and nothing else reads a click's wb-value or which input is bound to
// what. Markup the check cannot judge is refused, never passed.

import { parseMarkup, walkMarkup } from "./markup.js";
import { gesturesOf, normalizeAttrs, pageAttrs, sendDetail, bindDetail, inputValue, clampInput } from "./gestures.js";
import { inputStates } from "./input-states.js";
import { land } from "./land.js";
import { parseSeam } from "../seam/index.js";

/** @typedef {{ code: string, severity: "error", message: string, fix: string }} ViewDiagnostic */
/** @typedef {Exclude<import("./gestures.js").Gesture, { kind: "grip" }>} Sender  a gesture that sends: a click or a bound input */
/**
 * The host's judge of one view event: the refusals the host would answer the event with (`type` and `detail` as the
 * shell dispatches them), empty when it would take it. It has no effect: nothing is logged, played or committed.
 * @typedef {(type: import("./gestures.js").SendEvent, detail: Record<string, unknown>) => Array<{ code: string, message: string }>} ViewJudge
 */
/**
 * @typedef {{ grips: string[], controls: Record<string, string[]>, params: string[], judge: ViewJudge }} Declared
 *   what a gesture attribute may name (a part's Grips, each Control's record fields, its params), and the host's judge
 *   of what a gesture sends
 */

/**
 * What a part declares that a gesture attribute may name: its UI's Grips, each of its Controls with its record's
 * fields (from the Control's seam), and its Program's params. `judge` is the host's, for the view being checked.
 * @param {any} ui  the part's UI (kit/define's defineUI value), or null @param {any} record  the part's record
 * @param {ViewJudge} judge
 * @returns {Declared}
 */
export function declaredOf(ui, record, judge) {
  /** @type {Record<string, string[]>} */
  const controls = {};
  for (const [name, c] of Object.entries(/** @type {Record<string, any>} */ (ui?.controls ?? {}))) {
    const seam = typeof c?.seam === "string" ? parseSeam(c.seam) : null;
    const of = seam && seam.ok ? /** @type {any} */ (seam.type).of : null;
    controls[name] = of?.kind === "record" ? Object.keys(of.fields) : [];
  }
  return { grips: Object.keys(ui?.grips ?? {}), controls, params: Object.keys(record?.params ?? {}), judge };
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

/** The longest text a message prints; a longer one is described. */
const SHOWN_TEXT = 64;
/** A value as a message shows it. @param {unknown} value @returns {string} */
function showValue(value) {
  if (typeof value === "string") return value.length > SHOWN_TEXT ? `a text of ${value.length} characters` : JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(showValue).join(",")}]`;
  if (value !== null && typeof value === "object") return `{${Object.entries(value).map(([k, v]) => `${JSON.stringify(k)}:${showValue(v)}`).join(",")}}`;
  return JSON.stringify(value) ?? String(value);
}

/**
 * Checks one view's render against snapshots of a run. A problem that repeats on every snapshot is said once: across
 * calls too, when the caller keeps `said` (a host that checks each snapshot while its run is at that snapshot, so the
 * judge answers for the state the snapshot shows).
 * @param {{ view: string, render: unknown, snapshots: any[], declared: Declared, said?: Set<string> }} o  `view` as a diagnostic names it (`<part>.view.<view>`)
 * @returns {ViewDiagnostic[]}
 */
export function checkRender(o) {
  const { view, declared } = o;
  // fail closed: a gesture nobody judged must never read as one that passed
  if (typeof declared?.judge !== "function") throw new TypeError("checkRender({ declared }) needs the host's judge of what a gesture sends (declaredOf(ui, record, judge)): without one a view's gestures cannot be checked");
  /** @type {ViewDiagnostic[]} */
  const found = [];
  const said = o.said ?? new Set();
  /** @param {string} code @param {string} key  what makes this problem the same one @param {string} message @param {string} fix */
  const add = (code, key, message, fix) => { if (said.has(`${view} ${code} ${key}`)) return; said.add(`${view} ${code} ${key}`); found.push({ code, severity: "error", message, fix }); };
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
    // the frame rule reads the tree as the shell lands it: a gesture attribute under its one name
    for (const p of [...problems, ...land(normalizeAttrs(parsed.nodes), snapshot?.frame?.extent ?? null).problems]) add("W007", p.message, `${view}: ${p.message}`, p.fix);
    // a gesture that names what the part lacks is said once (W005): the host's refusal of it would only say it again
    for (const g of gestures) if (names(g) && g.kind !== "grip") sends(g);
    for (const grip of /** @type {any[]} */ (snapshot?.grips ?? [])) {
      if (grip.disabled || gestures.some((g) => g.kind === "grip" && g.grip === grip.id && g.index === grip.index)) continue;
      add("W004", `${grip.id} ${grip.index}`, `the Grip ${grip.id} [${grip.index}] is enabled in the snapshot at T = ${snapshot.T}, and no element of ${view}'s markup is its handle`,
        `draw one for each of snapshot.grips: <circle wb-grip="${grip.id}" wb-index="${grip.index}" wb-at="${grip.at?.[0]} ${grip.at?.[1]}" r="<pixels>"/>`);
    }
  }
  return found;

  /** A sending element's tag and type as a browser reads them, and how a message names it. @param {Sender} g */
  function element(g) {
    const tag = g.node.tag.toLowerCase(), type = tag === "input" ? (pageAttrs(g.node).attrs.type ?? "text").toLowerCase() : tag;
    return { tag, type, where: `${view}: <${g.node.tag}${tag === "input" && g.kind === "bind" ? ` type="${type}"` : ""} ${g.event}="${g.name}">` };
  }

  /** What to write instead, by what the element is and what it sends to. @param {Sender} g */
  function fixFor(g) {
    const param = g.event === "wb-param" || g.name.startsWith("param.");
    const takes = g.event === "wb-control" ? "the Control takes" : param ? "the param's declaration takes" : "the Program takes there";
    const target = g.event === "wb-edit" && !param ? '; an argument\'s target is one the state gives, wb-edit="arg.<address>"' : "";
    if (g.kind === "send") return g.event === "wb-control" ? "send a record the Control takes: every field of its record, each of its type, a number inside the Control's min and max (a keyed Control's instance's own), a key one of its instances has" : `send a value ${takes}: of its type, inside its min and max, one of its options${target}`;
    const { tag, type } = element(g);
    const other = g.event === "wb-control" ? "; give the record's other fields (a keyed Control's key) in wb-value" : target;
    if (tag === "select" || type === "radio") return `give it only values ${takes}: <option value="<value>">; for a number bind an <input type="range" …/>, for a bool an <input type="checkbox" …/>${other}`;
    if (type === "range" || type === "number") return `hold the input to what ${takes}: min="<min>" max="<max>" (a keyed Control's instance's own range), and a type="range" with a step where only some numbers are taken; bind a <select> or a checkbox if it takes no number${other}`;
    if (type === "checkbox") return `bind a checkbox to a bool: for a number bind an <input type="range" …/>, for a choice a <select>${other}`;
    return `hold the text to what ${takes}: maxlength="<n>"; for a choice bind a <select> of its options, for a number an <input type="range" …/>${other}`;
  }

  /**
   * W009: every event the gesture can send, built as the shell builds it and judged by the host's own judge. A click
   * sends its wb-value, as a commit. A bound input sends a preview and a commit of each value a person can leave it
   * at. One element is one diagnostic: the first value refused, and how many more are.
   * @param {Sender} g
   */
  function sends(g) {
    const { where } = element(g);
    /** @param {Record<string, unknown>} detail */
    const refusal = (detail) => declared.judge(g.event, detail)[0] ?? null;
    if (g.kind === "send") {
      const no = refusal(sendDetail(g, 0));
      // the same refusal is one problem whatever instant the host's message names
      if (no) add("W009", `${where} ${showValue(g.value)} ${no.code}`, `${where} sends ${showValue(g.value)}, which the host refuses: ${no.code} ${no.message}`, fixFor(g));
      return;
    }
    const { states, problem } = inputStates(g.node);
    if (problem) { add("W010", `${where} ${problem.message}`, `${where} cannot be judged: ${problem.message}`, problem.fix); return; }
    /** @type {Array<{ value: unknown, no: { code: string, message: string } }>} */
    const refused = [];
    for (const el of states) {
      const value = clampInput(inputValue(el), el);
      const no = refusal(bindDetail(g, value, "preview", 0)) ?? refusal(bindDetail(g, value, "commit", 0));
      if (no) refused.push({ value: bindDetail(g, value, "commit").value, no });
    }
    if (!refused.length) return;
    const [{ value, no }] = refused;
    const more = refused.length > 1 ? ` (and ${refused.length - 1} more of the ${states.length} values it can send)` : "";
    add("W009", `${where} ${showValue(value)} ${no.code}`, `${where} can send ${showValue(value)}, which the host refuses: ${no.code} ${no.message}${more}`, fixFor(g));
  }

  /** W005: says what a gesture names that the part does not declare; whether it names only what is declared. @param {import("./gestures.js").Gesture} g */
  function names(g) {
    const lacking = named(g);
    for (const [key, message, fix] of lacking) add("W005", key, message, fix);
    return lacking.length === 0;
  }
  /** Each thing a gesture names that the part lacks: what makes it the same problem, the message and the fix. @param {import("./gestures.js").Gesture} g @returns {Array<[string, string, string]>} */
  function named(g) {
    /** @type {Array<[string, string, string]>} */
    const out = [];
    const lack = (/** @type {string} */ key, /** @type {string} */ message, /** @type {string} */ fix) => { out.push([key, message, fix]); };
    if (g.kind === "grip") {
      if (!declared.grips.includes(g.grip)) lack(`grip ${g.grip}`, `${view}: wb-grip="${g.grip}" names no Grip of the part.${didYouMean(g.grip, declared.grips)} Its Grips: ${listed(declared.grips)}`, "name a Grip the UI declares, as the snapshot's grips give it: wb-grip=\"<grip>\"");
      return out;
    }
    const controls = Object.keys(declared.controls);
    if (g.event === "wb-control") {
      if (!Object.hasOwn(declared.controls, g.name)) { lack(`control ${g.name}`, `${view}: wb-control="${g.name}" names no Control of the part.${didYouMean(g.name, controls)} Its Controls: ${listed(controls)}`, "name a Control the UI declares (controls: { <input>: { … } })"); return out; }
      const fields = declared.controls[g.name];
      if (g.kind === "bind" && g.field !== null && !fields.includes(g.field)) lack(`field ${g.name}.${g.field}`, `${view}: wb-field="${g.field}" is no field of the Control ${g.name}'s record.${didYouMean(g.field, fields)} Its record's fields: ${listed(fields)}`, `name one of them: wb-field="<field>"`);
      const given = g.value !== null && typeof g.value === "object" ? Object.keys(g.value) : [];
      for (const f of given) if (!fields.includes(f)) lack(`value ${g.name}.${f}`, `${view}: wb-value has the field '${f}', which is no field of the Control ${g.name}'s record.${didYouMean(f, fields)} Its record's fields: ${listed(fields)}`, "send only the record's fields");
      return out;
    }
    const param = g.event === "wb-param" ? g.name : g.name.startsWith("param.") ? g.name.slice(6) : null;
    if (param !== null && !declared.params.includes(param)) lack(`param ${g.name}`, `${view}: ${g.event}="${g.name}" names no param of the Program.${didYouMean(param, declared.params)} Its params: ${listed(declared.params)}`, "name a param the Program declares");
    else if (param === null && !g.name.startsWith("arg.")) lack(`edit ${g.name}`, `${view}: wb-edit="${g.name}" is no target: a target is arg.<address> or param.<name>`, "take the address from the state, where the runtime put it");
    return out;
  }
}
