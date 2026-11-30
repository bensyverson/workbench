// The check of a panel view (project/2026-11-30-layout-preview-draft.md): its `layout(snapshot, ui)` called with no
// browser. It fails, naming the view and what to fix, on a throw (W001), a result that is no node (W002), a layout that
// is not pure (W006), no `layout` function (W008), previews that cannot be read (W011), kit/panel's structural
// mistakes (G), a send naming what the part does not declare (W005) and a send the host refuses (W009). Whether the
// host refuses is the host's judge's to say, as for a render view (judge.js). What does not fit a cell is not judged
// here: it depends on the size, and `wb preview` says it.
//
// A tool's view (kit/define's defineTool) is checked over its previews alone (`checkTool`): each holds the facts the
// tool reads and no other (W011), and its only send is an act it declares (W005) with data of that action's shape
// (W009). A part's view may not act (W005).

import { ui, isPanelNode, sendsOf } from "../panel/ui.js";
import { solve } from "../panel/solve.js";
import { didYouMean } from "../define/codes.js";
import { judgeSends, showValue } from "./judge.js";
import { gestureOfSend, targetOf } from "./panel-gesture.js";
import { TOOL_ACTIONS, factProblem, actionProblem } from "../define/tool-contract.js";

/** @import { PanelNode, SendSite } from "../panel/panel.js" */
/** @typedef {import("./check.js").Declared} Declared */
/** @typedef {{ code: string, severity: "error", message: string, fix: string }} PanelDiagnostic */
/** @typedef {{ name: string, size: { width: number, height: number } | null, snapshot: any }} PreviewState */
/** What one problem says, and what makes it the same problem on another snapshot. @typedef {[code: string, key: string, message: string, fix: string]} Said */

/** The cell a panel is laid out in when nothing says another. */
export const PREVIEW_SIZE = Object.freeze({ width: 360, height: 240 });
/** The largest side a preview may name: what kit/panel's picture draws whole. */
const MOST = 4000;
const PREVIEWS_FIX = "write export const previews = { <state>: { size: [<width>, <height>], snapshot: <snapshot> } }; size may be left out";
const LAYOUT_FIX = "export function layout(snapshot, ui) { return ui.col({}, <node>); }";

/** @param {unknown} v @returns {v is Record<string, unknown>} */
const isRecord = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
/** A thrown value as text: a package may throw anything, one with no text form too. @param {unknown} e */
const messageOf = (e) => { try { return e instanceof Error ? String(e.message) : String(e); } catch { return "a value that cannot be written as text"; } };
/** A value frozen all the way down, as a run's snapshot is. @param {any} v @returns {any} */
function frozen(v) {
  if (v !== null && typeof v === "object" && !Object.isFrozen(v)) { Object.freeze(v); Object.values(v).forEach(frozen); }
  return v;
}

/**
 * One layout call: the node, or why there is none to show. It is called twice, to find a layout that is not pure; a
 * node is still given then.
 * @param {string} view  `<part>.view.<view>` @param {unknown} layout @param {unknown} snapshot @param {string} where  as a message says it: "at T = 1", "for preview <state>"
 * @returns {{ node: PanelNode | null, problem: Said | null }}
 */
function call(view, layout, snapshot, where) {
  const none = (/** @type {Said} */ problem) => ({ node: null, problem });
  if (typeof layout !== "function") return none(["W008", "", `${view}'s module has no layout export that is a function`, LAYOUT_FIX]);
  /** @type {unknown} */
  let node;
  let first = "";
  try {
    node = layout(snapshot, ui);
    if (isPanelNode(node)) first = JSON.stringify(node);
  } catch (e) {
    return none(["W001", messageOf(e), `${view}'s layout threw ${where}: ${messageOf(e)}`, "layout is total: guard what may be empty (a list with no items, a read that is { error }) and return a node for every snapshot"]);
  }
  if (!isPanelNode(node)) {
    const what = node === null ? "null" : Array.isArray(node) ? "an array" : node instanceof Promise ? "a promise" : typeof node === "object" ? "an object" : typeof node === "undefined" ? "undefined" : `a ${typeof node}`;
    return none(["W002", what, `${view}'s layout returned ${what} ${where}, not a ui node`, "return one node that ui made: ui.col({}, <node>), with <condition> ? <node> : null for what shows sometimes"]);
  }
  let second = "";
  try { const again = layout(snapshot, ui); second = isPanelNode(again) ? JSON.stringify(again) : ""; } catch { second = ""; }
  return { node, problem: first === second ? null : ["W006", "", `${view}'s layout is not pure: the same snapshot (${where}) gave different boxes twice`, "compute the boxes from the snapshot alone: no clock, no random number, no counter or cache outside the function"] };
}

/** @param {Said} said @returns {PanelDiagnostic} */
const diagnostic = ([code, , message, fix]) => ({ code, severity: "error", message, fix });

/**
 * One layout call for a caller that shows it (`wb preview`): the node, if there is one, and what is wrong.
 * @param {string} view @param {unknown} layout @param {unknown} snapshot @param {string} where
 * @returns {{ node: PanelNode | null, diagnostics: PanelDiagnostic[] }}
 */
export function laidOut(view, layout, snapshot, where) {
  const { node, problem } = call(view, layout, snapshot, where);
  return { node, diagnostics: problem ? [diagnostic(problem)] : [] };
}

/**
 * The states a panel's `previews` export names. A state that cannot be read is left out, with why (W011).
 * @param {string} view @param {unknown} exported
 * @returns {{ states: PreviewState[], diagnostics: PanelDiagnostic[] }}
 */
export function readPreviews(view, exported) {
  /** @type {PreviewState[]} */
  const states = [];
  /** @type {PanelDiagnostic[]} */
  const diagnostics = [];
  const bad = (/** @type {string} */ why) => { diagnostics.push(diagnostic(["W011", "", `${view}'s ${why}`, PREVIEWS_FIX])); };
  if (exported === undefined) return { states, diagnostics };
  if (!isRecord(exported)) { bad("previews is not an object of states by name"); return { states, diagnostics }; }
  /** @type {Array<[string, unknown]>} */
  let entries;
  // a state may be a getter, which is the package's code and may throw
  try { entries = Object.entries(exported); } catch (e) { bad(`previews could not be read: ${messageOf(e)}`); return { states, diagnostics }; }
  for (const [name, state] of entries) {
    const it = `preview '${name}'`;
    if (!/^[\w-]+$/.test(name)) { bad(`${it} has a name that is not letters, digits, _ and -`); continue; }
    if (!isRecord(state)) { bad(`${it} is not an object`); continue; }
    const extra = Object.keys(state).find((k) => k !== "size" && k !== "snapshot");
    if (extra !== undefined) { bad(`${it} has the key '${extra}', and a state has size and snapshot`); continue; }
    if (!isRecord(state.snapshot)) { bad(`${it} has ${"snapshot" in state ? "a snapshot that is not an object" : "no snapshot"}`); continue; }
    const size = state.size;
    if (size !== undefined && !(Array.isArray(size) && size.length === 2 && size.every((n) => Number.isInteger(n) && n >= 1 && n <= MOST))) { bad(`${it} has a size that is not [<width>, <height>] in whole pixels from 1 to ${MOST}`); continue; }
    /** @type {unknown} */
    let snapshot;
    try { snapshot = frozen(structuredClone(state.snapshot)); } catch (e) { bad(`${it} has a snapshot that is not plain data: ${messageOf(e)}`); continue; }
    states.push({ name, size: size === undefined ? null : { width: size[0], height: size[1] }, snapshot });
  }
  return { states, diagnostics };
}

/**
 * What a send names that the part does not declare: what makes it the same problem, what is wrong and the fix.
 * @param {Declared} declared @param {SendSite} site @returns {Array<[string, string, string]>}
 */
function unknownNames(declared, site) {
  const send = /** @type {Record<string, any>} */ (site.send);
  if ("act" in send) return [[`act ${send.act}`, `act "${send.act}" is a tool's send, and this view is a part's`, "send { control }, { param } or { edit }; a tool's view alone acts"]];
  const { kind, name } = targetOf(send);
  const listed = (/** @type {string[]} */ names) => (names.length ? names.join(", ") : "none");
  if (kind === "control") {
    const controls = Object.keys(declared.controls);
    if (!Object.hasOwn(declared.controls, name)) return [[`control ${name}`, `'${name}' names no Control of the part.${didYouMean(name, controls)} Its Controls: ${listed(controls)}`, "name a Control the UI declares (controls: { <input>: { … } })"]];
    const fields = declared.controls[name];
    const given = [...new Set([...(site.type === "slider" ? [send.field ?? "value"] : []), ...Object.keys(send.value ?? {})])];
    return given.filter((f) => !fields.includes(f)).map((f) => [`field ${name}.${f}`, `the field '${f}' is no field of the Control ${name}'s record.${didYouMean(f, fields)} Its record's fields: ${listed(fields)}`, "send only the record's fields; a slider names the one it sets: field: \"<field>\""]);
  }
  const param = kind === "param" ? name : name.startsWith("param.") ? name.slice(6) : null;
  if (param === null || declared.params.includes(param)) return [];
  return [[`param ${param}`, `'${name}' names no param of the Program.${didYouMean(param, declared.params)} Its params: ${listed(declared.params)}`, "name a param the Program declares"]];
}

/** What to write instead, by what sends. @param {SendSite} site */
function sendFix(site) {
  const { kind, name } = targetOf(/** @type {Record<string, any>} */ (site.send));
  const param = kind === "param" || name.startsWith("param.");
  const takes = kind === "control" ? "the Control takes" : param ? "the param's declaration takes" : "the Program takes there";
  const edit = kind === "edit" && !param ? '; an argument\'s target is one the state gives, edit: "arg.<address>"' : "";
  if (site.type === "slider") return `hold the slider to what ${takes}: min: <min>, max: <max> (a keyed Control's instance's own range), and step: <step> where only some numbers are taken${edit}`;
  if (kind === "control") return "send a record the Control takes: every field of its record, each of its type, a number inside the Control's min and max (a keyed Control's instance's own), a key one of its instances has";
  return `send a value ${takes}: of its type, inside its min and max, one of its options${edit}`;
}

/**
 * Lays a panel out once and says what is wrong with the tree (G codes) and, of each send of a sound box, what
 * `sends` says.
 * @param {{ view: string, layout: unknown, snapshot: unknown, where: string, add: (said: Said) => void, sends: (site: SendSite, at: string) => void }} o
 */
function checkTree({ view, layout, snapshot, where, add, sends }) {
  const { node, problem } = call(view, layout, snapshot, where);
  if (problem) add(problem);
  if (!node) return;
  const mistakes = solve(node, PREVIEW_SIZE).diagnostics;
  // a number or a color in a message is data: the same mistake on every row of a list is one
  for (const d of mistakes) add([d.code, `${d.fix} ${d.message.replace(/: .*$/s, "").replace(/-?\d+(\.\d+)?/g, "#")}`, `${view}'s layout (${where}) at ${d.path}: ${d.message}`, d.fix]);
  const broken = new Set(mistakes.map((d) => d.path));
  // a box with a mistake had a prop left out, so what it would send is not what was written
  for (const site of sendsOf(node)) if (!broken.has(site.path)) sends(site, `${view}'s ${site.type} at ${site.path}`);
}

/**
 * A part's panel on one snapshot: its sends' names and, with `judged`, what the host refuses. A disabled box sends
 * nothing, so only its names are checked.
 * @param {{ view: string, layout: unknown, snapshot: unknown, where: string, declared: Declared, judged: boolean, add: (said: Said) => void }} o
 */
function checkOne({ declared, judged, ...o }) {
  const { where, add } = o;
  checkTree({
    ...o,
    sends(site, at) {
      const unknown = unknownNames(declared, site);
      for (const [key, message, fix] of unknown) add(["W005", key, `${at} (${where}): ${message}`, fix]);
      if (unknown.length || !judged || site.disabled) return;
      const { refused, total } = judgeSends(declared.judge, gestureOfSend(site));
      if (!refused.length) return;
      const [{ value, no }] = refused;
      const { kind, name } = targetOf(/** @type {Record<string, any>} */ (site.send));
      const more = refused.length > 1 ? ` (and ${refused.length - 1} more of the ${total} values it can send)` : "";
      add(["W009", `${site.type} ${kind} ${name} ${no.code}`, `${at} ${site.range ? "can send" : "sends"} ${kind} "${name}" the value ${showValue(value)}, which the host refuses: ${no.code} ${no.message}${more}`, no.fix ?? sendFix(site)]);
    },
  });
}

/** A list of diagnostics that takes each problem once, across calls when the caller keeps `said`. @param {string} view @param {Set<string>} said */
function once(view, said) {
  /** @type {PanelDiagnostic[]} */
  const found = [];
  const add = (/** @type {Said} */ it) => {
    const key = `${view} ${it[0]} ${it[1]}`;
    if (said.has(key)) return;
    said.add(key);
    found.push(diagnostic(it));
  };
  return { found, add };
}

/**
 * Checks one panel against one snapshot of a run, its sends judged by the host. A problem that repeats is said once:
 * across calls too, when the caller keeps `said`.
 * @param {{ view: string, layout: unknown, snapshot: any, declared: Declared, said?: Set<string> }} o  `view` as a diagnostic names it (`<part>.view.<view>`)
 * @returns {PanelDiagnostic[]}
 */
export function checkPanel({ view, layout, snapshot, declared, said = new Set() }) {
  // fail closed: a send nobody judged must never read as one that passed
  if (typeof declared?.judge !== "function") throw new TypeError("checkPanel({ declared }) needs the host's judge of what a send sends (declaredOf(ui, record, judge)): without one a panel's sends cannot be checked");
  const { found, add } = once(view, said);
  checkOne({ view, layout, snapshot, where: `at T = ${snapshot?.T}`, declared, judged: true, add });
  return found;
}

/**
 * Checks a panel's previews: they can be read, and each state lays out with no mistake and no send naming what the part
 * lacks. Their sends are not judged: sample data is not the run's (a key the run has no instance of, say).
 * @param {{ view: string, layout: unknown, previews: unknown, declared: Declared, said?: Set<string> }} o
 * @returns {PanelDiagnostic[]}
 */
export function checkPreviews({ view, layout, previews, declared, said = new Set() }) {
  const { states, diagnostics } = readPreviews(view, previews);
  const { found, add } = once(view, said);
  for (const d of diagnostics) add([d.code, d.message, d.message, d.fix]);
  for (const state of states) checkOne({ view, layout, snapshot: state.snapshot, where: `for preview ${state.name}`, declared, judged: false, add });
  return found;
}

/** Why a preview's snapshot is not the facts a tool reads, or null. @param {readonly string[]} reads @param {Record<string, unknown>} snapshot */
function factsProblem(reads, snapshot) {
  const extra = Object.keys(snapshot).find((k) => !reads.includes(k));
  if (extra !== undefined) return `has '${extra}' in its snapshot, which the tool does not read (it reads ${reads.join(", ") || "nothing"})`;
  for (const name of reads) {
    if (!Object.hasOwn(snapshot, name)) return `has no '${name}' in its snapshot, a fact the tool reads`;
    const problem = factProblem(name, snapshot[name]);
    if (problem) return `has a snapshot whose ${name}${problem.startsWith("[") ? "" : " "}${problem}`;
  }
  return null;
}

/**
 * Checks one view of a tool over its previews, which every one must have: there is no run to take a snapshot from.
 * @param {{ view: string, layout: unknown, previews: unknown, tool: { reads: readonly string[], acts: readonly string[] }, said?: Set<string> }} o  `view` as a diagnostic names it (`<tool>.view.<view>`)
 * @returns {PanelDiagnostic[]}
 */
export function checkTool({ view, layout, previews, tool, said = new Set() }) {
  const { states, diagnostics } = readPreviews(view, previews);
  const { found, add } = once(view, said);
  for (const d of diagnostics) add([d.code, d.message, d.message, d.fix]);
  const factsFix = `give each preview what the tool is handed: snapshot: { ${tool.reads.map((r) => `${r}: <sample>`).join(", ")} }`;
  if (!states.length && !diagnostics.length) add(["W011", "none", `${view}'s panel has no previews, and a tool's view needs at least one: they are all that can be checked of it`, "export const previews = { <state>: { size: [<width>, <height>], snapshot: { <fact>: <sample> } } }"]);
  for (const state of states) {
    const problem = factsProblem(tool.reads, state.snapshot);
    if (problem) { add(["W011", `${state.name} ${problem}`, `${view}'s preview '${state.name}' ${problem}`, factsFix]); continue; }
    const where = `for preview ${state.name}`;
    checkTree({
      view, layout, snapshot: state.snapshot, where, add,
      sends(site, at) {
        const send = /** @type {Record<string, any>} */ (site.send);
        const says = (/** @type {string} */ code, /** @type {string} */ key, /** @type {string} */ message, /** @type {string} */ fix) => add([code, key, `${at} (${where}): ${message}`, fix]);
        if (!("act" in send)) {
          const { kind, name } = targetOf(send);
          return says("W005", `${kind} ${name}`, `it sends ${kind} "${name}", and a tool has no part to take it`, 'send { act: "<action>", with: <data> }, or no send');
        }
        const name = String(send.act);
        const actions = Object.keys(TOOL_ACTIONS);
        if (!actions.includes(name)) return says("W005", `act ${name}`, `"${name}" is no action.${didYouMean(name, actions)} The actions: ${actions.join(", ")}`, `name one of: ${actions.join(", ")}`);
        if (!tool.acts.includes(name)) return says("W005", `act ${name}`, `it sends act "${name}", which the tool's acts does not name`, `declare it: acts: ["${name}"]`);
        const problem = site.disabled ? null : actionProblem(name, send.with);
        if (problem) says("W009", `with ${name} ${problem}`, `act "${name}" ${problem}, and its with is ${showValue(send.with)}`, TOOL_ACTIONS[name].fix);
      },
    });
  }
  return found;
}
