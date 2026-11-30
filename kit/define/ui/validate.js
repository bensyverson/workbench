// Judges one defineUI declaration. Every problem is a U code at a path inside the declaration, or, inside a lambda,
// at the lambda and a line within it (`line`, which a host that knows the file's text can turn into its own line).

import { didYouMean } from "../codes.js";
import { resolvePath, describe, kindOf } from "./shapes.js";
import { checkLambda } from "./lambda.js";
import { tagOk, definesTag, exportsFunction, VIEW_FITS, VIEW_HITS, VIEW_TIP } from "./elements.js";
import { controlProblems, controlSeam } from "./controls.js";
import { parseSeam, printSeam, compareSeams } from "../../seam/index.js";
import { layoutProblems, GENERATED_VIEWS } from "./layout.js";
import { isHandle, handleText, handleInfo } from "../handles.js";

/** @import { Type } from "../../ir/ir.js" */

/** The generated views that take annotations. */
export const ANNOTATABLE = ["traces", "params"];
export const TONES = ["good", "warn", "bad", "dim"];
const TOP = ["views", "layout", "controls", "grips", "actions", "tiles", "annotate"];
/** A view's keys: its render file, its panel file or its custom element, then what a tab shows, the Dialect frame it draws in, how it takes its cell, what it takes of the pointer in a stack, and its reads. */
const VIEW_KEYS = ["render", "panel", "element", "module", "label", "frame", "fit", "hits", "reads"];
const ELEMENT_KEYS = ["element", "module"];
/** What only a drawn view has: a panel is boxes and text the kit lays out, in no frame and under no pointer rule. */
const DRAWN_KEYS = ["frame", "fit", "hits"];
const RENDER_FIX = 'write render: "./<file>.js", a package file that exports render(snapshot)';
const PANEL_FIX = 'write panel: "./<file>.js", a package file that exports layout(snapshot, ui)';
/** The kinds of a Grip, and what each needs beside at and to. */
export const GRIP_KINDS = ["translate", "length", "rotate", "scale"];
const GRIP_KEYS = ["each", "at", "to", "kind", "axis", "center", "unit", "step", "label", "frame"];
/** What an action gives the host. */
export const GIVES = ["file", "edits"];
const ACTION_KEYS = ["label", "module", "export", "gives"];
/** A param's on-screen looks and curves (annotate.params). */
const PARAM_LOOKS = ["slider", "knob", "field"];
const CURVES = ["linear", "log"];

/** Each component kind (a readout): its required and optional keys. */
/** @type {Record<string, { req: string[], opt?: string[] }>} */
export const KINDS = {
  stat: { req: ["label", "value"], opt: ["unit", "badIf", "max"] },
  check: { req: ["label", "expect"] },
  table: { req: ["label", "rows", "columns"], opt: ["limit"] },
  plot: { req: ["label", "y", "window"] },
  runs: { req: ["label", "param", "from", "to", "steps", "seconds", "y"] },
  text: { req: ["value"] },
};

const BODY_TIP = "write its readouts directly in the tile's body, one after another; a layout (tabs, split, stack) places views, not readouts";
/** The component kinds that are gone, each with what to write instead. @type {Record<string, string>} */
const RETIRED_KINDS = {
  view: `declare the picture beside the tiles, as ${VIEW_TIP}`,
  row: BODY_TIP,
  col: BODY_TIP,
  control: 'remove it, and declare the Control under controls: { <input>: { kind: "<kind>", … } }; the generated "controls" view shows it (a layout can place it), or a view of yours sends it',
  param: 'remove it: the page shows every param of a part, with its editor, in that part\'s panel; to mark one, write annotate: { params: { <param>: { note: "…" } } }',
  action: 'remove it, and keep the action under actions: { <action>: { label, module: "./<file>.js", export: "<name>", gives: "file" } }',
};

const IDENT = /^[A-Za-z_$][\w$]*$/;
const MODULE_RE = /^\.\/(?!.*\.\.)[\w./-]+\.js$/;

/**
 * @typedef {object} Problem
 * @property {string} code
 * @property {Array<string | number>} path  the path inside the declaration
 * @property {string} message
 * @property {string} tip
 * @property {number} [line]  inside a lambda: the line within it (1-based)
 */

/**
 * @typedef {object} Env
 * @property {string} pkg  the package name (the Dialect's name)
 * @property {Type | null} state  the Dialect's declared state Type (null: it declares none)
 * @property {Record<string, any>} objects  the Dialect's objects
 * @property {Record<string, Record<string, string>>} aliases  the Dialect's vector component aliases, by vector name
 * @property {Set<string>} free  the free names the Dialect gives a lambda
 * @property {Record<string, any>} globalObjects  the object each of the Dialect's globals names, by global name
 * @property {Record<string, { seam: any, seamText: string }>} inputs  the Dialect's input ports, each with its parsed seam
 * @property {Record<string, any>} files  the Dialect's data files, by name
 * @property {string[]} [frames]  the Dialect's frames, by name
 * @property {((path: string) => string | null) | null} moduleText  a package file's text, or null when it is not a readable file; the option itself null when the host cannot read files (the module checks are then skipped)
 */

/** @param {unknown} v @returns {v is Record<string, any>} */
const isObj = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
/** A value as it is written in a message; total, whatever the author passed (a BigInt, a cycle, an object with no toString). */
function str(/** @type {unknown} */ v) {
  try { return JSON.stringify(v) ?? String(v); } catch {
    try { return String(v); } catch { return typeof v; }
  }
}

/**
 * What to write in place of the `stage` key: the same element as a view, in the author's own words where it gave them.
 * A stage that named one of the Dialect's outputs (records still show it) had no element, so it gets a render file.
 * @param {unknown} held  what the key held
 */
function stageTip(held) {
  const o = isObj(held) ? held : {};
  if ("draw" in o) return `write ${VIEW_TIP}, a package file that exports render(snapshot)`;
  const element = typeof o.element === "string" ? str(o.element) : '"<package>-<tag>"';
  const module = typeof o.module === "string" ? str(o.module) : '"./<file>.js"';
  return `write views: { <view>: { element: ${element}, module: ${module} } } in its place; the element is handed one \`snapshot\` property (snapshot.state and snapshot.params; it carries no text, so format that from the state), and its wb-control reaches only its own part's Controls, each by the name this UI declares it with`;
}

/**
 * @param {unknown} decl @param {Env} env @returns {Problem[]}
 */
export function validate(decl, env) {
  /** @type {Problem[]} */
  const out = [];
  const add = (/** @type {string} */ code, /** @type {Array<string | number>} */ path, /** @type {string} */ message, /** @type {string} */ tip) => { out.push({ code, path, message, tip }); };

  /** Unknown keys of `o` (U001, with a did-you-mean) and missing required ones. */
  function keys(/** @type {Record<string, any>} */ o, /** @type {Array<string | number>} */ at, /** @type {string[]} */ allowed, /** @type {string[]} */ required, /** @type {string} */ what) {
    // A misspelled required key is one mistake: its did-you-mean says so, so it is not also reported missing.
    const meant = new Set();
    for (const k of Object.keys(o)) {
      if (allowed.includes(k)) continue;
      if (k === "state" && at.length === 0) { add("U001", [...at, k], "defineUI's declaration has no key 'state': the run's state is declared in the Dialect", "declare it in defineDialect({ ..., state: { score: \"f64\", ... } }), and read it here by path or lambda"); continue; }
      if (k === "inputs" && at.length === 0) { add("U001", [...at, k], "defineUI's declaration has no key 'inputs': a package declares Controls, each named by the Event input it plays", 'write controls: { <input>: { kind: "buttons", buttons: ["<button>", …] } }'); continue; }
      if (k === "stage" && at.length === 0) { add("U001", [...at, k], "defineUI's declaration has no key 'stage': a package shows its own element as a view", stageTip(o[k])); continue; }
      if (k === "emits") { add("U001", [...at, k], `${what} has no key 'emits': a custom element dispatches wb-control, wb-param or wb-edit, which the host checks against the declarations`, "remove emits, and dispatch wb-control ({ control, value }), wb-param or wb-edit from the element"); continue; }
      const mean = didYouMean(k, allowed);
      const m = mean.match(/'(.+)'/);
      if (m) meant.add(m[1]);
      add("U001", [...at, k], `${what} has no key '${k}'.${mean}`, m ? (Object.hasOwn(o, m[1]) ? `remove '${k}': '${m[1]}' is already there` : `write ${m[1]}`) : `use one of: ${allowed.join(", ")}`);
    }
    for (const k of required) if (!(k in o) && !meant.has(k)) add("U001", at, `${what} needs '${k}'`, `add ${k}: …`);
  }

  if (!isObj(decl)) { add("U001", [], "defineUI's second argument is not an object", "pass { views?, layout?, controls?, grips?, actions?, tiles?, annotate? }"); return out; }
  keys(decl, [], TOP, [], "defineUI's declaration");

  /** @type {Type | null} */
  const root = env.state;

  const viewLambda = { params: ["s", "$"], shapes: [root, null], free: env.free, objects: env.globalObjects, aliases: env.aliases };
  /** A lambda's problems, as U007s. */
  function lambda(/** @type {Function} */ fn, /** @type {Array<string | number>} */ at, /** @type {import("./lambda.js").LambdaContext} */ ctx) {
    for (const p of checkLambda(fn, ctx)) out.push({ code: "U007", path: at, message: p.message, tip: p.fix, line: p.line });
  }
  /** A value: a path of one of `kinds`, or a view lambda. */
  function value(/** @type {unknown} */ v, /** @type {Array<string | number>} */ at, /** @type {string[]} */ kinds) {
    const key = String(at.at(-1));
    if (typeof v === "function") return lambda(v, at, viewLambda);
    if (typeof v !== "string") return add("U012", at, `${key} is ${str(v)}; it takes a path or a lambda`, `write a path such as "t", or a lambda (s, $) => …`);
    if (!root) return;
    const r = resolvePath(root, v, env.aliases);
    if ("error" in r) return add("U005", at, r.error, r.fix);
    const got = kindOf(r.type);
    if (!kinds.includes(got)) add("U005", at, `'${v}' is ${describe(got)}; ${key} takes ${kinds.map((k) => (k === "list" ? "a list" : `a ${k}`)).join(" or ")}`, `name a path to ${kinds.join(" or ")}, or write a lambda`);
  }
  const string = (/** @type {unknown} */ v, /** @type {Array<string | number>} */ at) => { if (typeof v !== "string") add("U012", at, `${at.at(-1)} is ${str(v)}, not a string`, `write ${String(at.at(-1))}: "…"`); };
  /** A number in lo..hi (whole if asked); `lo` excluded when `open`. */
  function number(/** @type {unknown} */ v, /** @type {Array<string | number>} */ at, /** @type {number} */ lo, /** @type {number} */ hi, /** @type {{ whole?: boolean, open?: boolean }} */ o = {}) {
    const key = at.at(-1);
    if (typeof v !== "number" || !Number.isFinite(v) || (o.whole && !Number.isInteger(v)) || (o.open ? v <= lo : v < lo) || v > hi) {
      add("U012", at, `${key} is ${str(v)}; it takes ${o.whole ? "a whole number" : "a number"} ${o.open ? `more than ${lo}` : `from ${lo}`}${hi === Infinity ? "" : ` to ${hi}`}`, `write ${String(key)}: ${o.open ? lo + 1 : lo}`);
    }
  }

  // custom elements, of views and on components
  /** @type {Map<string, string>} */
  const tags = new Map();
  function element(/** @type {Record<string, any>} */ o, /** @type {Array<string | number>} */ at) {
    if (!("element" in o)) {
      if ("module" in o) add("U008", [...at, "module"], "a module without an element", `add element: "${env.pkg}-<name>"`);
      return;
    }
    const tag = o.element;
    const prefix = `${env.pkg.toLowerCase()}-`;
    const isTag = tagOk(tag, prefix);
    if (!isTag) {
      add("U008", [...at, "element"], `${str(tag)} is not a custom element tag under the package's prefix '${prefix}'`, `write element: "${prefix}<name>" (lowercase, with a hyphen, starting with the package name)`);
    } else if (tags.has(tag)) {
      add("U008", [...at, "element"], `the tag '${tag}' is used twice (first at ${tags.get(tag)})`, "give each element its own tag");
    } else tags.set(tag, at.join("."));
    const mod = o.module;
    if (!("module" in o)) add("U008", [...at, "element"], `the element ${str(tag)} has no module`, `add module: "./${typeof tag === "string" ? tag : "<file>"}.js", a package file that defines it`);
    else if (typeof mod !== "string" || !MODULE_RE.test(mod)) add("U008", [...at, "module"], `${str(mod)} is not one of the package's files`, `write module: "./<file>.js"`);
    else if (env.moduleText) {
      const text = env.moduleText(mod);
      if (text === null) add("U008", [...at, "module"], `the module '${mod}' is not a readable file in the package`, `write ${mod}, an ES module that calls customElements.define("${tag}", …)`);
      else if (isTag && !definesTag(text, /** @type {string} */ (tag))) add("U008", [...at, "module"], `'${mod}' does not call customElements.define("${tag}", …)`, `define the tag in ${mod}: customElements.define("${tag}", class extends HTMLElement { … })`);
    }
  }

  /** The Event inputs, by name. */
  const events = Object.entries(env.inputs).filter(([, i]) => i.seam?.kind === "event").map(([n]) => n);

  // views: each a custom element (U008) or a render file, with a label, a frame of the Dialect's and checked reads
  const frames = env.frames ?? [];
  /** Each declared view's frame, by view name (null: it declares none). @type {Map<string, string | null>} */
  const viewFrames = new Map();
  /** The views that are panels. @type {Set<string>} */
  const panels = new Set();
  if ("views" in decl) {
    if (!isObj(decl.views)) add("U012", ["views"], "views is not an object of views by name", 'write views: { <view>: { element: "<package>-<tag>", module: "./<file>.js" } }');
    else for (const [n, v] of Object.entries(decl.views)) view(n, v);
  }
  function view(/** @type {string} */ n, /** @type {unknown} */ v) {
    const at = ["views", n];
    if (!IDENT.test(n) || GENERATED_VIEWS.includes(n)) add("U021", at, GENERATED_VIEWS.includes(n) ? `the view name '${n}' is a generated view's name` : `the view name '${n}' is not an identifier`, "name the view with an identifier of your own: a workbench file places it as <part>.view.<view>");
    if (!isObj(v)) return add("U012", at, `the view '${n}' is ${str(v)}, not an object`, 'write { element: "<package>-<tag>", module: "./<file>.js" }');
    if ("panel" in v) { viewFrames.set(n, null); panels.add(n); return panel(n, v, at); }
    viewFrames.set(n, typeof v.frame === "string" && frames.includes(v.frame) ? v.frame : null);
    keys(v, at, VIEW_KEYS, [], `the view '${n}'`);
    // a view is drawn one way: a pure render function in the kit's shell, or a custom element of the package's own
    if ("render" in v && "element" in v) add("U021", at, `the view '${n}' has both render and element: a view is drawn by a render file or by a custom element, not both`, "keep render (a pure function that returns markup), or keep element and module (a custom element, for Canvas and WebGL)");
    else if ("render" in v && "module" in v) add("U021", [...at, "module"], `the view '${n}' has render and module: render names the file itself`, "remove module");
    else if ("render" in v) {
      if (typeof v.render !== "string" || !MODULE_RE.test(v.render)) add("U021", [...at, "render"], `the view '${n}' has render ${str(v.render)}, which is not one of the package's files`, RENDER_FIX);
      else exported(v.render, "render", [...at, "render"], "export function render(snapshot) { return `<markup>`; }");
    } else if (!("element" in v) && !("module" in v)) add("U021", at, `the view '${n}' has neither render nor element`, `${RENDER_FIX}; for boxes and text, panel: "./<file>.js"; or element: "${env.pkg.toLowerCase()}-<name>" and module, for a custom element`);
    else element(v, at);
    if ("fit" in v && !VIEW_FITS.includes(v.fit)) add("U021", [...at, "fit"], `the view '${n}' has fit ${str(v.fit)}, and fit is ${VIEW_FITS.map((f) => `"${f}"`).join(" or ")}`, 'leave fit out to fit the view whole in its cell, or write fit: "width" to fill the width and scroll');
    if ("hits" in v && !VIEW_HITS.includes(v.hits)) add("U021", [...at, "hits"], `the view '${n}' has hits ${str(v.hits)}, and hits is ${VIEW_HITS.map((h) => `"${h}"`).join(", ")}`, 'leave hits out for "marked" (only its Grips, Controls and native controls take the pointer), or write hits: "all" or "none"');
    if ("frame" in v && (typeof v.frame !== "string" || !frames.includes(v.frame))) {
      add("U021", [...at, "frame"], `the view '${n}' draws in the frame ${str(v.frame)}, which the ${env.pkg} Dialect does not declare.${typeof v.frame === "string" ? didYouMean(v.frame, frames) : ""}`, frames.length ? `name one of the Dialect's frames: ${frames.join(", ")}` : "declare the frame in defineDialect's frames, or leave frame out (the view then cannot be stacked and takes no Grips)");
    }
    labelAndReads(v, at);
  }
  /** With the package's files at hand: the view's file is there and exports its function. */
  function exported(/** @type {string} */ file, /** @type {"render" | "layout"} */ name, /** @type {Array<string | number>} */ at, /** @type {string} */ line) {
    if (!env.moduleText) return;
    const text = env.moduleText(file);
    if (text === null) add("U021", at, `the ${name === "layout" ? "panel" : name} file '${file}' is not a readable file in the package`, `write ${file}, an ES module that exports ${name === "layout" ? "layout(snapshot, ui)" : "render(snapshot)"}`);
    else if (!exportsFunction(text, name)) add("U021", at, `'${file}' does not export ${name}`, `add to ${file}: ${line}`);
  }
  /** A panel view: its file, label and reads, and none of what a drawn view has. */
  function panel(/** @type {string} */ n, /** @type {Record<string, any>} */ v, /** @type {Array<string | number>} */ at) {
    keys(v, at, VIEW_KEYS, [], `the view '${n}'`);
    const others = ["render", "element", "module"].filter((k) => k in v);
    if (others.length) add("U021", at, `the view '${n}' has panel and ${others.join(" and ")}: a view is drawn one way, and panel names the file itself`, `keep panel and remove ${others.join(", ")}, or remove panel`);
    else if (typeof v.panel !== "string" || !MODULE_RE.test(v.panel)) add("U021", [...at, "panel"], `the view '${n}' has panel ${str(v.panel)}, which is not one of the package's files`, PANEL_FIX);
    else exported(v.panel, "layout", [...at, "panel"], "export function layout(snapshot, ui) { return ui.col({}, <node>); }");
    for (const k of DRAWN_KEYS) if (k in v) add("U021", [...at, k], `the view '${n}' is a panel and has ${k}: the kit lays a panel out in its cell, in no frame`, `remove ${k}, or draw the view with render`);
    labelAndReads(v, at);
  }
  function labelAndReads(/** @type {Record<string, any>} */ v, /** @type {Array<string | number>} */ at) {
    if ("label" in v) string(v.label, [...at, "label"]);
    if ("reads" in v) {
      if (!isObj(v.reads)) add("U012", [...at, "reads"], "reads is not an object of lambdas by name", "write reads: { <read>: (s, $) => <value> }");
      else for (const [r, fn] of Object.entries(v.reads)) {
        const rat = [...at, "reads", r];
        if (!IDENT.test(r)) add("U021", rat, `the read name '${r}' is not an identifier`, "name it as the element reads it: snapshot.reads.<read>");
        if (typeof fn !== "function") add("U012", rat, `the read '${r}' is ${str(fn)}, not a lambda`, `write ${IDENT.test(r) ? r : "<read>"}: (s, $) => <value>`);
        else lambda(fn, rat, viewLambda);
      }
    }
  }

  // layout: tabs, split and stack over this UI's own views and the generated views
  if ("layout" in decl) {
    const own = [...viewFrames.keys()];
    /** @type {Set<string>} */
    const placed = new Set();
    const { problems } = layoutProblems(decl.layout, ["layout"], (leaf, path, where) => {
      if (isHandle(leaf)) { add("U022", path, `${handleText(leaf)} is a builder's handle: a package's layout names its own views by name, and a workbench file places a part's views by handle`, `name the view: "${handleInfo(leaf).name}"`); return null; }
      if (typeof leaf !== "string") { add("U022", path, `${str(leaf)} is not a view: a layout's leaf is a view's name`, `name one of: ${[...own, ...GENERATED_VIEWS].join(", ")}`); return null; }
      const mine = own.includes(leaf);
      if (!mine && !GENERATED_VIEWS.includes(leaf)) { add("U022", path, `'${leaf}' is no view of this UI and no generated view.${didYouMean(leaf, [...own, ...GENERATED_VIEWS])}`, `name one of: ${[...own, ...GENERATED_VIEWS].join(", ")}`); return null; }
      if (placed.has(leaf)) { add("U022", path, `the view '${leaf}' is placed twice: a view is one element, in one place`, "place each view once"); return null; }
      placed.add(leaf);
      if (where.stack !== null && !mine) { add("U022", path, `a stack holds views with frames, and '${leaf}' is a generated view`, "put the generated view beside the stack: split or tabs"); return null; }
      if (where.stack !== null && panels.has(leaf)) { add("U022", path, `the view '${leaf}' is a panel, which has no frame and cannot be stacked`, "put the panel beside the stack: split or tabs"); return null; }
      if (where.stack !== null && !viewFrames.get(leaf)) { add("U022", path, `the view '${leaf}' is stacked and declares no frame: a stack places each view by its frame`, `give it one: views: { ${leaf}: { …, frame: "<frame>" } }`); return null; }
      return leaf;
    });
    for (const p of problems) add("U022", p.path, p.message, p.tip);
  }

  // controls
  if ("controls" in decl) {
    if (!isObj(decl.controls)) add("U012", ["controls"], "controls is not an object of Controls by name", 'write controls: { <input>: { kind: "<kind>", … } }');
    else for (const [n, c] of Object.entries(decl.controls)) control(n, c);
  }
  /** One Control: its declaration (U017), then its binding by name to the Event input it plays (U015, U016). */
  function control(/** @type {string} */ n, /** @type {unknown} */ c) {
    const at = ["controls", n];
    const before = out.length;
    out.push(...controlProblems(c, at, { files: env.files }));
    if (out.length > before || !isObj(c)) return;
    const input = Object.hasOwn(env.inputs, n) ? env.inputs[n] : null;
    if (!input || input.seam?.kind !== "event") {
      if (c.to !== undefined || c.each !== undefined) {
        if (input) add("U015", at, `'${n}' is a value input of the ${env.pkg} Dialect, not an Event input: a Control with that name would play it`, `rename the Control, or make in.${n} an Event input`);
        return;
      }
      if (c.kind === "record") return add("U015", at, `the record Control '${n}' ${input ? `names in.${n}, a value input (${input.seamText})` : `names no Event input of the ${env.pkg} Dialect.${didYouMean(n, events)} Its Event inputs: ${events.join(", ") || "none"}`}: its record is an Event input's own`, `declare in.${n} as an Event input, Event<{ … }>, or name the Control after the Event input it plays`);
      if (input) return add("U015", at, `the Control '${n}' names in.${n}, a value input (${input.seamText}); a Control plays an Event input`, `declare in.${n} as an Event input, Event<{ … }>, or give the Control a to ("param.<name>" or "arg.<address>") and another name`);
      return add("U015", at, `the Control '${n}' names no Event input of the ${env.pkg} Dialect.${didYouMean(n, events)} Its Event inputs: ${events.join(", ") || "none"}`, `name an Event input, or give it to: "param.<name>" or "arg.<address>" to make it part-local`);
    }
    // a record Control sends the input's own record: there is nothing to compare
    if (c.kind === "record") return;
    const text = controlSeam(c);
    const parsed = /** @type {any} */ (parseSeam(text));
    if (!parsed.ok) return add("U017", at, `the Control '${n}' makes no seam: ${parsed.error}`, "check its buttons, options and carry");
    const cmp = compareSeams(parsed.type, input.seam);
    if (c.each !== undefined && !Object.hasOwn(input.seam.of?.fields ?? {}, "key")) cmp.problems.push(/** @type {any} */ ({ code: "S202", field: "key", message: "a keyed Control (each) sends key: str, which the input does not take" }));
    if (cmp.problems.length) add("U016", at, `the Control '${n}' sends ${printSeam(parsed.type)}, and in.${n} takes ${input.seamText}: ${cmp.problems.map((/** @type {any} */ p) => p.message).join("; ")}`, `change the Control's kind or keys, or in.${n}'s seam, so the record fits${c.each !== undefined ? " (a keyed Control's record has key: str)" : ""}`);
  }

  // grips
  if ("grips" in decl) {
    if (!isObj(decl.grips)) add("U012", ["grips"], "grips is not an object of Grips by name", "write grips: { <grip>: { kind, at, to, … } }");
    else for (const [n, g] of Object.entries(decl.grips)) grip(n, g);
  }
  function grip(/** @type {string} */ n, /** @type {unknown} */ g) {
    const at = ["grips", n];
    const bad = (/** @type {Array<string | number>} */ p, /** @type {string} */ m, /** @type {string} */ tip) => add("U018", p, m, tip);
    if (!isObj(g)) return bad(at, `the Grip '${n}' is ${str(g)}, not an object`, "write { kind, at, to }");
    // a view with a frame draws the Grips of that frame itself (the view contract)
    const gripFrames = [...new Set([...viewFrames.values()].filter((f) => f !== null))];
    if (gripFrames.length === 0) bad(at, `the Grip '${n}' needs a view with a frame: a view draws its Grips, in its frame`, 'give a view a frame: views: { <view>: { …, frame: "<frame>" } }');
    if ("frame" in g) {
      if (typeof g.frame !== "string" || !gripFrames.includes(g.frame)) bad([...at, "frame"], `the Grip '${n}' is in the frame ${str(g.frame)}, which no view of this UI draws in.${typeof g.frame === "string" ? didYouMean(g.frame, gripFrames) : ""}`, gripFrames.length ? `name a frame a view declares: ${gripFrames.join(", ")}` : 'give a view the frame: views: { <view>: { …, frame: "<frame>" } }');
    } else if (gripFrames.length > 1) bad(at, `the Grip '${n}' does not say which frame its points are in, and this UI's views draw in ${gripFrames.length}: ${gripFrames.join(", ")}`, `add frame: "${gripFrames[0]}"`);
    for (const k of Object.keys(g)) if (!GRIP_KEYS.includes(k)) bad([...at, k], `a Grip has no key '${k}'.${didYouMean(k, GRIP_KEYS)}${k === "min" || k === "max" ? " A Grip's range is its target's own: the Grammar's bounds or the param's min and max" : ""}`, `use: ${GRIP_KEYS.join(", ")}`);
    for (const k of ["at", "to", "kind"]) if (!(k in g)) bad(at, `the Grip '${n}' needs '${k}'`, `add ${k}: …`);
    if ("kind" in g && !GRIP_KINDS.includes(g.kind)) bad([...at, "kind"], `${str(g.kind)} is not a Grip kind.${typeof g.kind === "string" ? didYouMean(g.kind, GRIP_KINDS) : ""}`, `use one of: ${GRIP_KINDS.join(", ")}`);
    if (g.kind === "length" && !("axis" in g)) bad(at, `a length Grip needs axis: where one unit of the value moves it`, "add axis: (<item>, s, $) => [<dx>, <dy>]");
    if ((g.kind === "rotate" || g.kind === "scale") && !("center" in g)) bad(at, `a ${g.kind} Grip needs center`, "add center: (<item>, s, $) => [<x>, <y>]");
    if ("unit" in g && g.unit !== "deg" && g.unit !== "rad") bad([...at, "unit"], `unit is ${str(g.unit)}; it is "deg" or "rad"`, 'write unit: "deg"');
    if ("step" in g && !(typeof g.step === "number" && g.step > 0)) bad([...at, "step"], `step is ${str(g.step)}; it takes a number above 0`, "write step: 1");
    if ("label" in g) string(g.label, [...at, "label"]);
    /** @type {Type | null} */
    let item = null;
    if ("each" in g) {
      if (typeof g.each !== "string") bad([...at, "each"], `each is ${str(g.each)}; it names a state list with a max`, 'write each: "<list>"');
      else if (root) {
        const r = resolvePath(root, g.each, env.aliases);
        if ("error" in r) bad([...at, "each"], r.error, r.fix);
        else if (kindOf(r.type) !== "list") bad([...at, "each"], `'${g.each}' is ${describe(kindOf(r.type))}; each names a state list with a max`, "name a list in the Dialect's state");
        else item = /** @type {any} */ (typeof r.type === "object" && "opt" in r.type ? r.type.opt : r.type).list;
      }
    }
    for (const k of ["at", "to", "axis", "center"]) {
      if (!(k in g)) continue;
      if (typeof g[k] !== "function") { bad([...at, k], `${k} is ${str(g[k])}, not a lambda`, `write ${k}: ${"each" in g ? "(<item>, s, $)" : "(s, $)"} => …`); continue; }
      lambda(g[k], [...at, k], "each" in g ? { params: ["item", "s", "$"], shapes: [item, root, null], free: env.free, objects: env.globalObjects, aliases: env.aliases } : viewLambda);
    }
  }

  // actions
  if ("actions" in decl) {
    if (!isObj(decl.actions)) add("U012", ["actions"], "actions is not an object of actions by name", 'write actions: { <action>: { label, module: "./<file>.js", export: "<name>", gives: "file" } }');
    else for (const [n, a] of Object.entries(decl.actions)) action(n, a);
  }
  function action(/** @type {string} */ n, /** @type {unknown} */ a) {
    const at = ["actions", n];
    const bad = (/** @type {Array<string | number>} */ p, /** @type {string} */ m, /** @type {string} */ tip) => add("U019", p, m, tip);
    if (!isObj(a)) return bad(at, `the action '${n}' is ${str(a)}, not an object`, 'write { label, module: "./<file>.js", export: "<name>", gives: "file" }');
    for (const k of Object.keys(a)) if (!ACTION_KEYS.includes(k)) bad([...at, k], `an action has no key '${k}'.${didYouMean(k, ACTION_KEYS)}`, `use: ${ACTION_KEYS.join(", ")}`);
    for (const k of ACTION_KEYS) if (!(k in a)) bad(at, `the action '${n}' needs '${k}'`, `add ${k}: …`);
    if ("label" in a && typeof a.label !== "string") bad([...at, "label"], `label is ${str(a.label)}, not a string`, 'write label: "…"');
    const modOk = typeof a.module === "string" && MODULE_RE.test(a.module);
    if ("module" in a && !modOk) bad([...at, "module"], `${str(a.module)} is not one of the package's files: a module is "./<file>.js"`, 'write module: "./<file>.js"');
    const expOk = typeof a.export === "string" && IDENT.test(a.export);
    if ("export" in a && !expOk) bad([...at, "export"], `${str(a.export)} is not an export's name: it is an identifier`, 'write export: "<name>"');
    if ("gives" in a && !GIVES.includes(a.gives)) bad([...at, "gives"], `gives is ${str(a.gives)}; an action gives "file" or "edits"`, 'write gives: "file"');
    if (modOk && expOk && env.moduleText) {
      const text = env.moduleText(a.module);
      if (text === null) bad([...at, "module"], `the module '${a.module}' is not a readable file in the package`, `write ${a.module}, an ES module that exports ${a.export}`);
      else if (!exportsName(text, a.export)) bad([...at, "export"], `'${a.module}' has no export '${a.export}'`, `export it from ${a.module}: export function ${a.export}({ record, state, params, files, signal, progress, pause }) { … }`);
    }
  }

  // tiles
  if ("tiles" in decl) {
    if (!isObj(decl.tiles)) add("U012", ["tiles"], "tiles is not an object of tiles by id", "write tiles: { <tile>: { title, body } }");
    else for (const [id, t] of Object.entries(decl.tiles)) tile(id, t);
  }
  function tile(/** @type {string} */ id, /** @type {unknown} */ t) {
    const at = ["tiles", id];
    if (!IDENT.test(id)) add("U011", at, `the tile id '${id}' is not an identifier`, "rename the tile, say 'panel'");
    if (!isObj(t)) return add("U012", at, `the tile '${id}' is not an object`, "write { title, body }");
    const { place, ...rest } = t;
    if ("place" in t) add("U001", [...at, "place"], `the tile '${id}' has no key 'place': a tile is { title, body }, and the page shows a part's tiles in that part's panel`, 'remove place; what a layout places is views, with tabs, split and stack: layout: split("row", [<fraction>, <fraction>], "<view>", "<view>")');
    keys(rest, at, ["title", "body"], ["title", "body"], `the tile '${id}'`);
    if ("title" in t) string(t.title, [...at, "title"]);
    if ("body" in t) components(t.body, [...at, "body"]);
  }
  /** A view named by an annotate key; null (and a U003) when it is qualified: this page holds one package, so every qualified name is an error (ui-draft.md, "Naming"). */
  function local(/** @type {string} */ name, /** @type {Array<string | number>} */ at) {
    const dot = name.indexOf(".");
    if (dot < 0) return name;
    const own = name.slice(0, dot) === env.pkg;
    add("U003", at, own ? `'${name}' is qualified; this page holds only '${env.pkg}', so name its views bare` : `'${name}' names another package's view; this page holds only '${env.pkg}'`, `name your own view: ${name.slice(dot + 1)}`);
    return null;
  }
  function components(/** @type {unknown} */ list, /** @type {Array<string | number>} */ at) {
    if (!Array.isArray(list) || list.length === 0) return add("U012", at, `${at.at(-1)} is ${Array.isArray(list) ? "empty" : str(list)}; it takes a list of one or more components`, `write ${String(at.at(-1))}: [{ kind: "stat", label: "…", value: "…" }]`);
    list.forEach((c, i) => component(c, [...at, i]));
  }
  function component(/** @type {unknown} */ c, /** @type {Array<string | number>} */ at) {
    if (!isObj(c)) return add("U012", at, `${str(c)} is not a component`, 'write { kind: "stat", label, value }');
    if (!("kind" in c)) return add("U001", at, "a component needs 'kind'", `add kind: one of ${Object.keys(KINDS).join(", ")}`);
    const spec = KINDS[c.kind];
    if (Object.hasOwn(RETIRED_KINDS, c.kind)) return add("U002", [...at, "kind"], `"${c.kind}" is not a component kind: a tile shows readouts${c.kind === "view" ? ", and a package's picture is a view" : ""}`, RETIRED_KINDS[c.kind]);
    if (!spec || !Object.hasOwn(KINDS, c.kind)) return add("U002", [...at, "kind"], `${str(c.kind)} is not a component kind.${typeof c.kind === "string" ? didYouMean(c.kind, Object.keys(KINDS)) : ""}`, `use one of: ${Object.keys(KINDS).join(", ")}`);
    keys(c, at, ["kind", ...spec.req, ...(spec.opt ?? []), ...ELEMENT_KEYS], spec.req, `a ${c.kind}`);
    const k = (/** @type {string} */ key) => [...at, key];
    if ("label" in c) string(c.label, k("label"));
    if ("unit" in c) string(c.unit, k("unit"));
    if (c.kind === "stat" && "value" in c) value(c.value, k("value"), ["number", "string"]);
    if (c.kind === "stat" && "max" in c) value(c.max, k("max"), ["number"]);
    if ("badIf" in c) value(c.badIf, k("badIf"), ["boolean"]);
    if ("expect" in c) value(c.expect, k("expect"), ["boolean"]);
    if ("y" in c) value(c.y, k("y"), ["number"]);
    if (c.kind === "text" && "value" in c && typeof c.value !== "function") string(c.value, k("value"));
    if (c.kind === "text" && typeof c.value === "function") lambda(c.value, k("value"), viewLambda);
    if ("window" in c) number(c.window, k("window"), 0, Infinity, { open: true });
    if ("limit" in c) number(c.limit, k("limit"), 1, 1000, { whole: true });
    if ("steps" in c) number(c.steps, k("steps"), 2, 50, { whole: true });
    if ("seconds" in c) number(c.seconds, k("seconds"), 0, 3600, { open: true });
    if ("param" in c && (typeof c.param !== "string" || !IDENT.test(c.param))) add("U012", k("param"), `param is ${str(c.param)}; it takes a param's name`, 'write param: "rate"');
    if (c.kind === "runs") {
      if ("from" in c) number(c.from, k("from"), -Infinity, Infinity);
      if ("to" in c) number(c.to, k("to"), -Infinity, Infinity);
      if (typeof c.from === "number" && typeof c.to === "number" && !(c.from < c.to)) add("U012", k("to"), `from ${c.from} is not less than to ${c.to}`, "write from below to");
    }
    if (c.kind === "table") table(c, at);
    element(c, at);
  }
  function table(/** @type {Record<string, any>} */ c, /** @type {Array<string | number>} */ at) {
    /** @type {Type | null} */
    let row = null;
    if ("rows" in c) {
      if (typeof c.rows !== "string") add("U012", [...at, "rows"], `rows is ${str(c.rows)}; it takes a path to a list in state`, 'write rows: "emitters"');
      else if (root) {
        const r = resolvePath(root, c.rows, env.aliases);
        if ("error" in r) add("U005", [...at, "rows"], r.error, r.fix);
        else if (kindOf(r.type) !== "list") add("U005", [...at, "rows"], `'${c.rows}' is ${describe(kindOf(r.type))}; rows takes a list`, "name a list in state");
        else {
          const item = /** @type {any} */ (typeof r.type === "object" && "opt" in r.type ? r.type.opt : r.type).list;
          row = item;
        }
      }
    }
    if (!("columns" in c)) return;
    if (!Array.isArray(c.columns) || c.columns.length === 0) return add("U012", [...at, "columns"], "columns is not a list of one or more columns", 'write columns: ["name", { label: "share", value: (row, s) => … }]');
    for (const [i, col] of c.columns.entries()) {
      const cat = [...at, "columns", i];
      if (typeof col === "string") {
        const fields = row && kindOf(row) === "object" ? /** @type {Record<string, Type>} */ (/** @type {any} */ (typeof row === "object" && "opt" in row ? row.opt : row).struct) : null;
        if (fields && !Object.hasOwn(fields, col)) add("U005", cat, `the rows of '${c.rows}' have no key '${col}'.${didYouMean(col, Object.keys(fields))}`, `use one of: ${Object.keys(fields).join(", ")}`);
        else if (row && !fields) add("U005", cat, `the rows of '${c.rows}' are ${describe(kindOf(row))}, which has no keys`, '{ label, value: (row) => row } shows the item itself');
      } else if (isObj(col) && Object.keys(col).length === 2 && typeof col.label === "string" && typeof col.value === "function") {
        lambda(col.value, [...cat, "value"], { params: ["row", "s", "$"], shapes: [row, root, null], free: env.free, objects: env.globalObjects, aliases: env.aliases });
      } else add("U012", cat, `${typeof col === "function" ? "a bare lambda" : str(col)} is not a column`, 'write a row key ("live") or { label: "share", value: (row, s, $) => … }');
    }
  }

  // annotate
  if ("annotate" in decl) {
    if (!isObj(decl.annotate)) add("U012", ["annotate"], "annotate is not an object", "write annotate: { traces: { … }, params: { … } }");
    else for (const [viewName, marks] of Object.entries(decl.annotate)) annotate(viewName, marks);
  }
  function annotate(/** @type {string} */ viewName, /** @type {unknown} */ marks) {
    const at = ["annotate", viewName];
    const view = local(viewName, at);
    if (view === null) return;
    if (!ANNOTATABLE.includes(view)) {
      return add("U003", at, GENERATED_VIEWS.includes(view) ? `the view '${view}' takes no annotations` : `'${viewName}' is no view.${didYouMean(view, ANNOTATABLE)}`, `annotate ${ANNOTATABLE.join(" or ")}`);
    }
    if (!isObj(marks)) return add("U012", at, `annotate.${viewName} is not an object of annotations by key`, `write ${viewName}: { <key>: { note: "…" } }`);
    for (const [key, a] of Object.entries(marks)) {
      const kat = [...at, key];
      if (view === "traces" && root) {
        const r = resolvePath(root, key, env.aliases);
        if ("error" in r) add("U005", kat, r.error, r.fix);
        else if (kindOf(r.type) !== "number") add("U005", kat, `'${key}' is ${describe(kindOf(r.type))}; a trace is a number in state`, "annotate a number's path");
      }
      if (view === "params" && key !== "*" && !IDENT.test(key)) add("U012", kat, `'${key}' is not a param name`, 'key it by a param name, or "*" for every param');
      if (!isObj(a)) { add("U012", kat, `the annotation '${key}' is not an object`, 'write { note: "…" }'); continue; }
      const marks = view === "params" ? ["note", "badge", "tone", "look", "curve", "step"] : ["note", "badge", "tone"];
      keys(a, kat, marks, [], `the annotation '${key}'`);
      if (!marks.some((m) => m in a)) add("U001", kat, `the annotation '${key}' has none of ${marks.join(", ")}`, 'add note: "…"');
      if ("look" in a && !PARAM_LOOKS.includes(a.look)) add("U012", [...kat, "look"], `look is ${str(a.look)}; a param looks like ${PARAM_LOOKS.join(", ")}`, 'write look: "knob"');
      if ("curve" in a && !CURVES.includes(a.curve)) add("U012", [...kat, "curve"], `curve is ${str(a.curve)}; it is "linear" or "log"`, 'write curve: "log"');
      if ("step" in a && !(typeof a.step === "number" && Number.isFinite(a.step) && a.step > 0)) add("U012", [...kat, "step"], `step is ${str(a.step)}; it takes a number above 0`, "write step: 0.1");
      if ("note" in a) string(a.note, [...kat, "note"]);
      if ("badge" in a) { if (typeof a.badge === "function") lambda(a.badge, [...kat, "badge"], viewLambda); else string(a.badge, [...kat, "badge"]); }
      if ("tone" in a) {
        if (typeof a.tone === "function") lambda(a.tone, [...kat, "tone"], viewLambda);
        else if (!TONES.includes(a.tone)) add("U012", [...kat, "tone"], `${str(a.tone)} is not a tone.${typeof a.tone === "string" ? didYouMean(a.tone, TONES) : ""}`, `use one of: ${TONES.join(", ")}`);
      }
    }
  }
  return out;
}

/**
 * Whether a module's text exports `name`: a function, class or binding declared with export, or a name in an
 * export list (`export { a, b as name }`). A text check, as the custom element check is.
 * @param {string} text @param {string} name
 */
export function exportsName(text, name) {
  const n = name.replace(/\$/g, "\\$");
  if (new RegExp(`\\bexport\\s+(?:async\\s+)?(?:function\\s*\\*?|class|const|let|var)\\s+${n}\\b`).test(text)) return true;
  for (const m of text.matchAll(/\bexport\s*\{([^}]*)\}/g)) {
    for (const part of m[1].split(",")) { const bits = part.trim().split(/\s+as\s+/); if ((bits[1] ?? bits[0]).trim() === name) return true; }
  }
  return false;
}
