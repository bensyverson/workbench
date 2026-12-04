// Binding-time parameters (project/2026-11-24-binding-time-design.md, Option A as ruled): a Program file exports
// a function of its params, `($) => program(…)…`, and `run` calls it with a recording `$`. Build-time code that
// reads `$.topN` gets a plain value, which the record keeps where it went (the record is folded), and the read is
// kept in the record's `reads`, placed before the builder call that came next. The same param read inside a lambda
// is a Kernel read, a uniform. Lowering reports each param's binding time (`bindings`), `bindingText` prints it,
// and `needsRebuild` says whether a change of values needs `run` again. Builds are synchronous, so one open run
// at a time is safe.

import { callSite, errorSite } from "./site.js";
import { setOwn } from "./record.js";
import { didYouMean } from "./codes.js";
import { PROBES, OBJECT_PROBES } from "./validate-grammar.js";
import { BuildError, programOf } from "./grammar.js";
import { overridesOf, withOverrides, settleOverrides, parseAddress, BUILT_WITH, HELD } from "./sites.js";
import { noteOverridden } from "./follow.js";
import { handedOver } from "./strays.js";

/** @import * as T from "./define.js" */
/** @import { Loc } from "../parse/ast.js" */

/**
 * One build-time read of a param: its name, the value build-time code got, the builder call made next after it
 * (null when none came after; it orders the read, not who used the value) and where the read was.
 * @typedef {{ param: string, value: unknown, by: string | null, file: string, loc: Loc }} Read
 */

/**
 * What a run's Program tells the run: its params as declared so far, and its Dialect's params convention.
 * @typedef {{ declared(): Map<string, unknown>, paramSlot(): string | undefined, dialectParams(): T.DialectDef["params"] }} RunProgram
 */

/**
 * One Program a run's code opened: how a message names it, where its opening call is, and how many refusals the run
 * had made before it (B016 goes there).
 * @typedef {{ program: any, label: string, site: { file: string, loc: Loc }, after: number }} Opened
 */

/**
 * One run: the host's values, the reads so far, the Program once it opens, and every refusal the recording `$`
 * made (each is thrown into build-time code and also kept here, so code that catches one does not make the run
 * succeed) and the host's bad value, if one was read (`hostError`: kept for the same reason, and it outranks every refusal). `early` holds reads made before the Program opened of a name some Dialect knows only at run time:
 * whether such a read is B014 or B003 depends on the Program's Dialect, so it is decided when the Program opens.
 *
 * A file may open several Programs (`opened`, in order): the one its code returns is the file's, and `$` answers that
 * one's params. Which it is is known only when the code returns, so a first build answers `$` as best it can (`root`
 * null) and, if `$` was read at all (`touched`) in a file of several, the file is built again with `root` its place
 * among the openings, and only that build judges the reads. So once a first build knows its file has several Programs
 * it refuses no read and holds no host value to a declaration: it answers a guess (`guessed`). Code that cannot go on
 * with a guess is run once more without guessing (`strict`), which reports what it can.
 * @typedef {{ opened: Opened[], root: number | null, strict: boolean, guessed: boolean, touched: boolean, values: Record<string, unknown>, reads: Read[], pending: Array<Omit<Read, "by">>, program: RunProgram | null, label: string, site: { file: string, loc: Loc } | null, closed: boolean, refusals: T.BuildDiagnostic[], hostError: Error | null, early: Array<{ prop: string, diagnostic: T.BuildDiagnostic }>, unanswered: Array<{ prop: string, diagnostic: T.BuildDiagnostic, open: RunProgram | null }> }} Run
 */

/** The open run, while `programFn` runs. @type {Run | null} */
let current = null;

const RUN_KEYS = ["values", "args", "scope", "sources", "places", "buildTime", "buildTimeBindings", "keywords", "shadowed", "file"];

/**
 * A Program opened its root. The run's Program, whose params `$` answers, is the one a first build found the code
 * returns, else the first opened. Whether the others may be there is judged when the code returns (B016, B020).
 * @param {RunProgram} program @param {string} label  how a message names it: `particles 'spare'`
 * @param {{ file: string, loc: Loc }} site  the opening call, where B016, B017 and B020 point
 */
export function noteRoot(program, label, site) {
  if (!current) return;
  current.opened.push({ program, label, site, after: current.refusals.length });
  if (current.opened.length - 1 !== (current.root ?? 0)) return;
  current.program = program;
  current.label = label;
  current.site = site;
  settleEarly(current);
}

/**
 * Whether any Program of the file has a slot that takes a Program: without one a file builds one Program (B016).
 * @param {Run} run
 */
const takesPrograms = (run) => run.opened.some((o) => o.program.takes().length > 0);

/** Whether the code has opened what only a file of several Programs may. @param {Run} run */
const several = (run) => run.opened.length > 1 && takesPrograms(run);

/** Whether this build is only finding which Program the code returns, and knows it. @param {Run} run */
const discovering = (run) => run.root === null && !run.strict && several(run);

/**
 * The run's refusals, with B016 for each Program opened after the first, where no Program of the file takes one, each
 * where the code met it.
 * @param {Run} run
 * @returns {T.BuildDiagnostic[]}
 */
function refusalsOf(run) {
  const out = [...run.refusals];
  if (takesPrograms(run)) return out;
  run.opened.slice(1).forEach((o, i) => out.splice(o.after + i, 0, { code: "B016", severity: "error", message: `the Program's code opens a second Program, ${o.label}, after ${run.opened[0].label}: a Program file builds one Program, so it opens its root once`, tip: "build one Program and return its chain; delete the other, or move it to a file of its own", loc: o.site.loc, range: [0, 0], file: o.site.file }));
  return out;
}

/**
 * The Program that answers a read of `$.<prop>`. With one Program opened, that one. In a file of several, the one
 * the code returns (`run.root`, from a first build): a param only another Program declares is B021, since `$` is not
 * a held Program's. Where a first build does not guess (guess), the last opened that declares the param answers.
 * @param {Run} run @param {string} prop
 * @returns {RunProgram | null}
 */
function answering(run, prop) {
  const declares = (/** @type {Opened} */ o) => o.program.declared().has(prop);
  if (run.root === null) return several(run) ? run.opened.findLast(declares)?.program ?? run.program : run.program;
  const own = run.opened[run.root];
  if (own && declares(own)) return own.program;
  const held = run.opened.find((o) => o !== own && declares(o));
  if (!held) return own?.program ?? null;
  const via = own?.program.dialectParams()?.name ?? "$";
  throw refuse(run, refusal("B021", `build-time code reads ${via}.${prop}, a param of ${held.label}, which this file's Program holds: ${via} answers the params of the Program the file returns${own ? `, ${own.label}` : ""}`, `set what ${held.label} needs with a literal${own && own.program.paramSlot() === undefined ? "" : `, or declare '${prop}' on the Program the file returns and pass its value on`}`));
}

/**
 * What a first build of a file of several answers for `$.<prop>`: the host's value, else the one declared by the last
 * opened Program that declares it, else nothing. No refusal, no check and no read recorded: the build that knows the
 * returned Program does those.
 * @param {Run} run @param {string} prop
 */
function guess(run, prop) {
  run.guessed = true;
  if (Object.hasOwn(run.values, prop)) return run.values[prop];
  const decl = run.opened.findLast((o) => o.program.declared().has(prop))?.program.declared().get(prop);
  return isObject(decl) ? decl.value : undefined;
}

/**
 * Decides each read made before the Program opened: B014 when the Program's Dialect knows the name only at run
 * time, else B003 (read before declared), worded for no Dialect when no Program opened. Each is then a refusal.
 * @param {Run} run
 */
function settleEarly(run) {
  const conv = run.program?.dialectParams();
  for (const { prop, diagnostic } of run.early) {
    if (conv?.runtime?.includes(prop)) Object.assign(diagnostic, runtimeOnly(conv, prop, diagnostic));
    run.refusals.push(diagnostic);
  }
  run.early = [];
}

/**
 * Keeps a refusal on the run and returns it as the error to throw into build-time code.
 * @param {Run} run @param {T.BuildDiagnostic} d
 */
function refuse(run, d) {
  run.refusals.push(d);
  return new BuildError([d]);
}

/**
 * A builder call of `program`: the reads made since the last call land on it.
 * @param {RunProgram} program @param {string} by
 */
export function noteCall(program, by) {
  if (!current || current.program !== program) return;
  for (const r of current.pending) current.reads.push({ ...r, by });
  current.pending = [];
}

/**
 * @param {string} code @param {string} message @param {string} tip
 * @returns {T.BuildDiagnostic}
 */
function refusal(code, message, tip) {
  const at = callSite();
  return { code, severity: "error", message, tip, loc: at.loc, range: [0, 0], file: at.file };
}

/** The params conventions of every Dialect a Grammar was defined over, for a read made before a Program opens. */
const conventions = /** @type {Set<NonNullable<T.DialectDef["params"]>>} */ (new Set());

/**
 * A Grammar was defined over a Dialect: its params convention, if any, names run-time-only members that a read
 * before any Program opens can still be told about (B014, not B003).
 * @param {T.DialectDef["params"]} conv
 */
export function noteConvention(conv) {
  if (conv) conventions.add(conv);
}

/**
 * B014 for a read of a run-time-only member through `conv`, at the read's place (`at`, else here).
 * @param {NonNullable<T.DialectDef["params"]>} conv @param {string} prop @param {T.BuildDiagnostic} [at]
 * @returns {T.BuildDiagnostic}
 */
function runtimeOnly(conv, prop, at) {
  const via = conv.name;
  const d = refusal("B014", `${via}.${prop} is known only while the Program runs, not when it is built: build-time code cannot read it`, `read it inside the lambda: (…) => … ${via}.${prop} …`);
  return { ...d, ...(at ? { loc: at.loc, file: at.file } : {}), fix: `${via}.${prop}` };
}

/**
 * B015: the params read other than by name (`in`, spread, Object.keys, JSON.stringify, a rest pattern), which a
 * recording `$` could neither answer truly nor record.
 * @param {Run} run @param {string} how @param {string} [prop]
 */
function notByName(run, how, prop) {
  if (run.closed) throw new Error(`the params were read (${how}) after run() returned: read them while the Program is built`);
  const via = run.program?.dialectParams()?.name ?? "$";
  const fix = prop === undefined ? undefined : `${via}.${prop}`;
  return refuse(run, { ...refusal("B015", `build-time code reads the params ${how}: only a read of one param by name is answered and recorded`, `read each param by name, ${fix ?? `${via}.name`}`), ...(fix ? { fix } : {}) });
}

/** @param {unknown} v @returns {v is Record<string, unknown>} */
const isObject = (v) => v !== null && typeof v === "object";

/** "a number", "a string" … for a refusal. @param {unknown} v */
const typeName = (v) => (v === null ? "null" : typeof v === "object" ? "an object" : `a ${typeof v}`);

/**
 * Why a value does not fit the param's declaration, or null: it must have the declared value's type, be finite
 * when a number, lie inside `min..max` and be one of `options` when the declaration has them. The builder holds
 * the declared value itself to the same rules (B004 at the param's call).
 * @param {unknown} value @param {Record<string, unknown>} decl
 * @returns {string | null}
 */
export function misfit(value, decl) {
  if (typeof value !== typeof decl.value) return `is ${typeName(decl.value)} param, not ${typeName(value)}`;
  if (typeof value === "number" && !Number.isFinite(value)) return `takes a finite number, not ${value}`;
  const { min, max, options } = decl;
  if (typeof value === "number" && ((typeof min === "number" && value < min) || (typeof max === "number" && value > max))) return `takes a value inside ${typeof min === "number" ? min : "-∞"}..${typeof max === "number" ? max : "∞"}, not ${value}`;
  if (Array.isArray(options) && !options.includes(value)) return `takes one of ${options.map((o) => JSON.stringify(o)).join(", ")}, not ${JSON.stringify(value)}`;
  return null;
}

/**
 * Each param's declared range, by name, with its `step` where one is declared: what a slider over the param takes. A
 * param without both `min` and `max` has no range, so it is left out.
 * @param {Record<string, any> | undefined} decls
 * @returns {Record<string, { min: number, max: number, step?: number }>}
 */
export function declaredRanges(decls) {
  return Object.fromEntries(Object.entries(decls ?? {}).flatMap(([name, decl]) => {
    const { min, max, step } = decl ?? {};
    if (typeof min !== "number" || typeof max !== "number") return [];
    return [[name, { min, max, ...(typeof step === "number" ? { step } : {}) }]];
  }));
}

/**
 * Throws when a host value does not fit its declaration (a host's mistake, not the Program's).
 * @param {string} name @param {unknown} value @param {Record<string, unknown>} decl
 */
function checkValue(name, value, decl) {
  const why = misfit(value, decl);
  if (why) throw new TypeError(`run({ values }): '${name}' ${why}`);
}

/**
 * The `$` build-time code reads: a param's value (the host's, else the declared one), each read recorded. Only a
 * read by name is answered; `in`, spread, Object.keys and the like are B015.
 * @param {Run} run
 */
function paramsProxy(run) {
  return new Proxy({}, {
    get(_, prop) {
      if (prop === Symbol.toPrimitive) return () => "[the params]";
      if (typeof prop === "symbol") return undefined;
      // a probe is answered with nothing, unless it is Object.prototype's and the Program declares a param of it
      if (PROBES.includes(prop) && !(OBJECT_PROBES.includes(prop) && !run.closed && run.program?.declared().has(prop))) return undefined;
      if (run.closed) throw new Error(`the params were read (.${prop}) after run() returned: read them while the Program is built`);
      run.touched = true;
      if (discovering(run)) return guess(run, prop);
      const program = answering(run, prop);
      if (!program) {
        const early = refusal("B003", `build-time code reads the param '${prop}' before the Program declares it`, `open the Program and declare it first, .param("${prop}", { value: … }), then read it`);
        run.unanswered.push({ prop, diagnostic: early, open: null });
        // A name some Dialect knows only at run time: B014 or B003 depends on the Program's Dialect, decided when
        // it opens. The read answers nothing meanwhile; the run fails either way.
        if ([...conventions].some((c) => c.runtime?.includes(prop))) { run.early.push({ prop, diagnostic: early }); return undefined; }
        throw refuse(run, early);
      }
      const conv = program.dialectParams();
      if (conv?.runtime?.includes(prop)) throw refuse(run, runtimeOnly(conv, prop));
      const declared = program.declared();
      const decl = declared.get(prop);
      const slot = program.paramSlot() ?? "param";
      if (!declared.has(prop)) {
        const none = refusal("B003", `there is no param '${prop}' declared before this read.${didYouMean(prop, [...declared.keys()])}`, `declare it before reading it: .${slot}("${prop}", { value: … })`);
        run.unanswered.push({ prop, diagnostic: none, open: program });
        throw refuse(run, none);
      }
      const own = Object.hasOwn(run.values, prop);
      const value = own ? run.values[prop] : isObject(decl) ? decl.value : undefined;
      if (own && isObject(decl)) {
        // the host's own mistake, never a knock-on of a refusal: kept on the run so build-time code that catches it
        // (or wraps it) cannot lose it
        try { checkValue(prop, value, decl); } catch (e) { run.hostError ??= /** @type {Error} */ (e); throw e; }
      }
      const at = callSite();
      run.pending.push({ param: prop, value, file: at.file, loc: at.loc });
      return value;
    },
    has(_, prop) {
      if (typeof prop === "symbol") return false;
      run.touched = true;
      if (discovering(run)) { run.guessed = true; return false; }
      // before the Program opens its Dialect is unknown, and B015 holds for any Dialect
      const conv = run.program?.dialectParams();
      if (!run.closed && conv?.runtime?.includes(prop)) throw refuse(run, runtimeOnly(conv, prop));
      throw notByName(run, `with \`"${prop}" in …\``, prop);
    },
    ownKeys() { throw notByName(run, "as a whole (a spread, Object.keys, JSON.stringify or a rest pattern lists them)"); },
    getOwnPropertyDescriptor(_, prop) { throw notByName(run, "through a property descriptor", typeof prop === "string" ? prop : undefined); },
  });
}

/** A run before its code is called. @param {Record<string, unknown>} values @param {number | null} root @param {boolean} strict @returns {Run} */
const blankRun = (values, root, strict) => ({ opened: [], root, strict, guessed: false, touched: false, values, reads: [], pending: [], program: null, label: "", site: null, closed: false, refusals: [], hostError: null, early: [], unanswered: [] });

/**
 * Each B003 of a refused run for a read of `$` that found no param, reworded when the language has none: its Grammar
 * has no param slot, so there is nothing to declare. The language is the returned Program's where a build has found
 * it, else that of the Program open at the read. With neither, the B003 stands and its tip says what such a language
 * takes. The file's code is not run again to find out.
 * @param {Run} run  the refused run
 */
function sayNoParams(run) {
  const returned = run.root !== null ? run.opened[run.root]?.program : undefined;
  for (const { prop, diagnostic, open } of run.unanswered) {
    if (diagnostic.code !== "B003") continue; // B014 took its place
    const program = returned ?? open;
    if (!program) { Object.assign(diagnostic, { tip: `${diagnostic.tip}; a language with no params takes the value as a literal` }); continue; }
    if (program.paramSlot() !== undefined) continue;
    const via = program.dialectParams()?.name ?? "$";
    const language = /** @type {any} */ (program).g.dialect.name;
    const other = returned ? "" : `; or, if the file returns another Program that declares '${prop}', open it and declare it before this read`;
    Object.assign(diagnostic, { message: `build-time code reads the param '${prop}', and the ${language} language has no params`, tip: `write the value where ${via}.${prop} is read, as a literal or a top-level const${other}` });
  }
}

/**
 * Builds a Program file's default export, a function of its params: calls it with a recording `$`, then checks
 * and builds the Program it returns with the module scope in `options`. A refusal (thrown at a call, as B001 is,
 * or collected) comes back in `diagnostics`, with no record. The record keeps the values build-time code read
 * where they went, and the reads under `reads`.
 * @param {(params: any) => unknown} programFn
 * @param {{ values?: Record<string, unknown>, args?: Record<string, unknown> } & T.BuildOptions} [options]  `values` replace the params' declared values; `args` put a value in at one call's argument, by Argument address (sites.js), as the builder makes the call: the Program is built as if its text held the value
 * @returns {Built}  `programs`: the Programs the file's Program holds, itself or through one it holds, by name: each its Dialect's name and its own record
 */
export function run(programFn, options = {}) {
  let built = runOnce(programFn, options, null, null, false);
  // Built again: an override met a call the built Program numbers otherwise (sites.js's settleOverrides), then placed by
  // call order; or `$` was read in a file of several Programs before the one it returns was known (and, before that,
  // once without guessing when the code could not go on with a guess).
  let strict = false;
  for (let n = 0; "again" in built && n < 3; n++) {
    strict ||= built.strict === true;
    built = runOnce(programFn, options, built.again, built.root, strict);
  }
  if ("again" in built) throw new TypeError("run(programFn): the Program's code does not open and return the same Programs each time it runs");
  return built;
}

/**
 * What `run` gives: the file's Program's record (null when refused), every diagnostic, and the held Programs.
 * @typedef {{ record: Record<string, any> | null, diagnostics: T.BuildDiagnostic[], programs: Record<string, { dialect: string, record: Record<string, any> }> }} Built
 */

/**
 * One build of `run`. `plan` places the overrides by call order, and `root` is the returned Program's place among the
 * openings, each from an earlier build; `again` asks for another build with them. `strict`: no guessing (Run).
 * @param {(params: any) => unknown} programFn @param {{ values?: Record<string, unknown>, args?: Record<string, unknown> } & T.BuildOptions} options
 * @param {import("./sites.js").Plan | null} plan @param {number | null} root @param {boolean} strict
 * @returns {Built | { again: import("./sites.js").Plan | null, root: number | null, strict?: true }}
 */
function runOnce(programFn, options, plan, root, strict) {
  if (typeof programFn !== "function") throw new TypeError("run(programFn): programFn is the Program file's default export, ($) => program(…)…, not a builder chain");
  if (options === null || typeof options !== "object" || Array.isArray(options)) throw new TypeError(`run(programFn, options): options are { ${RUN_KEYS.join(", ")} }`);
  for (const k of Object.keys(options)) if (!RUN_KEYS.includes(k)) throw new TypeError(`run(programFn, options): unknown key '${k}'; it takes { ${RUN_KEYS.join(", ")} }`);
  const { values = {}, args, ...build } = options;
  if (args !== undefined && (args === null || typeof args !== "object" || Array.isArray(args))) throw new TypeError("run({ args }): args are values by Argument address, { \"<instance>.<slot>#<n>:<i>.<key>\": <value> }");
  for (const k of Object.keys(args ?? {})) if (!parseAddress(k)) throw new TypeError(`run({ args }): '${k}' is not an Argument address: <instance>.<slot>#<n>:<i> then .<key> or [<i>] (no # for a once slot)`);
  // The Program's own function is not one of its helpers, though the file declares it at the top level.
  if (build.scope && typeof build.scope === "object" && !Array.isArray(build.scope)) build.scope = Object.fromEntries(Object.entries(build.scope).filter(([, v]) => v !== programFn));
  if (values === null || typeof values !== "object" || Array.isArray(values)) throw new TypeError("run({ values }): values are the params' values, by name");
  if (current) throw new Error("run() does not nest: a Program's code may not call run");
  /** @type {Run} */
  const ctx = blankRun(values, root, strict);
  current = ctx;
  /** @type {unknown} */
  let out;
  /**
   * The run stopped at these refusals, with no record.
   * @param {T.BuildDiagnostic[]} diagnostics @param {unknown} [cause]
   */
  const stopped = (diagnostics, cause) => {
    sayNoParams(ctx);
    // The host's typo is still its own mistake, though the Program stopped before declaring every param (so a
    // param declared after the stop is reported too; the message says where the code stopped).
    // of the Program whose params the values are: the only one opened, or the returned one once a build has found it
    const whose = ctx.root !== null ? ctx.opened[ctx.root]?.program : several(ctx) ? null : ctx.opened[0]?.program;
    const declared = whose?.declared() ?? new Map();
    const unknown = Object.keys(values).find((k) => !declared.has(k));
    if (whose && unknown !== undefined) throw new TypeError(`run({ values }): the Program declares no param '${unknown}'.${didYouMean(unknown, [...declared.keys()])} (Its code stopped at ${diagnostics.map((d) => d.code).join(", ")} before declaring any more: ${diagnostics[0]?.message})`, { cause });
    return { record: null, diagnostics, programs: {} };
  };
  // with no args, none are in force: a run inside another's build does not take its
  const overrides = args && Object.keys(args).length ? overridesOf(args, plan) : null;
  try {
    out = withOverrides(overrides, () => programFn(paramsProxy(ctx)));
  } catch (e) {
    // a guess may be what the code tripped on: run it as written, so its refusal is the one reported
    if (ctx.guessed) return { again: plan, root: null, strict: true };
    settleEarly(ctx);
    if (ctx.hostError) throw ctx.hostError;
    // Not refusalsOf: B016 turns on whether any Program of the file takes one, which code that stopped has not said (a
    // workbench file stops before it opens the workbench, which takes its parts).
    const refusals = [...ctx.refusals];
    if (e instanceof BuildError) return stopped([...refusals, ...e.diagnostics.filter((d) => !refusals.includes(d))], e);
    // an exception after a refusal (one build-time code caught, or a read before the Program opened, which
    // answered nothing) follows from it: the refusal is what to fix
    if (refusals.length) return stopped(refusals, e);
    // the file's own error (a misspelled part is a ReferenceError): it escapes as before, with the place of its
    // first frame outside the kit, for a host to show it at
    const site = e instanceof Error && !("site" in e) ? errorSite(e) : null;
    if (site) try { Object.defineProperty(e, "site", { value: site, writable: true, configurable: true }); } catch { /* an error that takes no property keeps none */ }
    throw e;
  } finally {
    current = null;
    ctx.closed = true;
  }
  const program = programOf(out);
  const place = ctx.opened.findIndex((o) => o.program === program);
  // `$` was read in a file of several before the returned Program was known: built again, answering that Program
  // only. Whatever this build refused of those reads, that one judges.
  if (ctx.root === null && ctx.touched && several(ctx) && place >= 0) return { again: plan, root: place };
  settleEarly(ctx);
  if (ctx.hostError) throw ctx.hostError; // build-time code caught the host's bad value and went on
  // build-time code caught a refusal and went on: the run still fails with it
  const refusals = refusalsOf(ctx);
  if (refusals.length) return stopped(refusals);
  // the Program a message means where none is returned: the first that no other was given
  const first = ctx.opened.find((o) => !ctx.opened.some((x) => x !== o && x.program.offered.has(o.program))) ?? ctx.opened[0];
  // The code opened its root and returned something else: the Program author's mistake, at the opening.
  if (place < 0 && first) {
    const promise = out instanceof Promise;
    const what = out === undefined ? "nothing" : typeof out === "function" ? "a function" : promise ? "a Promise" : out === null || typeof out !== "object" ? `${typeof out === "string" ? JSON.stringify(out) : String(out)}` : Array.isArray(out) ? "an array" : "an object";
    if (promise) /** @type {Promise<unknown>} */ (out).catch(() => {}); // its rejection is this mistake's, not an unhandled one
    const tip = promise ? "the export must not be async: build the Program synchronously and return the chain itself" : "return the chain itself, export default ($) => program(…)…, without .build() and not wrapped in an object";
    return stopped([{ code: "B017", severity: "error", message: `the Program's code opens ${first.label} but returns ${what}, not its builder chain`, tip, loc: first.site.loc, range: [0, 0], file: first.site.file }]);
  }
  if (!program || place < 0) throw new TypeError(`run(programFn): programFn($) must return the Program's builder chain (without .build()), not ${out === null || typeof out !== "object" ? String(out) : "an object"}`);
  // Every other Program the code opened is handed over, to the returned one or to one handed to it in turn.
  const { reached, strays } = handedOver(ctx.opened, program);
  if (strays.length) return stopped(strays);
  // The file's Programs: the returned one, then each one it holds, itself or through one it holds. Each has a name of
  // its own, since the result, an Argument address and a page name a Program by its name.
  /** @type {any[]} */
  const all = [];
  const gather = (/** @type {any} */ p) => { if (all.includes(p)) return; all.push(p); for (const h of p.held.values()) gather(h.program); };
  gather(program);
  const twin = all.find((p, i) => all.findIndex((q) => q.heldName() === p.heldName()) !== i);
  if (twin) {
    const o = ctx.opened.find((x) => x.program === twin) ?? first;
    return stopped([{ code: "B002", severity: "error", message: `two Programs of this file are named '${twin.heldName()}': each Program a file builds has a name of its own, which the build's result and an Argument address name it by`, tip: "rename one of the two Programs", loc: o.site.loc, range: [0, 0], file: o.site.file }]);
  }
  if (ctx.root !== null && ctx.root !== place) return { again: plan, root: place };
  for (const r of ctx.pending) ctx.reads.push({ ...r, by: null });
  const declared = program.declared();
  for (const [k, v] of Object.entries(values)) {
    if (!declared.has(k)) throw new TypeError(`run({ values }): the Program declares no param '${k}'.${didYouMean(k, [...declared.keys()])}`);
    const decl = declared.get(k);
    if (isObject(decl)) checkValue(k, v, decl); // a malformed declaration is the Program's B004, found below
  }
  if (overrides) {
    const { missing, plan: again, shared } = settleOverrides(overrides, all);
    if (again) return { again, root: ctx.opened.length > 1 ? place : root };
    if (shared.length) throw new TypeError(`run({ args }): ${shared.map((x) => `'${x.address}' is a call of ${x.names.length} Programs of the file (${x.names.join(", ")}): write the Program's name and a slash before it, '${x.names[0]}/${x.address}'`).join("; ")}`);
    // a call of a Program refused at its hand-over is no call of these: the analysis below says why it was refused
    if (missing.length && [...reached].every((p) => all.includes(p))) throw new TypeError(`run({ args }): no call of the Program is at ${missing.map((m) => `'${m}'`).join(", ")}: an address is a call's Ref id, :<i>, then a path into that argument`);
  }
  program.useValues(values);
  // one analysis for the whole file: each Program once, however many Programs hold it
  /** @type {Map<any, { failed: boolean, units: any[] } | null>} */
  const seen = new Map();
  const analyzed = program.analyze(build, seen);
  const { units } = analyzed;
  const diagnostics = [...analyzed.diagnostics, ...program.ownReads()];
  if (diagnostics.some((d) => d.severity === "error")) return { record: null, diagnostics, programs: {} };
  const record = program.built(units);
  record.reads = ctx.reads;
  /** @type {Built["programs"]} */
  const programs = {};
  for (const p of all.slice(1)) setOwn(programs, p.heldName(), { dialect: p.g.dialect.name, record: /** @type {Record<string, any>} */ (p.facts?.record) });
  // one file's code made them all: siteOf counts the calls at a place across every one
  const records = [record, ...Object.values(programs).map((p) => p.record)];
  if (records.length > 1) {
    for (const r of records) BUILT_WITH.set(r, records);
    HELD.set(record, records.slice(1));
  }
  if (overrides) noteOverridden(record, { args: { ...args } });
  return { record, diagnostics, programs };
}

/**
 * Whether a change to these params needs `run` again: true when build-time code read one of them. A param read
 * only inside lambdas is a uniform, which the host sets without a rebuild.
 * @param {Record<string, any>} record  what `run` built @param {string[]} changed
 */
export function needsRebuild(record, changed) {
  return (/** @type {Read[]} */ (record.reads ?? [])).some((r) => changed.includes(r.param));
}

/**
 * One param's binding time: the build-time reads (each with the builder call made next) and the Kernels that read it.
 * `live` (a uniform, changed without a rebuild) holds when build-time code did not read it.
 * @typedef {{ build: Array<{ by: string | null, file: string, loc: Loc }>, kernels: string[], live: boolean }} Binding
 */

/**
 * Each declared param's binding time, from the record's reads and the lowered Kernels' member reads of the
 * Dialect's params object.
 * @param {{ dialect: T.Dialect, def: Record<string, any>, root: { def: Record<string, any> } }} g
 * @param {Record<string, any>} record
 * @param {Array<{ id: string, kernel: unknown }>} kernels
 * @returns {Record<string, Binding>}
 */
export function bindings(g, record, kernels) {
  const slot = g.def.params?.slot;
  /** @type {string[]} */
  let names = [];
  if (slot) {
    const s = g.root.def.slots[slot];
    names = g.root.def.record === "calls"
      ? (record.calls ?? []).filter((/** @type {any} */ c) => c.slot === slot).map((/** @type {any} */ c) => c.args[0])
      : Object.keys(record[s.as ?? slot] ?? {});
  }
  const object = g.dialect.def.params?.object;
  /** @type {Record<string, Binding>} */
  const out = {};
  for (const n of names) {
    const build = (/** @type {Read[]} */ (record.reads ?? [])).filter((r) => r.param === n).map((r) => ({ by: r.by, file: r.file, loc: r.loc }));
    const by = object ? kernels.filter((k) => readsMember(k.kernel, object, n)).map((k) => k.id) : [];
    Object.defineProperty(out, n, { value: { build, kernels: by, live: build.length === 0 }, enumerable: true, writable: true, configurable: true });
  }
  return out;
}

/** Whether an IR value holds a load of `object.member`. @param {unknown} node @param {string} object @param {string} member @returns {boolean} */
function readsMember(node, object, member) {
  if (node === null || typeof node !== "object") return false;
  const n = /** @type {Record<string, any>} */ (node);
  if (n.k === "load" && n.place?.owner === object && n.place?.name === member) return true;
  return Object.values(n).some((v) => readsMember(v, object, member));
}

/**
 * One line per param: its name and its binding time, as a workbench page or an agent tool shows it beside the
 * Kernel listings: where each build-time read was and the builder call made next, then the Kernels that read it.
 * `topN   folded at build, read at 05-query.js:22 (before top.limit#5)`, `year   uniform, read by top.filter#0`.
 * @param {{ params: Record<string, Binding> }} lowered  what a Grammar's lower() returned
 */
export function bindingText(lowered) {
  const entries = Object.entries(lowered.params ?? {});
  const width = Math.max(0, ...entries.map(([n]) => n.length));
  return entries.map(([n, b]) => {
    const at = [...new Set(b.build.map((r) => `${r.file.replace(/^.*\//, "")}:${r.loc.start.line} (${r.by ? `before ${r.by}` : "after the last builder call"})`))];
    const text = at.length
      ? `folded at build, read at ${at.join(", ")}${b.kernels.length ? `; also read by ${b.kernels.join(", ")}` : ""}`
      : b.kernels.length ? `uniform, read by ${b.kernels.join(", ")}` : "uniform, not read";
    return `${n.padEnd(width)}   ${text}`;
  }).join("\n");
}
