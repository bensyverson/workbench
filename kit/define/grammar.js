// defineGrammar: a Grammar definition, checked, to the generated root builder. Each construct instance's
// builder has its slots, its child constructs and (forwarded) its ancestors' methods; an unknown method
// throws B001 at once, everything else is collected with the call site and thrown by `.build()`.

import { validateGrammar, KIT_METHODS, PROBES as PROBE_LIST, OBJECT_PROBES, scopedNamespaces, usedNamespaces, useTips, heldNamespaces } from "./validate-grammar.js";
import { PROGRAM, programOf as behind, programsView, StrictRead } from "./programs.js";
import { analyzeHeld, noteReads, attachKept, noteStray } from "./held.js";
import { readDiagnostics } from "./handle-reads.js";
import { nodesOf, placeIn, judgeUses } from "./tree.js";
import { refuse, isDialect } from "./dialect.js";
import { didYouMean, dialectError, an } from "./codes.js";
import { TAG, kindOf, describe } from "./tags.js";
import { callSite, chainedSite } from "./site.js";
import { GRAMMARS, REPLACED, overrideCall } from "./sites.js";
import { lambdaSource, constSource, found, where } from "./shapes.js";
import { recordOf, matchArgs, openKey, instanceName } from "./record.js";
import { freeNames, paramNames } from "./free.js";
import { FROM_CODES } from "../lower/codes.js";
import { lowerRecord } from "./lower.js";
import { unitOf, inHelper, PLAIN } from "./scope.js";
import { noteRoot, noteCall, noteConvention, misfit } from "./params.js";
import { sideOf, paramSideOf, viewSideOf, viewsOf } from "./handles.js";
import { INPUTS_NS } from "./validate-grammar.js";
import { membersOf, programCalls, memberProblem, frameProblem } from "./families.js";
import { buildTimeShadows } from "../parse/toplevel.js";

/** @import * as T from "./define.js" */
/** @import { Found } from "./shapes.js" */
/** @import { Loc, ArrowFunctionExpression } from "../parse/ast.js" */
/** @import { Construct, Instance, Call } from "./record.js" */
/** @import { CallSite } from "./site.js" */

/** A Program the builder refuses: every diagnostic, the first one's code. */
export class BuildError extends Error {
  /** @param {T.BuildDiagnostic[]} diagnostics */
  constructor(diagnostics) {
    super(diagnostics.map((d) => `${d.code} ${d.file.replace(/^.*\//, "")}:${d.loc.start.line}:${d.loc.start.column + 1} ${d.message}${d.tip ? `\n  tip: ${d.tip}` : ""}`).join("\n"));
    this.name = "BuildError";
    this.diagnostics = diagnostics;
    this.diagnostic = diagnostics[0];
    this.code = diagnostics[0]?.code;
  }
}

/** The Program behind a builder, or undefined for anything else. */
export const programOf = /** @type {(b: unknown) => Program | undefined} */ (behind);

/** Properties a runtime or test library probes on any object; they are not method calls. */
const PROBES = new Set(PROBE_LIST);
/** The namespace unit names (.fn, .const) declare into, beside the Dialect's own names. */
const UNITS = "\0unit";
/** The namespace every stateful construct instance's name is in, whatever its construct. */
const STATES = "\0state";
/** JavaScript globals a lambda author may reach for; B008's tip for one differs from a Program name's. */
const JS_GLOBALS = new Set(["Math", "Number", "JSON", "console", "Object", "Array", "String", "Boolean", "Date", "BigInt", "Symbol", "Reflect", "Intl", "globalThis", "window", "document", "process"]);
const IDENT = /^[A-Za-z_$][\w$]*$/;
/** JavaScript's value globals, which a lambda may not read unless its Dialect declares them, and what to use instead. */
const VALUE_GLOBALS = /** @type {Record<string, string>} */ ({ Infinity: "a large finite number (a top-level constant such as const BIG = 1e9)", NaN: "a finite number", undefined: "a value of the type expected" });

/**
 * @param {string} code @param {string} message @param {string} tip @param {{ file: string, loc: Loc }} at @param {Partial<T.BuildDiagnostic>} [extra]
 * @returns {T.BuildDiagnostic}
 */
const diag = (code, message, tip, at, extra = {}) => ({ code, severity: "error", message, tip, loc: at.loc, range: [0, 0], file: at.file, ...extra });

/**
 * A unit with the keyword its declaration used, when the host said it.
 * @param {{ name: string, kind: "fn" | "const", src: string }} unit @param {Record<string, "const" | "let" | "function">} [keywords]
 */
const keyed = (unit, keywords) => (keywords && Object.hasOwn(keywords, unit.name) ? { ...unit, keyword: keywords[unit.name] } : unit);

/**
 * @param {T.Dialect} dialect @param {T.GrammarDef} def
 * @returns {Builder}
 */
export function defineGrammar(dialect, def) {
  return makeGrammar(dialect, def, false);
}

/**
 * A Grammar of the kit's own: its checks may report the kit's letters, and give a diagnostic `from` and `to`, the two
 * sides it is about. kit/define's index does not export it, so no package's Grammar is one.
 * @param {T.Dialect} dialect @param {T.GrammarDef} def
 * @returns {Builder}
 */
export function defineKitGrammar(dialect, def) {
  return makeGrammar(dialect, def, true);
}

/** @typedef {((...args: unknown[]) => any) & { dialect: T.Dialect, grammar: T.GrammarDef, lower: (record: Record<string, any>) => import("./lower.js").Lowered }} Builder */

/**
 * @param {T.Dialect} dialect @param {T.GrammarDef} def @param {boolean} kits  whether the Grammar is the kit's own
 * @returns {Builder}
 */
function makeGrammar(dialect, def, kits) {
  refuse("defineGrammar", validateGrammar(isDialect(dialect) ? dialect : null, def));
  /** @type {Record<string, Construct>} */
  const cs = {};
  for (const [n, c] of Object.entries(def.constructs)) cs[n] = { name: n, def: c, parent: null, children: [], rejected: {} };
  for (const c of Object.values(cs)) if (c.def.parent) { c.parent = cs[c.def.parent]; c.parent.children.push(c); }
  for (const c of Object.values(cs)) for (let a = /** @type {Construct | null} */ (c); a; a = a.parent) c.rejected = { ...(a.def.rejected ?? {}), ...c.rejected };
  /** @type {Compiled} */
  const g = { kits, dialect, def: /** @type {Record<string, any>} */ (def), constructs: cs, root: cs[def.root], scoped: scopedNamespaces(def.constructs), useTips: useTips(def.constructs, def.shapes ?? {}), uses: usedNamespaces(def.constructs, def.shapes ?? {}), held: heldNamespaces(def.constructs), heldSlots: heldSlots(def.constructs), lower: (record) => lowerRecord(g, record) };
  noteConvention(dialect.def.params);
  const builder = (/** @type {unknown[]} */ ...args) => { const p = new Program(g); return p.open(g.root, null, args, p.site()); };
  return Object.assign(builder, { dialect, grammar: def, lower: g.lower });
}

/**
 * How a Program's code hands a Program over, per program() namespace: each slot that takes one, as its call is
 * written, for the fix of a member named before its Program is held.
 * @param {Record<string, any>} cs
 * @returns {Map<string, string[]>}
 */
function heldSlots(cs) {
  /** @type {Map<string, string[]>} */
  const out = new Map();
  for (const c of Object.values(cs)) for (const [sn, s] of Object.entries(/** @type {Record<string, any>} */ (c.slots ?? {}))) {
    const first = s.args?.[0];
    if (kindOf(first) === "program") out.set(first.ns, [...(out.get(first.ns) ?? []), `.${sn}(<part>${s.args.length > 1 ? ", …" : ""})`]);
  }
  return out;
}

/** A side as a message names one member of it. */
const MEMBER = /** @type {Record<string, [string, string]>} */ ({ out: ["output", "outputs"], in: ["input", "inputs"], frame: ["frame", "frames"], param: ["param", "params"], view: ["view", "views"] });

/**
 * The call a check's `ctx.error(…, { at })` names, in the instance the check belongs to: the call of `at.slot` whose
 * name() argument is `at.name`, or its `at.index`th call (the first when neither is given). A name or index that
 * matches no call is a mistake in the check, so it throws, as an `at` that is not `{ slot, … }` does. A name is
 * compared as the record keys it: a call the builder refused for its name (a number, nothing) is still under that
 * key in the record, so a check that walks its record's names finds every one of them.
 * @param {Instance} inst @param {{ slot: string, name?: string, index?: number }} at @param {string} code
 * @param {Call[]} made  the instance's calls the check sees
 * @returns {{ file: string, loc: Loc }}
 */
function callAt(inst, at, code, made) {
  if (at === null || typeof at !== "object" || typeof at.slot !== "string") throw new Error(`${code}: ctx.error's at must be { slot, name | index }, the slot a string, not ${at !== null && typeof at === "object" ? `one whose slot is ${describe(/** @type {any} */ (at).slot)}` : describe(at)}`);
  const calls = made.filter((c) => c.slot === at.slot);
  const hit = at.name !== undefined ? calls.find((c) => String(c.args[0]) === String(at.name)) : calls[at.index ?? 0];
  if (!hit) throw new Error(`${code}: ctx.error's at names no call: ${instanceName(inst)} has no .${at.slot} call ${at.name !== undefined ? `named '${at.name}'` : `at index ${at.index ?? 0}`}`);
  return hit;
}

/**
 * A host's mistake in `.check(options)` / `.build(options)` throws: it is not the Program's.
 * @param {unknown} o
 */
function checkOptions(o) {
  const x = /** @type {Record<string, unknown>} */ (o);
  const keys = "{ scope?, sources?, places?, buildTime?, buildTimeBindings?, keywords?, shadowed?, file? }";
  if (x === null || typeof x !== "object" || Array.isArray(x)) throw new TypeError(`build(options) and check(options) take ${keys}`);
  for (const k of Object.keys(x)) if (!["scope", "sources", "places", "buildTime", "buildTimeBindings", "keywords", "shadowed", "file"].includes(k)) throw new TypeError(`build(options): unknown key '${k}'; it takes ${keys}`);
  if (x.places !== undefined && (x.places === null || typeof x.places !== "object" || Array.isArray(x.places) || !Object.values(x.places).every((p) => p !== null && typeof p === "object" && typeof /** @type {any} */ (p).src === "string" && Number.isInteger(/** @type {any} */ (p).line) && Number.isInteger(/** @type {any} */ (p).column)))) throw new TypeError("build({ places }): places is an object of each helper's { src, line, column } in the file, by name (helperPlaces(text))");
  if (x.keywords !== undefined && (x.keywords === null || typeof x.keywords !== "object" || Array.isArray(x.keywords) || !Object.values(x.keywords).every((w) => w === "const" || w === "let" || w === "function"))) throw new TypeError("build({ keywords }): keywords is an object of each top-level binding's keyword, \"const\", \"let\" or \"function\", by name");
  if (x.shadowed !== undefined && !(Array.isArray(x.shadowed) && x.shadowed.every((n) => typeof n === "string"))) throw new TypeError("build({ shadowed }): shadowed is a list of names");
  if (x.file !== undefined && typeof x.file !== "string") throw new TypeError("build({ file }): file is the module's source text, the text moduleScope was given");
  if (x.scope !== undefined && (x.scope === null || typeof x.scope !== "object" || Array.isArray(x.scope))) throw new TypeError("build({ scope }): scope is an object of the file's top-level bindings, by name");
  if (x.sources !== undefined && (x.sources === null || typeof x.sources !== "object" || Array.isArray(x.sources) || !Object.values(x.sources).every((s) => typeof s === "string"))) throw new TypeError("build({ sources }): sources is an object of each top-level declaration's initializer text, by name");
  if (x.buildTime !== undefined && !(Array.isArray(x.buildTime) && x.buildTime.every((n) => typeof n === "string"))) throw new TypeError("build({ buildTime }): buildTime is a list of names");
  if (x.buildTimeBindings !== undefined && !(Array.isArray(x.buildTimeBindings) && x.buildTimeBindings.every((n) => typeof n === "string"))) throw new TypeError("build({ buildTimeBindings }): buildTimeBindings is a list of names");
}

/** @typedef {{ kits: boolean, dialect: T.Dialect, def: Record<string, any>, constructs: Record<string, Construct>, root: Construct, scoped: Map<string, string>, uses: Map<string, string>, useTips: Map<string, string>, held: Set<string>, heldSlots: Map<string, string[]>, lower: (record: Record<string, any>) => import("./lower.js").Lowered }} Compiled  `lower` lowers every Runtime Lambda of a record (lower.js), and stands for this builder (handles.js's views) */

/**
 * B004's tip and fix when a lambda of no parameters stands where a value goes: pass its value, which build-time
 * code computes (a param read there is a plain value), `.limit($.topN)` for `.limit(() => $.topN)`.
 * @param {{ code: string, path: Array<string | number> }} e @param {unknown[]} args @param {string} slot
 * @returns {{ tip?: string, fix?: string }}
 */
function valueNotLambda(e, args, slot) {
  const v = e.code === "B004" && e.path.length === 1 ? args[/** @type {number} */ (e.path[0])] : undefined;
  if (typeof v !== "function") return {};
  const r = lambdaSource(v);
  if ("error" in r || r.ast.params.length || r.ast.body.type === "BlockStatement") return {};
  const fix = `.${slot}(${r.src.slice(r.ast.body.range[0], r.ast.body.range[1])})`;
  return { fix, tip: `pass the value, not a lambda: build-time code reads a param as a plain value, ${fix}` };
}

/**
 * The names in a Dialect's types a lambda can call: its vectors (constructors). A nominal scalar is a type
 * name only, so calling it is B008.
 * @param {Record<string, unknown> | undefined} types
 */
const callableTypes = (types) => Object.entries(types ?? {}).filter(([, v]) => kindOf(v) !== "scalar").map(([n]) => n);

class Program {
  /** @param {Compiled} g */
  constructor(g) {
    this.g = g;
    /** @type {T.BuildDiagnostic[]} */
    this.diagnostics = [];
    /** @type {Map<string, Set<string>>} */
    this.names = new Map([[INPUTS_NS, new Set(Object.keys(g.dialect.seams?.in ?? {}))], [UNITS, new Set([...Object.keys(g.dialect.def.intrinsics ?? {}), ...g.dialect.library.map((u) => u.name), ...Object.keys(g.dialect.def.globals ?? {}), ...callableTypes(g.dialect.def.types), ...Object.keys(g.dialect.def.conversions ?? {})])]]);
    /** The names of each namespace a `within` scopes, per instance of its `within` construct. @type {WeakMap<Instance, Map<string, Set<string>>>} */
    this.scopedNames = new WeakMap();
    /** Where each name of a namespace's set was declared: the call's place, its instance and its slot ("" for an opening). @type {WeakMap<Set<string>, Map<string, { at: { file: string, loc: Loc }, inst: Instance, slot: string }>>} */
    this.declaredAt = new WeakMap();
    /** Each call's place in the order the Program made its calls, openings included, whatever instance each is on. @type {WeakMap<object, number>} */
    this.order = new WeakMap();
    this.made = 0;
    /** @type {Instance | null} */
    this.root = null;
    /** @type {Array<{ ast: ArrowFunctionExpression, src: string, what: string, at: { file: string, loc: Loc } }>} */
    this.sources = [];
    /** The text of each Runtime Lambda handed to a slot as a function (not as text), for the shadow scan. @type {string[]} */
    this.handed = [];
    /** The last builder call's site and stack, which a tail call is placed after (site.js). @type {{ site: CallSite, trail: string[] } | null} */
    this.lastCall = null;
    /**
     * The Programs this one holds, by opening name: each with the namespaces it is held in, where it was handed over,
     * and its place in the order of this Program's calls. Holding is not composing: nothing here steps or wires one.
     * @type {Map<string, { program: Program, ns: Set<string>, order: number, at: { file: string, loc: Loc } }>}
     */
    this.held = new Map();
    /** Every Program a call was given where program() goes, taken or refused: each was handed over (strays.js). @type {Set<Program>} */
    this.offered = new Set();
    /**
     * Slot checks not run at their call, because they may read a Program and it may not be finished: run when the
     * Program is analyzed, each with the arguments and the record of its call.
     * @type {Array<{ inst: Instance, call: Call, at: CallSite, args: unknown[], record: Record<string, unknown> }>}
     */
    this.waiting = [];
    /** The name a holder knows it by, where not its opening name (held.js's holdAs). Its record keeps its own. @type {string | undefined} */
    this.alias = undefined;
    /** What a check kept beside the record (held.js's keepBeside), in this analysis. @type {unknown} */
    this.kept = undefined;
  }

  /** How this Program's code hands a Program over: each slot of its Grammar that takes one, as its call is written. @returns {string[]} */
  takes() { return [...this.g.heldSlots.values()].flat(); }

  /** The name a holder declares it under: its opening name, unless the kit holds it under another (held.js's holdAs). */
  heldName() { return this.alias ?? (this.root ? instanceName(this.root) : ""); }

  /**
   * Takes a Program handed to a program() argument: its name is declared in the spec's namespace (B002, B004), and is
   * one no other Program held here has, since `ctx.programs` and the record key them by name.
   * @param {Found["programs"][number]} h @param {Instance} inst @param {{ file: string, loc: Loc }} at @param {string} slot @param {string} what
   */
  hold(h, inst, at, slot, what) {
    if (h.program === this) { this.diagnostics.push(diag("B004", `${what}, .${slot}: a Program cannot hold itself`, "hand over another Program's builder chain", at, { arg: 0 })); return; }
    const before = this.held.get(h.name);
    if (before && before.program !== h.program) { this.diagnostics.push(diag("B002", `${what}, .${slot}: '${h.name}' already names another Program this one holds; their handles and ctx.programs could not tell the two apart`, "rename one of the two Programs", at, { arg: 0 })); return; }
    if (!this.declare(/** @type {any} */ ({ ns: h.ns }), inst, h.name, at, false, slot)) return;
    if (before) before.ns.add(h.ns);
    else this.held.set(h.name, { program: h.program, ns: new Set([h.ns]), order: this.made, at: { file: at.file, loc: at.loc } });
  }

  /**
   * The Programs a check may read: a slot's check, those handed over before its call and those its own arguments
   * name; a construct's, all of them.
   * @param {Call} [call]
   * @returns {Program[]}
   */
  visible(call) {
    const all = [...this.held.values()];
    if (!call) return all.map((h) => h.program);
    const named = new Set([...call.found.programs, ...call.found.handles, ...call.found.refs].map((x) => x.program).filter(Boolean));
    const n = this.order.get(call) ?? Infinity;
    return all.filter((h) => h.order < n || named.has(h.program)).map((h) => h.program);
  }

  /** The members a held Program has on a side, or null where its builder does not know them. @param {Program} p @param {string} side @returns {string[] | null} */
  membersOf(p, side) {
    const seams = /** @type {Record<string, any>} */ (p.g.dialect.seams ?? {});
    if (side === "param") return [...p.declared().keys()];
    if (side === "view") { const views = viewsOf(p.g.lower); return views ? Object.keys(views) : null; }
    return [...Object.keys((side === "frame" ? seams.frames : seams[side]) ?? {}), ...Object.keys(seams.families?.[side] ?? {})];
  }

  /** The members one of this Program's port families has now. @param {"out" | "in"} side @param {string} name */
  familyMembers(side, name) { return membersOf(this.g.dialect.seams.families[side][name], programCalls(this)); }

  /**
   * B003 for each handle and each Program ref of a call that names nothing this Program holds: a Program not handed
   * to a program() argument of the namespace (resolved forward: it may be handed over after the call), a member the
   * part lacks, a port of another kind than the place takes. A Program that did not build (`failed`) is not judged.
   * @param {Instance} inst @param {Call} call @param {Set<Program>} [failed]
   * @returns {T.BuildDiagnostic[]}
   */
  heldProblems(inst, call, failed = new Set()) {
    /** @type {T.BuildDiagnostic[]} */
    const out = [];
    const at = { file: call.file, loc: call.loc };
    const head = `${inst.construct.name} '${instanceName(inst)}'${call.slot === "(opens)" ? "" : `, .${call.slot}`}: `;
    const arg = (/** @type {Array<string | number>} */ path) => ({ arg: path.length === 1 ? /** @type {number} */ (path[0]) : path });
    const holds = (/** @type {string} */ ns, /** @type {unknown} */ p) => [...this.held.values()].some((h) => h.program === p && h.ns.has(ns));
    /** @param {string} ns @param {string} name @param {Array<string | number>} path */
    const notHeld = (ns, name, path) => {
      const names = [...this.held].filter(([, h]) => h.ns.has(ns)).map(([n]) => n);
      const twin = names.includes(name) ? `: the ${ns} '${name}' it holds is another Program of that name` : "";
      const ways = (this.g.heldSlots.get(ns) ?? []).map((w) => w.replace("<part>", IDENT.test(name) ? name : "<part>"));
      out.push(diag("B003", `${head}${where(path)}: this Program holds no ${ns} '${name}'${twin}.${twin ? "" : didYouMean(name, names)}`, `hand the Program over, before or after this call: ${ways.join(" or ")}`, at, arg(path)));
    };
    for (const r of call.found.refs) if (this.g.held.has(r.ns) && !holds(r.ns, r.program)) notHeld(r.ns, r.value, r.path);
    for (const h of call.found.handles) {
      const stray = !holds(h.of, h.program);
      if (h.form) noteStray(h.form, stray);
      if (stray) { notHeld(h.of, h.part, h.path); continue; }
      const p = /** @type {Program} */ (h.program);
      if (failed.has(p)) continue;
      const [one, many] = MEMBER[h.side];
      const members = this.membersOf(p, h.side);
      if (members === null) { out.push(diag("B003", `${head}${where(h.path)}: ${h.part}.${h.side}.${h.name} names a view, and no UI is defined for the ${p.g.dialect.name} Grammar, so its builder knows no view`, `define the package's UI before a Program names its views: defineUI(<builder>, { views: { ${h.name}: { <…> } } })`, at, arg(h.path))); continue; }
      const family = h.family || h.member !== undefined ? p.g.dialect.seams.families[/** @type {"out" | "in"} */ (h.side)][h.name] : undefined;
      if (!family && !members.includes(h.name)) {
        const none = h.side === "param" ? `'${h.part}' declares no params` : `the ${p.g.dialect.name} Dialect declares no ${many}`;
        out.push(diag("B003", `${head}${where(h.path)}: ${h.part} has no ${one} '${h.name}'.${didYouMean(h.name, members)}`, members.length ? `name one of ${h.part}'s ${many}: ${members.join(", ")}` : none, at, arg(h.path)));
        continue;
      }
      if (h.member !== undefined) {
        const bad = memberProblem(h, /** @type {T.Family} */ (family), p.familyMembers(/** @type {"out" | "in"} */ (h.side), h.name));
        if (bad) { out.push(diag("B003", `${head}${where(h.path)}: ${bad.message}`, bad.tip, at, arg(h.path))); continue; }
      }
      const ports = /** @type {Record<string, any>} */ (/** @type {any} */ (p.g.dialect.seams)[h.side] ?? {});
      const isEvent = (/** @type {string} */ n) => ports[n].seam.kind === "event";
      // asked only where the place takes one kind, which is a place for an out or an in
      const event = h.kind === undefined ? undefined : family ? family.family === "to" || family.seam?.kind === "event" : isEvent(h.name);
      if (event === undefined || event === (h.kind === "event")) {
        const framed = frameProblem(this.g.dialect, p.g.dialect, h);
        if (framed) out.push(diag("B022", `${head}${where(h.path)}: ${framed.message}`, framed.tip, at, arg(h.path)));
        continue;
      }
      const said = (/** @type {boolean} */ e) => `${e ? "an Event" : "a value"} ${one}`;
      const fit = Object.keys(ports).filter((n) => isEvent(n) === (h.kind === "event"));
      out.push(diag("B003", `${head}${where(h.path)}: '${h.name}${h.member !== undefined ? `.${h.member}` : ""}' is ${said(event)} of ${h.part}; this takes ${said(h.kind === "event")}${fit.length ? `: ${fit.map((n) => `'${n}'`).join(", ")}` : `, and the ${p.g.dialect.name} Dialect declares none`}.`, fit.length ? `name one of ${h.part}'s: ${fit.map((n) => `${h.part}.${h.side}.${n}`).join(", ")}` : `the ${p.g.dialect.name} Dialect declares no ${said(h.kind === "event").replace(/^an? /, "")}s`, at, arg(h.path)));
    }
    return out;
  }

  /**
   * Runs a check. A read of `ctx.programs` by a name that is not there stops it: the refusal (D037) is already among
   * the diagnostics. Anything else a check throws is its own bug and escapes, as before. Where the Grammar holds
   * Programs, a check that returns a Promise is refused (D038): what it reads or says after an await would be lost.
   * @param {Instance} inst @param {string | null} slot  null for a construct's check @param {{ file: string, loc: Loc }} at
   * @param {ReturnType<Program["context"]>} context @param {(ctx: any) => unknown} check
   */
  runCheck(inst, slot, at, context, check) {
    let out;
    try { out = check(context.ctx); } catch (e) { if (!(e instanceof StrictRead)) throw e; }
    if (!this.g.held.size || typeof (/** @type {any} */ (out)?.then) !== "function") return;
    context.over();
    /** @type {PromiseLike<unknown>} */ (out).then(undefined, () => {}); // its rejection is this refusal's, not an unhandled one
    this.diagnostics.push(diag("D038", `the check of ${inst.construct.name} '${instanceName(inst)}'${slot === null ? "" : `, .${slot}`} returned a Promise: a check is synchronous, and what it reads or says after an await is lost`, "remove async and await from the check, in your Grammar", at));
  }

  /** Where the builder call being made is, told from the call before it (site.js's chainedSite). @returns {CallSite} */
  site() {
    this.lastCall = chainedSite(this.lastCall);
    return this.lastCall.site;
  }

  /**
   * Opens a construct instance under `parent` and returns its builder.
   * @param {Construct} c @param {Instance | null} parent @param {unknown[]} args @param {CallSite} at
   */
  open(c, parent, args, at) {
    if (parent) noteCall(this, `${c.name} ${JSON.stringify(typeof args[0] === "string" ? args[0] : c.name)}`);
    else noteRoot(this, typeof args[0] === "string" ? `${c.name} '${args[0]}'` : c.name, at);
    const specs = /** @type {T.Tagged[]} */ (c.def.opens ?? []);
    const { args: made, found: f } = matchArgs(specs, args, this.g.def.shapes, this.g.held);
    /** @type {Record<string, unknown>} */
    const opened = {};
    specs.forEach((s, i) => { if (i < made.length) opened[openKey(s, i)] = made[i]; });
    /** @type {Instance} */
    const inst = { construct: c, opened, parent, children: [], calls: [], loc: at.loc, file: at.file, ...(at.after ? { after: at.after } : {}) };
    this.report(f.errors.filter((e) => !this.knockOn(e, inst, "")), c.name, at);
    let named = true;
    specs.forEach((s, i) => { if (s[TAG] === "name" && typeof made[i] === "string") named = this.declare(/** @type {T.NameTag} */ (s), inst, made[i], at, parent === null, "") && named; });
    // a name its namespace refused already is one mistake: the state namespace would only say it again
    if (c.def.state && named) this.declareState(c, instanceName(inst), at);
    /** @type {Call} */
    const call = { slot: "(opens)", args: made, loc: at.loc, file: at.file, ...(at.after ? { after: at.after } : {}), found: f };
    this.track(call, at);
    this.order.set(call, this.made++);
    /** @type {any} */ (inst).openCall = call;
    if (parent) parent.children.push(inst); else this.root = inst;
    return this.builder(inst);
  }

  /** @param {Found["errors"]} errors @param {string} what @param {{ file: string, loc: Loc }} at */
  report(errors, what, at) {
    for (const e of errors) this.diagnostics.push(diag(e.code, `${what}: ${e.message}`, e.tip ?? (e.code === "B007" ? "pass an arrow function, (x) => …, or its source text" : "pass a value of the shape the slot declares"), at, { arg: e.path.length === 1 ? /** @type {number} */ (e.path[0]) : e.path, ...(e.lambda ? { lambda: e.lambda } : {}), ...(e.severity ? { severity: e.severity } : {}), ...(/** @type {{ fix?: string }} */ (e).fix ? { fix: /** @type {{ fix?: string }} */ (e).fix } : {}) }));
  }

  /**
   * Declares a name; B002 when its namespace has it. Returns whether it was declared.
   * @param {T.NameTag | null} spec  null for a unit
   * @param {Instance} inst  the instance the call is on (or the one being opened)
   * @param {string} value @param {{ file: string, loc: Loc }} at
   * @param {boolean} [label]  the root's opening name, the Program's own name, so any non-empty string (`domain-warp`)
   * @param {string} [slot]  the slot whose call declares it; "" for an opening argument
   */
  declare(spec, inst, value, at, label = false, slot = "") {
    const ns = spec === null ? UNITS : typeof spec.ns === "string" ? spec.ns : inst.construct.name;
    if (label ? value.trim() === "" : !IDENT.test(value)) { this.diagnostics.push(diag("B004", `${label ? "an empty name" : `'${value}' is not a name: a name is an identifier`}`, "use letters, digits, _ and $, not starting with a digit", at)); return false; }
    const { set, owner } = this.namespace(ns, inst);
    if (set.has(value)) {
      const dialect = spec === null && this.g.dialect.library.some((u) => u.name === value) ? "the Library" : spec === null && this.ownNames().has(value) ? `the ${this.g.dialect.name} Dialect` : null;
      const within = owner ? ` in ${owner.construct.name} '${instanceName(owner)}'` : "";
      this.diagnostics.push(diag("B002", dialect ? `'${value}' is already defined by ${dialect}; a second one would replace it${dialect === "the Library" ? " inside the Library too" : ""}` : `'${value}' is already declared${ns === UNITS ? " as a helper or constant" : ` as ${an(ns)}${within}`}`, `rename it`, at));
      return false;
    }
    set.add(value);
    const places = this.declaredAt.get(set) ?? new Map();
    this.declaredAt.set(set, places.set(value, { at: { file: at.file, loc: at.loc }, inst, slot }));
    return true;
  }

  /**
   * The names declared so far in a namespace, as seen from an instance: the whole Program's, or for a namespace
   * a `within` scopes, those of the nearest enclosing instance of that construct (`owner`, the instance itself
   * included; null when none encloses it).
   * @param {string} ns @param {Instance} inst
   * @returns {{ set: Set<string>, owner: Instance | null }}
   */
  namespace(ns, inst) {
    const within = this.g.scoped.get(ns);
    if (within === undefined) {
      const set = this.names.get(ns) ?? new Set();
      this.names.set(ns, set);
      return { set, owner: null };
    }
    let owner = /** @type {Instance | null} */ (inst);
    while (owner && owner.construct.name !== within) owner = owner.parent;
    if (!owner) return { set: new Set(), owner: null };
    const byNs = this.scopedNames.get(owner) ?? new Map();
    this.scopedNames.set(owner, byNs);
    const set = byNs.get(ns) ?? new Set();
    byNs.set(ns, set);
    return { set, owner };
  }

  /**
   * Declares a stateful instance's name; B002 when another stateful instance has it, since stateOf(name) and
   * `states` find an instance by name alone.
   * @param {Construct} c @param {string} value @param {{ file: string, loc: Loc }} at
   */
  declareState(c, value, at) {
    const set = this.names.get(STATES) ?? new Set();
    this.names.set(STATES, set);
    if (set.has(value)) this.diagnostics.push(diag("B002", `'${value}' already names a construct with state; stateOf('${value}') could not tell the two apart`, `rename this ${c.name}`, at));
    else set.add(value);
  }

  /**
   * Whether a shape's B004 for a number that is not finite is said better elsewhere, so one mistake is one
   * diagnostic: a param's declared value is held to its declaration below, which names the param; and a value
   * that is a refused declared value (`$` answers it) is that refusal's knock-on.
   * @param {Found["errors"][number]} e @param {Instance} inst @param {string} slot
   */
  knockOn(e, inst, slot) {
    if (!e.finite) return false;
    const param = inst === this.root && slot === this.paramSlot();
    if (param && e.path.length === 2 && e.path[0] === 1 && e.path[1] === "value") return true;
    return [...this.declared().values()].some((d) => d !== null && typeof d === "object" && Object.is(/** @type {{ value?: unknown }} */ (d).value, e.value));
  }

  /** The params declared so far, by name: each declaration, its `value` the default (for run). */
  declared() {
    const slot = this.paramSlot();
    /** @type {Map<string, unknown>} */
    const out = new Map();
    for (const c of this.root?.calls ?? []) if (slot !== undefined && c.slot === slot && typeof c.args[0] === "string") out.set(c.args[0], c.args[1]);
    return out;
  }

  /**
   * Puts the host's values into the params' declarations, so the record says what was built (run checked them).
   * @param {Record<string, unknown>} values
   */
  useValues(values) {
    const slot = this.paramSlot();
    for (const c of this.root?.calls ?? []) {
      const [n, decl] = c.args;
      if (slot !== undefined && c.slot === slot && typeof n === "string" && Object.hasOwn(values, n) && decl !== null && typeof decl === "object") {
        // the text still holds the declared value: sites.js's siteOf reports it as the param's `source`
        const replaced = REPLACED.get(this) ?? new Map();
        replaced.set(`param.${n}`, /** @type {{ value?: unknown }} */ (decl).value);
        REPLACED.set(this, replaced);
        c.args = [n, { ...decl, value: values[n] }, ...c.args.slice(2)];
      }
    }
  }

  /** The root slot that declares params, if the Grammar names one. @returns {string | undefined} */
  paramSlot() { return this.g.def.params?.slot; }

  /** The Dialect's params convention. */
  dialectParams() { return this.g.dialect.def.params; }

  /** The Dialect's own names, which units may not take. */
  ownNames() {
    const d = this.g.dialect.def;
    return new Set([...Object.keys(d.intrinsics ?? {}), ...Object.keys(d.globals ?? {}), ...Object.keys(d.types ?? {}), ...Object.keys(d.conversions ?? {})]);
  }

  /** Remembers a call's lambdas for the free-name rule. @param {Call} call @param {{ file: string, loc: Loc }} at */
  track(call, at) {
    for (const l of call.found.lambdas) this.sources.push({ ast: l.ast, src: l.src, what: `the ${l.convention} lambda${l.key ? ` '${l.key}'` : ""}`, at });
    for (const l of call.found.lambdas) if (l.given === "function") this.handed.push(l.src);
  }

  /**
   * A builder method call: a slot of `inst`. An argument override of this call (sites.js's overrideCall) is put in
   * here, before anything reads the arguments, so the call is made as if its text held the value.
   * @param {Instance} inst @param {string} slot @param {unknown[]} given  the arguments the text gives
   */
  call(inst, slot, given) {
    const at = this.site();
    const c = inst.construct;
    const s = c.def.slots[slot];
    const what = `${c.name} '${instanceName(inst)}'`;
    // the call the build-time reads made since the last one land on: the count of this slot's earlier calls, as its
    // lambdas' ids have it
    const nth = inst.calls.filter((x) => x.slot === slot).length;
    const tag = this.tagOf(inst);
    noteCall(this, `${tag}.${slot}${s.once ? "" : `#${nth}`}`);
    const offer = kindOf(s.args?.[0]) === "program" ? programOf(given[0]) : undefined;
    if (offer) this.offered.add(offer);
    if (s.once && inst.calls.some((x) => x.slot === slot)) {
      this.diagnostics.push(diag("B006", `${what} already has ${an(slot)}: .${slot}(…) may be called once`, `remove the second .${slot}(…)`, at));
      return;
    }
    // a record: "calls" construct numbers every call, a once slot's too (lower.js's instancesOf)
    const over = overrideCall(this, tag, slot, s.once && c.def.record !== "calls" ? null : nth, s, given, this.g.def.shapes, this.g.held);
    const args = over ? over.args : given;
    const before = this.diagnostics.length;
    /** @type {Call} */
    let call;
    if (s.kind === "unit") {
      const [n, src] = args;
      if (typeof n !== "string") { this.diagnostics.push(diag("B004", `${what}: .${slot}(name, source) takes the name as a string, not ${typeof n}`, `.${slot}("name", …)`, at)); return; }
      this.declare(null, inst, n, at);
      const r = s.unit === "fn" ? lambdaSource(src) : constSource(src);
      if ("error" in r) { this.diagnostics.push(diag("B007", `${what}: .${slot}('${n}'): ${r.error}`, s.unit === "fn" ? `.${slot}("${n}", (x) => …)` : `.${slot}("${n}", "0.5")`, at, /** @type {{ src?: string, loc?: Loc }} */ (r).src !== undefined ? { lambda: { src: /** @type {string} */ (/** @type {any} */ (r).src), ...(/** @type {any} */ (r).loc ? { loc: /** @type {any} */ (r).loc } : {}) } } : {})); return; }
      call = { slot, args: [n, r.src], loc: at.loc, file: at.file, ...(at.after ? { after: at.after } : {}), found: found() };
      this.sources.push({ ast: r.ast, src: r.src, what: `the ${s.unit === "fn" ? "helper" : "constant"} '${n}'`, at });
      if (s.unit === "fn" && typeof src === "function") this.handed.push(r.src);
    } else {
      const specs = /** @type {T.Tagged[]} */ (s.args);
      const m = matchArgs(specs, args, this.g.def.shapes, this.g.held);
      m.found.errors = m.found.errors.filter((e) => !this.knockOn(e, inst, slot));
      for (const e of m.found.errors) Object.assign(e, valueNotLambda(e, args, slot));
      // text where a handle goes, the call's one argument: the fix is the same call with the handle written
      for (const e of m.found.errors) if (e.unquote !== undefined && e.path.length === 1 && args.length === 1) e.fix = `.${slot}(${e.unquote})`;
      this.report(m.found.errors, `${what}, .${slot}${over?.addresses.length ? ` (the override of ${over.addresses.join(", ")})` : ""}`, at);
      if (inst === this.root && slot === this.paramSlot() && typeof args[0] === "string" && PROBES.has(args[0]) && !OBJECT_PROBES.includes(args[0])) {
        const via = this.dialectParams()?.name ?? "$";
        this.diagnostics.push(diag("B004", `${what}, .${slot}: '${args[0]}' cannot name a param: runtimes and test libraries probe it on every object, so ${via}.${args[0]} would not read the param`, `rename the param, .${slot}("${args[0]}Value", …)`, at, { arg: 0 }));
      }
      specs.forEach((sp, i) => { if (sp[TAG] === "name" && typeof m.args[i] === "string") this.declare(/** @type {T.NameTag} */ (sp), inst, /** @type {string} */ (m.args[i]), at, false, slot); else if (sp[TAG] === "name" && i < args.length) this.diagnostics.push(diag("B004", `${what}, .${slot}: argument ${i + 1} must be a name (a string), not ${typeof args[i]}`, `.${slot}("name", …)`, at)); });
      for (const h of m.found.programs) this.hold(h, inst, at, slot, what);
      call = { slot, args: m.args, loc: at.loc, file: at.file, ...(at.after ? { after: at.after } : {}), found: m.found };
      this.track(call, at);
    }
    inst.calls.push(call);
    this.order.set(call, this.made++);
    over?.made(call);
    this.checkCall(inst, call, at, before);
  }

  /**
   * The checks a call's arguments meet once they fit the slot's shapes: the slot's own `check`, and a param
   * declaration's fit to itself. Each runs only while nothing since `before` refused the call.
   *
   * A slot's check may read the Programs held, and a builder chain handed over may still grow. So while the call has a
   * Program to read (one held, or one its arguments name), both wait for the whole Program (analyze).
   * @param {Instance} inst @param {Call} call @param {CallSite} at @param {number} before  the diagnostics' length before the call
   */
  checkCall(inst, call, at, before) {
    if (this.refusedSince(before)) return;
    if (typeof inst.construct.def.slots[call.slot].check === "function") {
      if (this.held.size || this.heldProblems(inst, call).length) { this.waiting.push({ inst, call, at, args: call.args, record: this.record() }); return; }
      this.slotCheck(inst, call, call.args, at, this.record());
      if (this.refusedSince(before)) return;
    }
    this.holdToDeclaration(inst, call.slot, call.args, at);
  }

  /** Whether an error was collected since the diagnostics were `before` long. @param {number} before */
  refusedSince(before) { return this.diagnostics.slice(before).some((d) => d.severity === "error"); }

  /** @param {Instance} inst @param {Call} call @param {unknown[]} args @param {CallSite} at @param {Record<string, unknown>} record  the record as of the call */
  slotCheck(inst, call, args, at, record) {
    const { slot } = call;
    this.runCheck(inst, slot, at, this.context(at, args, record, inst, call), (ctx) => inst.construct.def.slots[slot].check({ slot, args }, ctx));
  }

  /**
   * A param's declared value is held to its own declaration, as run() holds a host value; a Dialect's check that
   * refused the call already (fields' F001 for a value outside its range) says it more precisely.
   * @param {Instance} inst @param {string} slot @param {unknown[]} args @param {{ file: string, loc: Loc }} at
   */
  holdToDeclaration(inst, slot, args, at) {
    const [n, decl] = args;
    if (inst !== this.root || slot !== this.paramSlot() || decl === null || typeof decl !== "object") return;
    const why = misfit(/** @type {Record<string, unknown>} */ (decl).value, /** @type {Record<string, unknown>} */ (decl));
    if (why) this.diagnostics.push(diag("B004", `${inst.construct.name} '${instanceName(inst)}', .${slot}: '${n}' ${why}, the value its declaration gives it`, "make the declared value fit its own declaration: a finite number, inside min..max, one of options", at, { arg: 1 }));
  }

  /**
   * The `ctx` a check receives, and `over`, which ends it once its check has returned a Promise: nothing the check says
   * or reads after that is collected.
   * @param {{ file: string, loc: Loc }} at @param {unknown[]} args @param {Record<string, unknown>} program
   * @param {Instance} inst  the instance the check belongs to, whose calls `ctx.error`'s `at` and `ctx.nodes` name
   * @param {Call} [call]  a slot's own check: its call, and it sees no call made after it
   */
  context(at, args, program, inst, call) {
    /** @type {unknown} */
    let programs;
    let over = false;
    const self = this;
    const made = () => (call ? inst.calls.filter((c) => /** @type {number} */ (this.order.get(c)) <= /** @type {number} */ (this.order.get(call))) : inst.calls);
    /** One of the check's refusals or warnings, collected at its place. @param {"error" | "warning"} severity */
    const says = (severity) => (/** @type {string} */ code, /** @type {string} */ message, /** @type {T.ErrorOptions | string} */ o = {}) => {
      if (over) return;
      const d = dialectError("check", code, message, typeof o === "string" ? { tip: o } : o, args, this.g.kits);
      // the two sides a diagnostic of the kit's own is about
      const { from, to } = /** @type {{ from?: object, to?: object }} */ (this.g.kits && typeof o === "object" ? o : {});
      const place = typeof o === "object" && o.at !== undefined ? callAt(inst, o.at, code, made()) : at;
      // a place inside that call (a node's at): said in the message as B004 says it
      const inside = typeof o === "object" && o.at !== undefined ? placeIn(o.at, code) : null;
      this.diagnostics.push(/** @type {T.BuildDiagnostic} */ ({ ...d, severity, ...(from ? { from } : {}), ...(to ? { to } : {}), ...(inside ? { message: `${where(inside)}: ${d.message}`, arg: inside.length === 1 ? /** @type {number} */ (inside[0]) : inside } : {}), loc: place.loc, range: [0, 0], file: place.file }));
    };
    const ctx = {
      program,
      state: undefined,
      /** What this check may read of the Programs its Program holds (programs.js): made when first read. */
      get programs() {
        return programs ??= programsView(self.visible(call), (d) => { if (!over) self.diagnostics.push(diag(d.code, d.message, d.tip, d)); });
      },
      /**
       * Every value of a named shape in the arguments of a slot's calls (tree.js's nodesOf): in a slot's own check,
       * its call's; in a construct's, those of every call of the slot it names.
       * @param {string} [slot]
       */
      nodes: (/** @type {string} */ slot) => {
        const tag = this.tagOf(inst);
        if (slot === undefined && call) return nodesOf(tag, inst, call);
        if (typeof slot !== "string") throw new Error(`ctx.nodes takes the name of a slot of ${inst.construct.name}: ctx.nodes("<slot>")`);
        if (!Object.hasOwn(inst.construct.def.slots ?? {}, slot)) throw new Error(`ctx.nodes("${slot}"): ${inst.construct.name} has no slot '${slot}'`);
        return made().filter((c) => c.slot === slot).flatMap((c) => nodesOf(tag, inst, c));
      },
      /** `(code, message, options | tip)`: the check refuses. */
      error: says("error"),
      /** As `error`: reported with the errors, and stopping nothing. */
      warn: says("warning"),
    };
    noteReads(ctx, () => self.visible(call), self);
    return { ctx, over: () => { over = true; } };
  }

  /** The record so far. */
  record() {
    const r = recordOf(/** @type {Instance} */ (this.root));
    GRAMMARS.set(r, this.g);
    const replaced = REPLACED.get(this);
    if (replaced) REPLACED.set(r, replaced);
    return r;
  }

  /**
   * Every diagnostic: those collected at the calls, then the Program-wide ones (B003, B005, B008, construct checks,
   * module scope), and the units the scope's bindings resolved to.
   *
   * The Programs this one holds are analyzed first, each once however many Programs of the build hold it (`seen`),
   * and their diagnostics come first, each at its own place. While one of them did not build, this one is not built
   * either: no check of it runs (a check may read any of them) and nothing that names the failed one is judged.
   * @param {T.BuildOptions} [options]
   * @param {Map<Program, { failed: boolean, units: Array<{ name: string, kind: "fn" | "const", src: string }> } | null>} [seen]  each Program analyzed in this build, null while it is being analyzed
   * @returns {{ diagnostics: T.BuildDiagnostic[], units: Array<{ name: string, kind: "fn" | "const", src: string }> }}
   */
  analyze(options = {}, seen = new Map()) {
    checkOptions(options);
    const saved = this.diagnostics;
    this.diagnostics = [...saved];
    /** @type {T.BuildDiagnostic[]} */
    const theirs = [];
    /** @type {Set<Program>} */
    const failed = new Set();
    const mine = { failed: false, units: /** @type {Array<{ name: string, kind: "fn" | "const", src: string }>} */ ([]) };
    seen.set(this, null);
    this.kept = undefined;
    try {
      for (const [n, h] of this.held) {
        if (!seen.has(h.program)) theirs.push(...analyzeHeld(h.program, options, seen));
        const result = seen.get(h.program);
        // still being analyzed: it holds this Program, directly or through others
        if (result === null) this.diagnostics.push(diag("B004", `${this.g.root.name} '${this.heldName()}': the Program '${n}' it holds holds it in turn, so it holds itself`, "a Program may hold another, never itself: hand over a Program that does not hold this one", h.at, { arg: 0 }));
        if (!result || result.failed) failed.add(h.program);
      }
      const record = this.record();
      // The units come first so the root's check can read them; their diagnostics still follow the checks'.
      const mark = this.diagnostics.length;
      const units = this.checkFreeNames(record, options);
      const free = this.diagnostics.splice(mark);
      const whole = units.length ? { ...record, units: [...units, .../** @type {unknown[]} */ (record.units ?? [])] } : record;
      for (const w of this.waiting) {
        const before = this.diagnostics.length;
        if (!failed.size && !this.heldProblems(w.inst, w.call).length) this.slotCheck(w.inst, w.call, w.args, w.at, w.record);
        if (!this.refusedSince(before)) this.holdToDeclaration(w.inst, w.call.slot, w.args, w.at);
      }
      for (const inst of this.instances()) this.checkInstance(inst, record, inst === this.root ? whole : record, failed);
      judgeUses(this, this.g.uses, this.g.useTips, (code, message, tip, at) => this.diagnostics.push(diag(code, message, tip, at)));
      this.diagnostics.push(...free);
      mine.failed = failed.size > 0 || this.diagnostics.some((d) => d.severity === "error");
      mine.units = units;
      return { diagnostics: [...theirs, ...this.diagnostics], units };
    } finally { this.diagnostics = saved; seen.set(this, mine); }
  }

  /**
   * S301 for this Program's own handles read as a value, where it holds Programs. Its holder says them for a held
   * one (held.js), and `.check()`, `.build()` and `run` for the Program itself; `analyze` does not, since a
   * holder reads a held Program's own.
   */
  ownReads() { return this.held.size ? readDiagnostics(this) : []; }

  /**
   * The record, with the units the scope resolved under the root's `units`.
   * @param {T.BuildOptions} [options]
   */
  build(options) {
    const { diagnostics, units } = this.analyze(options);
    if (diagnostics.some((x) => x.severity === "error")) throw new BuildError(diagnostics);
    return this.built(units);
  }

  /**
   * The record of a Program an analysis found no error in, with the units that analysis resolved.
   * @param {Array<{ name: string, kind: "fn" | "const", src: string }>} units
   */
  built(units) {
    const record = this.record();
    // first, so a Program constant may read a top-level one (a constant sees only those before it)
    if (units.length) record.units = [...units, .../** @type {unknown[]} */ (record.units ?? [])];
    attachKept(record, this.kept);
    return record;
  }

  /**
   * The tag lowering gives an instance in Ref ids: its name, or `<name>~2`, `~3`, … when an instance before it in
   * record order (root, then each child construct's instances in turn) has the name. An instance made later of a
   * construct that comes earlier in record order would renumber this one in the final record, which a read made now
   * cannot know.
   * @param {Instance} inst
   */
  tagOf(inst) {
    const used = new Set();
    /** @type {string | null} */
    let tag = null;
    const walk = (/** @type {Instance} */ i) => {
      if (tag !== null) return;
      let t = instanceName(i);
      for (let n = 2; used.has(t); n++) t = `${instanceName(i)}~${n}`;
      used.add(t);
      if (i === inst) { tag = t; return; }
      for (const c of i.construct.children) for (const x of i.children) if (x.construct === c) walk(x);
    };
    walk(/** @type {Instance} */ (this.root));
    return tag ?? instanceName(inst);
  }

  /** Every instance, root first, depth first. */
  instances() {
    /** @type {Instance[]} */
    const out = [];
    const walk = (/** @type {Instance} */ i) => { out.push(i); i.children.forEach(walk); };
    walk(/** @type {Instance} */ (this.root));
    return out;
  }

  /**
   * @param {Instance} inst @param {Record<string, unknown>} record
   * @param {Record<string, unknown>} [seen]  the record the construct's check is handed: the whole record, plus the units for the root
   * @param {Set<Program>} [failed]  the held Programs that did not build: no check runs while there is one
   */
  checkInstance(inst, record, seen = record, failed = new Set()) {
    const c = inst.construct;
    const what = `${c.name} '${instanceName(inst)}'`;
    const at = { file: inst.file, loc: inst.loc };
    for (const [sn, s] of Object.entries(/** @type {Record<string, any>} */ (c.def.slots ?? {}))) {
      if (s.required && !inst.calls.some((x) => x.slot === sn)) this.diagnostics.push(diag("B005", `${what} has no ${sn}`, `add .${sn}(…)`, at));
    }
    for (const child of c.children) {
      if (child.def.required === true && !inst.children.some((i) => i.construct === child)) this.diagnostics.push(diag("B005", `${what} has no ${child.name}`, `add .${child.name}(…)`, at));
    }
    // a state's namespaces, and a stateless construct's names, exist only when lowered
    const stateNames = Object.keys(c.def.state?.names ?? c.def.names ?? {});
    for (const call of [/** @type {Call} */ (/** @type {any} */ (inst).openCall), ...inst.calls]) {
      this.diagnostics.push(...this.heldProblems(inst, call, failed));
      for (const r of call.found.refs) {
        if (this.g.held.has(r.ns)) continue; // a Program, named by its value: heldProblems judged it
        if (stateNames.includes(r.ns)) continue; // checked against the state when lowered
        if (r.ns === INPUTS_NS) { this.checkInput(r, what, call); continue; }
        const { set, owner } = this.namespace(r.ns, inst);
        const known = [...set];
        const within = owner ? ` in ${owner.construct.name} '${instanceName(owner)}'` : "";
        if (!known.includes(r.value)) this.diagnostics.push(diag("B003", `${what}${call.slot === "(opens)" ? "" : `, .${call.slot}`}: ${where(r.path)}: there is no ${r.ns} '${r.value}'${within}.${didYouMean(r.value, known)}`, known.length ? `name one of: ${known.join(", ")}` : `declare ${an(r.ns)} first${within}`, { file: call.file, loc: call.loc }));
      }
    }
    if (typeof c.def.check === "function" && !failed.size) this.runCheck(inst, null, at, this.context(at, [], seen, inst), (ctx) => c.def.check(inst === this.root ? seen : recordOf(inst), ctx));
  }

  /**
   * A ref("in"): one of the Dialect's inputs, of the kind it asks for (B003, naming the kind and the inputs that fit).
   * @param {{ value: string, path: Array<string | number>, kind?: string }} r @param {string} what @param {Call} call
   */
  checkInput(r, what, call) {
    const inputs = this.g.dialect.seams?.in ?? {};
    const isEvent = (/** @type {string} */ n) => inputs[n].seam.kind === "event";
    const kindOf = (/** @type {string} */ n) => (isEvent(n) ? "an Event input" : "a value input");
    const fit = Object.keys(inputs).filter((n) => r.kind === undefined || (r.kind === "event") === isEvent(n));
    if (fit.includes(r.value)) return;
    const wanted = r.kind === "event" ? "an Event input" : r.kind === "value" ? "a value input" : "an input";
    const head = `${what}${call.slot === "(opens)" ? "" : `, .${call.slot}`}: ${where(r.path)}: `;
    // a name of the other kind is rarely spelled like the one meant, so its message lists every input that fits
    const message = Object.hasOwn(inputs, r.value) ? `'${r.value}' is ${kindOf(r.value)}; this takes ${wanted}${fit.length ? `: ${fit.map((n) => `'${n}'`).join(", ")}` : `, and the ${this.g.dialect.name} Dialect declares none`}.` : `there is no ${wanted.replace(/^an? /, "")} '${r.value}'.${didYouMean(r.value, fit)}`;
    this.diagnostics.push(diag("B003", `${head}${message}`, fit.length ? `name one of the ${this.g.dialect.name} Dialect's inputs: ${fit.join(", ")}` : `the ${this.g.dialect.name} Dialect declares no ${wanted.replace(/^an? /, "")}s in ports.in`, { file: call.file, loc: call.loc }));
  }

  /**
   * B008: each lambda's free names against the free-name rule; a name the scope holds resolves to a unit (its own
   * free names in turn), a name the host lists as build-time only is B013, and a top-level binding named like a
   * Dialect, Library or Program name is B002. Returns the resolved units.
   * @param {Record<string, unknown>} record @param {T.BuildOptions} options
   */
  checkFreeNames(record, options) {
    const d = this.g.dialect.def;
    /** @type {Set<string>} */
    const allowed = new Set([...this.names.get(UNITS) ?? [], FROM_CODES]);
    try {
      for (const n of Object.keys(this.g.dialect.environment(record).globals)) allowed.add(n);
    } catch { /* a hook that cannot run on a refused record adds nothing */ }
    const scope = options.scope;
    const buildTime = new Set(options.buildTime ?? []);
    const bindings = new Set(options.buildTimeBindings ?? []);
    // With the file's text, the scan leaves out the lambdas this Program was handed: their names are their own text's.
    const shadowed = new Set([...(options.shadowed ?? []), ...(options.file === undefined ? [] : buildTimeShadows(options.file, this.handed))]);
    const root = /** @type {Instance} */ (this.root);
    const own = this.ownNames();
    if (scope) for (const n of Object.keys(scope)) {
      if (!allowed.has(n) && !own.has(n)) continue;
      const whose = this.g.dialect.library.some((u) => u.name === n) ? "the Library's" : this.declaredUnit(n) ? "the Program's helper or constant" : `the ${d.name} Dialect's`;
      this.diagnostics.push(diag("B002", `the top-level '${n}' has the name of ${whose} '${n}': a lambda's '${n}' could mean either`, `rename the top-level '${n}'`, { file: root.file, loc: root.loc }));
    }
    const constSlot = Object.values(this.g.constructs).flatMap((c) => Object.entries(/** @type {Record<string, any>} */ (c.def.slots ?? {}))).find(([, s]) => s.kind === "unit" && s.unit === "const")?.[0];
    /** Each name looked up in the scope: its unit, or null when it was refused. @type {Map<string, { name: string, kind: "fn" | "const", src: string } | null>} */
    const resolved = new Map();
    // Resolved helpers join the list as it is walked, so their own free names resolve too.
    /** @type {Array<{ ast: any, src: string, what: string, at: { file: string, loc: Loc }, place?: { src: string, line: number, column: number } }>} */
    const sources = [...this.sources];
    /** A top-level helper's place in the file, when the host gave one. @param {string} n */
    const placeOf = (n) => (options.places && Object.hasOwn(options.places, n) ? options.places[n] : undefined);
    // helpers: { check: "all" } lowers every top-level function, reached or not.
    if (scope && d.helpers?.check === "all") {
      for (const [name, v] of Object.entries(scope)) {
        if (typeof v !== "function" || allowed.has(name) || own.has(name)) continue;
        const r = unitOf(name, v, options.sources && Object.hasOwn(options.sources, name) ? options.sources[name] : undefined);
        if ("code" in r) {
          resolved.set(name, null);
          this.diagnostics.push(diag(r.code, `the top-level helper '${name}' is not a Runtime Lambda: ${r.reason}.`, r.tip, { file: root.file, loc: root.loc }));
          continue;
        }
        resolved.set(name, keyed(r.unit, options.keywords));
        if (r.ast) sources.push({ ast: r.ast, src: r.unit.src, what: `the top-level helper '${name}'`, at: { file: root.file, loc: root.loc }, place: placeOf(name) });
      }
    }
    for (const src of sources) {
      for (const { name, member, loc } of freeNames(src.ast)) {
        if (allowed.has(name) || resolved.has(name)) continue;
        const lambdaAt = { lambda: { src: src.src, loc } };
        // a helper's diagnostic is at its own line of the file when the host said where it is; else at the call that reaches it
        const here = { file: src.at.file, loc: inHelper(src.place, src.src, loc) ?? src.at.loc };
        const inScope = scope !== undefined && Object.hasOwn(scope, name);
        if (member !== undefined && JS_GLOBALS.has(name) && !inScope) {
          const bare = allowed.has(member) ? `use ${member}` : `${name} is not in the language`;
          this.diagnostics.push(diag("B008", `${src.what} reads "${name}", which it cannot see: only its text is compiled.`, `${bare}${bare === `use ${member}` ? `, not ${name}.${member}` : ""}`, here, lambdaAt));
          continue;
        }
        if (inScope) {
          const r = unitOf(name, /** @type {Record<string, unknown>} */ (scope)[name], options.sources && Object.hasOwn(options.sources, name) ? options.sources[name] : undefined);
          if ("code" in r) {
            resolved.set(name, null);
            this.diagnostics.push(diag(r.code, `${src.what} reads the top-level '${name}', which a lambda cannot use: ${r.reason}. A lambda can read ${PLAIN}.`, r.tip, here, lambdaAt));
            continue;
          }
          // Refused only once the binding itself is usable, so a mistake the binding has gets its own code alone.
          if (shadowed.has(name)) {
            resolved.set(name, null);
            this.diagnostics.push(diag("B013", `${src.what} reads "${name}", but the file declares "${name}" at its top level and again below it, in build-time code or a helper: a lambda's text cannot say which one it means, and the kit would read the top-level one.`, `rename one of the two "${name}"s`, here, lambdaAt));
            continue;
          }
          resolved.set(name, keyed(r.unit, options.keywords));
          if (r.ast) sources.push({ ast: r.ast, src: r.unit.src, what: `the top-level helper '${name}'`, at: src.at, place: placeOf(name) });
          continue;
        }
        if (buildTime.has(name) && !bindings.has(name) && sources.some((o) => o.ast !== src.ast && paramNames(o.ast).includes(name))) {
          this.diagnostics.push(diag("B013", `${src.what} reads "${name}": "${name}" is a parameter of another lambda, not a name this lambda can see.`, `pass it in as an argument (or a parameter of this lambda), or move this use into the lambda whose parameter it is`, here, lambdaAt));
          continue;
        }
        if (buildTime.has(name)) {
          this.diagnostics.push(diag("B013", `${src.what} reads "${name}", which this file declares only inside build-time code, not at its top level: a lambda sees only its own names, the ${d.name} Dialect's, the Program's and the file's top-level bindings.`, `move it to the top level (const ${name} = …), or write its value into the lambda's text: \`(…) => … \${${name}} …\``, here, lambdaAt));
          continue;
        }
        // A JavaScript value global is no name to declare: a param is finite, and a top-level one would shadow it.
        if (Object.hasOwn(VALUE_GLOBALS, name)) {
          this.diagnostics.push(diag("B008", `${src.what} reads "${name}", which it cannot see: only its text is compiled.`, `${name} is not in the ${d.name} language: use ${VALUE_GLOBALS[name]} instead`, here, lambdaAt));
          continue;
        }
        const ways = [scope ? "define it at the top level of the file" : null, constSlot ? `declare it on the Program, .${constSlot}("${name}", "…")` : null, d.globals && "$" in d.globals ? `make it a parameter and read $.${name}` : null].filter(Boolean);
        this.diagnostics.push(diag("B008", `${src.what} reads "${name}", which it cannot see: only its text is compiled.`, ways.length ? ways.join(", or ") : `use only its parameters, the ${d.name} Dialect's names and the Program's helpers`, here, lambdaAt));
      }
    }
    return /** @type {Array<{ name: string, kind: "fn" | "const", src: string }>} */ ([...resolved.values()].filter(Boolean));
  }

  /** Whether the Program declares a unit of this name (with .fn / .const). @param {string} n */
  declaredUnit(n) {
    return this.instances().some((i) => i.calls.some((c) => i.construct.def.slots?.[c.slot]?.kind === "unit" && c.args[0] === n));
  }

  /**
   * The builder of one instance: its slots, its children, its ancestors' methods, check and build.
   * @param {Instance} inst
   */
  builder(inst) {
    const program = this;
    /** @type {any} */
    const proxy = new Proxy({}, {
      // a builder is a chain of calls, not a record: nothing is set on it (its handles are read-only)
      set() { return false; },
      get(_, prop) {
        if (prop === PROGRAM) return program;
        if (prop === "out" || prop === "in" || prop === "frame") return sideOf(program, prop, program.g.dialect.seams, program.heldName(), program.g.dialect.name);
        if (prop === Symbol.toPrimitive) return () => `[${inst.construct.name} builder '${instanceName(inst)}']`;
        if (typeof prop === "symbol" || PROBES.has(prop)) return undefined;
        if (prop === "check") return (/** @type {T.BuildOptions | undefined} */ o) => [...program.analyze(o).diagnostics, ...program.ownReads()];
        if (prop === "build") return (/** @type {T.BuildOptions | undefined} */ o) => {
          const own = program.ownReads();
          if (own.length) throw new BuildError([...program.analyze(o).diagnostics, ...own]);
          return program.build(o);
        };
        const method = member(prop);
        // `.param.<name>` names a declared param for a param wire; where the param slot is itself `param`, its method answers them too
        if (prop === "param") {
          const part = program.heldName();
          if (!method) return paramSideOf(program, part, program.g.dialect.name);
          if (program.paramSlot() === "param") return paramSideOf(program, part, program.g.dialect.name, method);
        }
        // `.view.<view>` names a view of the package's UI for a workbench's page tree; a Grammar's own `view` method answers them
        // too, and where it has none, calling `.view(…)` is the refusal any missing method gets
        if (prop === "view" && !Object.hasOwn(inst.construct.rejected, prop)) return viewSideOf(program, program.heldName(), program.g.dialect.name, method ?? (() => noMethod("view")), program.g.lower);
        if (method) return method;
        const rejected = Object.hasOwn(inst.construct.rejected, prop) ? inst.construct.rejected[prop] : undefined;
        if (rejected) return () => { program.diagnostics.push(diag("B009", `${inst.construct.name} does not offer .${prop}(): ${rejected.message}`, rejected.tip ?? (rejected.fix ? `write ${rejected.fix}` : ""), callSite(), rejected.fix ? { fix: rejected.fix } : {})); return proxy; };
        return noMethod(prop);
      },
    });
    /** B001 for a method this builder lacks, with what it has. @param {string} prop @returns {never} */
    function noMethod(prop) {
      const methods = [...KIT_METHODS];
      for (let i = /** @type {Instance | null} */ (inst); i; i = i.parent) methods.push(...Object.keys(i.construct.def.slots ?? {}), ...i.construct.children.map((x) => x.name));
      throw new BuildError([diag("B001", `${inst.construct.name} has no method "${prop}".${didYouMean(prop, methods)}`, `its methods are ${methods.join(", ")}`, callSite())]);
    }
    /** A slot's or a child construct's method on this builder or an ancestor's, or undefined. @param {string} prop @returns {Function | undefined} */
    function member(prop) {
      for (let i = /** @type {Instance | null} */ (inst); i; i = i.parent) {
        const c = i.construct;
        const owner = i;
        if (c.def.slots && Object.hasOwn(c.def.slots, prop)) return (/** @type {unknown[]} */ ...args) => { program.call(owner, prop, args); return owner === inst ? proxy : program.builder(owner); };
        const child = c.children.find((x) => x.name === prop);
        if (child) return (/** @type {unknown[]} */ ...args) => program.open(child, owner, args, program.site());
      }
      return undefined;
    }
    return proxy;
  }
}

