// defineTool: a package that is a tool (project/2026-11-30-tool-package-draft.md). It shows facts about the workbench
// itself and acts on it: no Dialect, no Grammar, no Program, no run. Its views are panels, and a workbench file places
// one by `<tool>.view.<view>`, which is plain data the workbench's Grammar takes.

import { refuse } from "./dialect.js";
import { GENERATED_VIEWS } from "./ui/layout.js";
import { PAGE_NAME, PAGE_NAME_REASON } from "./page-name.js";
import { TOOL_FACTS, TOOL_ACTIONS } from "./tool-contract.js";
import { didYouMean } from "./codes.js";

/** @import * as T from "./define.js" */

const NAME = /^[a-z][a-z0-9]*$/;
const IDENT = /^[A-Za-z_$][\w$]*$/;
const MODULE_RE = /^\.\/(?!.*\.\.)[\w./-]+\.js$/;
const KEYS = ["reads", "acts", "views"];
const VIEW_KEYS = ["panel", "label"];

/** What defineTool made, so a host can tell a tool from a look-alike. */
const MADE = new WeakSet();

/** @param {unknown} v @returns {v is T.Tool} */
export const isTool = (v) => typeof v === "object" && v !== null && MADE.has(v);

/** @param {unknown} v @returns {v is Record<string, unknown>} */
const isRecord = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
/** @param {unknown} v */
const show = (v) => { try { return JSON.stringify(v) ?? String(v); } catch { return typeof v; } };

/**
 * @param {string} name  the package's
 * @param {T.ToolDef} decl  `{ reads?, acts?, views: { <view>: { panel, label? } } }`
 * @returns {T.Tool}
 */
export function defineTool(name, decl) {
  /** @type {Array<{ code: "U024", path: string[], message: string, tip: string }>} */
  const problems = [];
  const bad = (/** @type {string[]} */ path, /** @type {string} */ message, /** @type {string} */ tip) => { problems.push({ code: "U024", path, message, tip }); };

  if (typeof name !== "string" || !NAME.test(name)) bad([], `a tool's name is lowercase letters and digits, starting with a letter, as its package's is; got ${show(name)}`, 'defineTool("<name>", { … })');
  else if (name === PAGE_NAME) bad([], `a tool's name is not "${PAGE_NAME}"`, `rename the tool and its package: ${PAGE_NAME_REASON}`);
  const d = /** @type {Record<string, any>} */ (isRecord(decl) ? decl : {});
  if (!isRecord(decl)) bad([], `defineTool's second argument is the declaration, an object; got ${show(decl)}`, 'defineTool("<name>", { reads: ["<fact>"], views: { <view>: { panel: "./<file>.js" } } })');
  for (const k of Object.keys(d)) if (!KEYS.includes(k)) bad([k], `a tool has no key '${k}'.${didYouMean(k, KEYS)}`, `use: ${KEYS.join(", ")}`);

  /** `reads` or `acts`: a list of names from the closed set. @param {"reads" | "acts"} key @param {string} what @param {object} set @returns {string[]} */
  const names = (key, what, set) => {
    const given = d[key] ?? [];
    const known = Object.keys(set);
    if (!Array.isArray(given)) { bad([key], `${key} is a list of ${what} names, not ${show(given)}`, `${key}: [${known.map((n) => `"${n}"`).join(", ")}]`); return []; }
    for (const n of given) if (!known.includes(n)) bad([key], `${key} names ${show(n)}, which is no ${what}.${typeof n === "string" ? didYouMean(n, known) : ""} The ${what}s: ${known.join(", ")}`, `name one of: ${known.join(", ")}`);
    return [...new Set(given)];
  };
  const reads = names("reads", "fact", TOOL_FACTS);
  const acts = names("acts", "action", TOOL_ACTIONS);

  /** @type {Array<[string, T.ToolView]>} */
  const views = [];
  const given = d.views;
  if (!isRecord(given) || !Object.keys(given).length) {
    if (isRecord(decl)) bad(["views"], "a tool has views, one or more: a tool with none shows nothing and can send nothing", 'views: { <view>: { panel: "./<file>.js", label: "<label>" } }');
  } else {
    for (const [n, v] of Object.entries(given)) {
      const at = ["views", n];
      if (!IDENT.test(n) || GENERATED_VIEWS.includes(n)) bad(at, GENERATED_VIEWS.includes(n) ? `the view name '${n}' is a generated view's name` : `the view name '${n}' is not an identifier`, "name the view with an identifier of your own: a workbench file places it as <tool>.view.<view>");
      if (!isRecord(v)) { bad(at, `the view '${n}' is an object with panel, not ${show(v)}`, 'write { panel: "./<file>.js" }'); continue; }
      for (const k of Object.keys(v)) if (!VIEW_KEYS.includes(k)) bad([...at, k], `a tool's view has no key '${k}': it is a panel`, `use: ${VIEW_KEYS.join(", ")}`);
      if (typeof v.panel !== "string" || !MODULE_RE.test(v.panel)) bad([...at, "panel"], `the view '${n}' has panel ${show(v.panel)}, which is not one of the package's files: a tool's view is always a panel`, 'write panel: "./<file>.js", a package file that exports layout(snapshot, ui) and previews');
      if (v.label !== undefined && typeof v.label !== "string") bad([...at, "label"], `the view '${n}' has a label that is not a string`, 'label: "<label>"');
      views.push([n, Object.freeze({ panel: String(v.panel), ...(v.label === undefined ? {} : { label: String(v.label) }) })]);
    }
  }
  refuse("defineTool", problems);

  const declared = Object.freeze(Object.fromEntries(views));
  /** `<tool>.view.<view>`, for any name: a name that is no view is the workbench check's to refuse, with the views there are. */
  const view = new Proxy(Object.create(null), {
    get(_, prop) {
      if (typeof prop !== "string") return undefined;
      return Object.hasOwn(declared, prop)
        ? { tool: name, view: prop, panel: declared[prop].panel, label: declared[prop].label ?? prop }
        : { tool: name, view: prop, has: Object.keys(declared) };
    },
    set() { return false; },
  });
  const tool = Object.freeze({ name, reads: Object.freeze(reads), acts: Object.freeze(acts), views: declared, view });
  MADE.add(tool);
  return /** @type {T.Tool} */ (tool);
}
