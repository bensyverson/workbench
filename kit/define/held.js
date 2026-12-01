// A held Program, as its holder's analysis takes it: analyzed by its own Grammar, then lowered once, as its host
// would lower it to run it. One that does not lower has failed like one that did not build, so its holder judges no
// use of it. What lowering found of its
// frames, its declared outputs and its families' members is kept for `ctx.programs` (programs.js).
//
// `held(ctx)` is the kit's own read of those Programs: what the run needs of one and no stranger's check may see.
// kit/define's index does not export it, so no package can import it.

import { lowerRecord, LAMBDA_AT } from "./lower.js";
import { readDiagnostics } from "./handle-reads.js";
import { DefinitionError } from "./dialect.js";
import { registeredFor } from "./registry.js";
import { setOwn } from "./record.js";
import { forgetHandles } from "./handles.js";
import { inHelper } from "./scope.js";

/** @import * as T from "./define.js" */
/** @import { Runtime } from "./runtime.js" */

/**
 * Lowers a Program that built, keeping its frames' boxes and its Dialect's edges on it. A diagnostic comes back at a
 * line of the file: a lambda's, whose own `loc` is inside its source, at the call that holds it, and a helper's or a
 * constant's at its own line when the host gave its `places` (else at the Program's opening), each with that source
 * and `loc` under `lambda`, as B008 gives them. A Dialect's
 * function that throws while it lowers (`environment`) is reported at the opening too, never thrown to the holder.
 * @param {any} program  the Program (grammar.js) @param {Array<{ name: string, kind: "fn" | "const", src: string }>} units @param {T.BuildOptions} options
 * @returns {T.BuildDiagnostic[]}
 */
function lowerHeld(program, units, options) {
  const record = program.built(units);
  const opening = { file: program.root.file, loc: program.root.loc };
  let lowered;
  try { lowered = lowerRecord(program.g, record); } catch (e) { return threw(program, e, opening); }
  program.facts = { record, extents: lowered.seams?.extents ?? {}, edges: lowered.seams?.edges ?? [], declared: lowered.seams?.declared ?? {}, families: lowered.seams?.families ?? { out: {}, in: {} } };
  const lambdas = new Map(lowered.lambdas.map((l) => [l.ref.id, l.src]));
  const named = new Map([...program.g.dialect.library, ...(record.units ?? [])].map((u) => [u.name, u.src]));
  return lowered.diagnostics.map((/** @type {any} */ d) => {
    const severity = d.severity === "warning" ? "warning" : "error";
    const call = d.unit !== undefined ? opening : LAMBDA_AT.get(d);
    if (!call) return { ...d, severity }; // already at its call, or at the Dialect's line
    const src = d.unit !== undefined ? named.get(d.unit) : lambdas.get(d.ref.id);
    // a helper's own line of the file, when the host said where its text is
    const own = d.unit !== undefined && src !== undefined && options.places && Object.hasOwn(options.places, d.unit) ? inHelper(options.places[d.unit], src, d.loc) : undefined;
    return { ...d, severity, tip: d.tip ?? "", file: call.file, loc: own ?? call.loc, range: [0, 0], lambda: { src: src ?? "", loc: d.loc } };
  });
}

/**
 * What a throw while a held Program lowered says: a definition's refusal keeps its own codes; anything else is D030.
 * @param {any} program @param {unknown} e @param {{ file: string, loc: import("../parse/ast.js").Loc }} at
 * @returns {T.BuildDiagnostic[]}
 */
function threw(program, e, at) {
  const dialect = program.g.dialect.name;
  const found = e instanceof DefinitionError ? e.diagnostics : [{ code: "D030", message: `the ${dialect} Dialect threw while '${program.heldName()}' lowered: ${/** @type {Error} */ (e)?.message ?? String(e)}`, tip: "environment(record), like extent(record), reads only what the record always has" }];
  return found.map((/** @type {any} */ d) => ({ code: d.code, severity: /** @type {const} */ ("error"), message: d.message, tip: d.tip ?? "", file: at.file, loc: at.loc, range: /** @type {[number, number]} */ ([0, 0]) }));
}

/**
 * Analyzes a Program another holds, once a build: its own diagnostics, then its lowering's, then S301 for each of its
 * handles read as a value. A lowering error marks it failed in `seen`.
 * @param {any} program @param {T.BuildOptions} options @param {Map<any, { failed: boolean, units: any[] } | null>} seen
 * @returns {T.BuildDiagnostic[]}
 */
export function analyzeHeld(program, options, seen) {
  const { diagnostics } = program.analyze(options, seen);
  const result = /** @type {{ failed: boolean, units: any[] }} */ (seen.get(program));
  const lowering = result.failed ? [] : lowerHeld(program, result.units, options);
  if (lowering.some((d) => d.severity === "error")) result.failed = true;
  return [...diagnostics, ...lowering, ...readDiagnostics(program)];
}

/**
 * One held Program as the kit reads it: its record as built (the one `run` gives under its name), what its builder's
 * defineUI and defineRuntime registered (null where its package called neither), and its package's version when a host
 * loaded it with loadPackage.
 * @typedef {{ record: Record<string, any>, ui: T.UI | null, runtime: Runtime | null, version?: string }} KitHeld
 */

/** The record forms of handles whose Program is not held where they were written (B003, grammar.js). @type {WeakSet<object>} */
const STRAY = new WeakSet();

/**
 * grammar.js notes, each time it judges a handle, whether it is refused: a Program may be handed over after an earlier
 * `.check()` judged the call.
 * @param {object} form  the handle's record form @param {boolean} stray
 */
export const noteStray = (form, stray) => { if (stray) STRAY.add(form); else STRAY.delete(form); };

/**
 * Whether a handle's record form is of a Program its holder does not hold: refused already, so a check that reads
 * Programs by name must not judge the namesake's in its place.
 * @param {unknown} form
 */
export const isStray = (form) => STRAY.has(/** @type {object} */ (form));

/** Of each check's `ctx`: the Programs it may read, and the Program the check is of. @type {WeakMap<object, { programs: () => any[], owner: any }>} */
const READS = new WeakMap();
/** What a Program's checks kept, beside each record built of it. @type {WeakMap<object, unknown>} */
const BESIDE = new WeakMap();

/**
 * grammar.js notes each check's `ctx`.
 * @param {object} ctx  a check's @param {() => any[]} programs  the Programs `ctx.programs` shows that check @param {object} owner  the Program checked
 */
export const noteReads = (ctx, programs, owner) => { READS.set(ctx, { programs, owner }); };

/**
 * Holds a Program under another name than its opening one: its holder's handles, `ctx.programs` and `.part` go by it,
 * while the record built of it keeps its own. Before the Program is handed over.
 * @param {any} program  grammar.js's @param {string} name
 */
export const holdAs = (program, name) => { program.alias = name; forgetHandles(program); };

/** The Program a check is of. @param {object} ctx  a check's */
export const checkedProgram = (ctx) => of(ctx, "checkedProgram(ctx)").owner;

/** @param {object} ctx @param {string} who */
function of(ctx, who) {
  const noted = READS.get(ctx);
  if (!noted) throw new TypeError(`${who}: ctx is what a Grammar's check was handed`);
  return noted;
}

/**
 * Keeps a value beside the record that is built of the Program this check is of, for keptBeside: what a check worked
 * out and a host reads, since the record itself is what the Program's code said. The latest call of one build wins.
 * @param {object} ctx  a check's `ctx` @param {unknown} value
 */
export const keepBeside = (ctx, value) => { of(ctx, "keepBeside(ctx, value)").owner.kept = value; };

/** What a check kept beside a built record, or undefined. @param {object} record  what `run` or `.build()` gave @returns {unknown} */
export const keptBeside = (record) => BESIDE.get(record);

/** grammar.js attaches what the checks kept to a record it builds. @param {object} record @param {unknown} value */
export const attachKept = (record, value) => { if (value !== undefined) BESIDE.set(record, value); };

/**
 * Whether the Program that the held Program `part` holds as `name` is itself one `ctx.programs` shows (the same
 * value, not another of that name): what a member of a `to` family names.
 * @param {object} ctx @param {string} part @param {string} name
 */
export function holdsSame(ctx, part, name) {
  const programs = of(ctx, "holdsSame(ctx, part, name)").programs();
  const program = programs.find((p) => p.heldName() === part)?.held.get(name)?.program;
  return program !== undefined && programs.includes(program);
}

/**
 * Each Program a check may read, by name, as the kit alone reads it: the same Programs as `ctx.programs`.
 * @param {object} ctx  a check's `ctx`
 * @returns {Record<string, KitHeld>}
 */
export function held(ctx) {
  const { programs } = of(ctx, "held(ctx)");
  /** @type {Record<string, KitHeld>} */
  const out = {};
  for (const p of programs()) {
    // as for ctx.programs: a check reads only lowered Programs, so a missing record is the kit's bug
    if (!p.facts) throw new Error(`held(ctx): '${p.heldName()}' was not lowered before a check read it`);
    setOwn(out, p.heldName(), { record: p.facts.record, ...registeredFor(p.g.lower) });
  }
  return out;
}
