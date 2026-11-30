// Argument values against their specs: a data shape (B004), a lambda's source (B007), the refs and lambdas a
// value holds. One walk serves the call (checking), the record (lambdas become source text) and lowering.

import { TAG, tagged, isPlainObject, describe } from "./tags.js";
import { parseLambda } from "../parse/index.js";
import { an } from "./codes.js";
import { matchHandle, HANDLE_TEXT } from "./match-handle.js";
import { isHandle } from "./handles.js";
import { programOf, describeValue, isKitValue } from "./programs.js";
import { spelled, VALUE_CEILING } from "./spelled.js";
import { DEPTH_CEILING, NESTING_CEILING, limitOf, askSteps, stands, carry } from "./shape-memo.js";

/** @import { ArrowFunctionExpression, Expression, Loc } from "../parse/ast.js" */
/** @import * as T from "./define.js" */

/**
 * @typedef {object} Found
 * @property {Array<{ code: string, path: Array<string | number>, message: string, lambda?: LambdaAt, severity?: "warning", tip?: string, fix?: string, unquote?: string, finite?: true, value?: number, kind?: true, shape?: string, deep?: true }>} errors  errors, and warnings that do not refuse the call; `finite` marks a number that is not finite (`value`), which still fits its shape's type; `kind` a value of another kind than the shape (a number where an object goes); `shape` the innermost named shape the error was found in; `deep` a value nested past its named shape's depth
 * @property {Array<{ of: string, part: string, side: string, name: string, path: Array<string | number>, kind?: string, program?: any, off?: true, member?: string, family?: boolean, known?: boolean, form?: object }>} handles  each handle() value: the namespace its Program must be held in, its record form (`form`: the object the record keeps), the kind asked for, (at the call, not from a record) the Program it is a handle of, and `off` when its port is of the other kind
 * @property {Array<{ ns: string, name: string, dialect: string, program: any, path: Array<string | number> }>} programs  each program() argument a call was handed: the Program, its opening name and its Dialect's
 * @property {Array<{ ns: string, value: string, path: Array<string | number>, kind?: string, use?: string, tip?: string, program?: any }>} refs  `program`: the Program a ref of a program() namespace was handed, whose name `value` is; `kind`: what ref("in", { kind }) asks for; `use`: what ref(ns, { use }) says of how often a name is used; `tip`: the Grammar's own fix line for a use the kit refuses (B018)
 * @property {Array<{ shape: string, path: Array<string | number> }>} nodes  each value of a named shape, parents before children, in the order matched; a value matched under several names at one place (a oneOf's branch, a name that is another) is one node, of the innermost name
 * @property {Array<{ convention: string, src: string, ast: ArrowFunctionExpression, path: Array<string | number>, key?: string, given: "function" | "text" }>} lambdas  `given`: whether the value was a function or its source text
 */

/**
 * The lambda a diagnostic is about: its source and, when known, the place inside that source.
 * @typedef {{ src: string, loc?: Loc }} LambdaAt
 */

/** @returns {Found} */
export const found = () => ({ errors: [], refs: [], lambdas: [], nodes: [], handles: [], programs: [] });

/** A member as a file's text writes its handle: `<part>.out.<port>`. */
const IDENT = /^[A-Za-z_$][\w$]*$/;

export { DEPTH_CEILING, NESTING_CEILING };

/** @import { Asked, Matched } from "./shape-memo.js" */

/** How many characters of one form a oneOf's misfit shows, when it lists its forms. */
const FORM_WIDTH = 60;

/**
 * What a match carries down: the Grammar's named shapes (`shapes`); how many values of each name the match is inside
 * (`counts`); the names open on the value at this very place, innermost first (`open`: `at` is the place's path
 * length, and a name met again there is a shape defineGrammar refuses, D036); each named value matched so far, by its
 * name, place and the value itself (`memo`: a oneOf whose branches all hold a shape would otherwise match every nested
 * value once per branch, per level); what the named value being matched has asked so far (`asked`); how many shapes
 * down the match is, 0 at the start of an argument (`steps`), and the objects it left by a key the measure does not
 * read (`left`), both one for the whole match (`met`); and `shallow`, 0 but while only a value's own level is asked
 * about, when it is the last step asked and a named shape inside fits whatever it holds. `held` is the Grammar's
 * program() namespaces while a call's arguments are matched (a ref of one takes a builder chain, a handle() a handle),
 * and null while a record is read again (the name, the handle's record form).
 * @typedef {{ held: Set<string> | null, shapes: Record<string, unknown>, counts: Map<string, number>, open: { name: string, at: number, up: any } | undefined, memo: Map<string, Matched[]>, asked: Asked | undefined, met: { steps: number, left: Set<object> }, shallow: number }} Env
 */

/** A match's start, under a Grammar's named shapes. @param {Record<string, unknown>} [shapes] @param {Set<string> | null} [held]  the Grammar's program() namespaces at a call; null for a record @returns {Env} */
export const envOf = (shapes, held = null) => ({ held, shapes: shapes ?? {}, counts: new Map(), open: undefined, memo: new Map(), asked: undefined, met: { steps: 0, left: new Set() }, shallow: 0 });

/**
 * Appends `from` to `to` one by one: a tree holds more values than one call takes arguments, which `push(...from)` spends.
 * @template X @param {X[]} to @param {X[]} from
 */
const add = (to, from) => { for (const x of from) to.push(x); };

/** What refuses the value: the errors that are not warnings. @param {Found} o */
export const refusals = (o) => o.errors.filter((e) => e.severity !== "warning");

/** Whether a value fits a `oneOf` branch's form: nothing refuses it but a number that is not finite. @param {Found} o */
const fitsType = (o) => refusals(o).every((e) => e.finite);

/**
 * A Runtime Lambda's source: a string as is, an arrow function's text; B007 otherwise or when it does not parse.
 * @param {unknown} v
 * @returns {{ src: string, ast: ArrowFunctionExpression } | { error: string, src?: string, loc?: Loc }}
 */
export function lambdaSource(v) {
  if (typeof v !== "string" && typeof v !== "function") return { error: `a Runtime Lambda is an arrow function or its source text, not ${describe(v)}` };
  const src = String(v);
  if (typeof v === "function" && /\{\s*\[native code\]\s*\}\s*$/.test(src)) return { error: "a bound function has no source text to compile: write an arrow function" };
  const r = parseLambda(src);
  if (r.ok) return { src, ast: r.ast };
  const kind = /^\s*(async\s+)?function\b/.test(src) ? "a function expression" : typeof v === "function" && !/=>/.test(src.split("{")[0]) ? "a method shorthand" : null;
  return { src, loc: kind ? undefined : r.diagnostics[0]?.loc, error: kind ? `${kind} is not a Runtime Lambda: write an arrow function` : `the lambda does not parse: ${r.diagnostics[0]?.code} ${r.diagnostics[0]?.message}` };
}

/**
 * A constant's initializer: an expression as text, or an arrow function `() => expr`, whose body is the expression.
 * @param {unknown} v
 * @returns {{ src: string, ast: ArrowFunctionExpression } | { error: string }}
 */
export function constSource(v) {
  if (typeof v === "function") {
    const l = lambdaSource(v);
    if ("error" in l) return l;
    if (l.ast.params.length || l.ast.body.type === "BlockStatement") return { error: "a constant given as a function must be () => expression" };
    const body = /** @type {Expression} */ (l.ast.body);
    return constSource(l.src.slice(body.range[0], body.range[1]));
  }
  if (typeof v !== "string" || v.trim() === "") return { error: `a constant's initializer is an expression as text, not ${describe(v)}` };
  const r = parseLambda(`() => (${v}\n)`);
  return r.ok ? { src: v, ast: r.ast } : { error: `the constant does not parse: ${r.diagnostics[0]?.code} ${r.diagnostics[0]?.message}` };
}

/**
 * B004 for Infinity, -Infinity or NaN where a number stands. It carries the value, so a call that receives a
 * param's refused declared value can be told from one that writes its own.
 * @param {number} v @param {Array<string | number>} path
 * @returns {Found["errors"][number]}
 */
const nonFinite = (v, path) => ({ code: "B004", path, message: `${where(path)}: ${v} is not a finite number, and a record holds finite numbers only`, finite: true, value: v });

/** @param {Array<string | number>} path */
export const where = (path) => path.map((p, i) => (typeof p === "number" ? `${i === 0 ? "argument" : "item"} ${p + 1}` : `key '${p}'`)).join(", ");

/**
 * A shape in a few words, for a message: `{ value: number, min?: number }`, `string[]`, a tag by its kind.
 * @param {unknown} shape
 * @returns {string}
 */
function describeShape(shape) {
  if (typeof shape === "string") return shape;
  if (isPlainObject(shape)) return `{ ${Object.entries(shape).map(([k, x]) => `${k}: ${describeShape(x)}`).join(", ")} }`;
  const t = tagged(shape);
  if (t?.[TAG] === "data") {
    const o = /** @type {Record<string, unknown>} */ (t.opts ?? {});
    const bounds = ["min", "above", "max", "below", "whole"].filter((k) => o[k] !== undefined).map((k) => `${k}: ${o[k]}`);
    return `${describeShape(t.shape)}${bounds.length ? ` (${bounds.join(", ")})` : ""}`;
  }
  return t ? String(t[TAG]) : "a value";
}

/**
 * Whether a oneOf's record form (`hit.value`, its lambdas as text) would be read as a branch with its lambdas in
 * other places than the branch the call took: a function only a lambda form takes can steer the call to a
 * later branch that the text then ties with an earlier one. Lowering re-reads the record, so they must agree.
 * @param {unknown[]} alts @param {{ o: Found, value: unknown }} hit @param {Array<string | number>} path @param {string | undefined} key @param {Env} env
 */
function recordPicksOther(alts, hit, path, key, env) {
  // the record's form is another value at the same place: the memo tells the two apart by the value itself
  const fits = alts.map((alt) => { const o = found(); matchShape(alt, hit.value, path, o, key, { ...env, held: null }); return o; }).filter(fitsType);
  const best = fits.reduce((/** @type {Found | undefined} */ b, o) => (!b || o.lambdas.length > b.lambdas.length ? o : b), undefined);
  const places = (/** @type {Found} */ o) => JSON.stringify(o.lambdas.map((l) => l.path));
  return best !== undefined && places(best) !== places(hit.o);
}

/**
 * The oneOf branch a value takes, as matchShape picks it (among the branches that fit, the one holding the most
 * lambdas, the first on a tie); undefined when it fits none.
 * @param {unknown[]} alts @param {unknown} v @param {Record<string, unknown>} [shapes]
 * @returns {unknown}
 */
export function branchOf(alts, v, shapes) {
  const env = envOf(shapes);
  const fits = alts.map((alt) => { const o = found(); matchShape(alt, v, [], o, undefined, env); return { alt, o }; }).filter((t) => fitsType(t.o));
  return fits.reduce((/** @type {(typeof fits)[number] | undefined} */ best, t) => (!best || t.o.lambdas.length > best.o.lambdas.length ? t : best), undefined)?.alt;
}

/**
 * How many shapes into a value refused as too deep its own level is still asked about, so that inline nesting under the
 * refusal cannot spend the stack. Counted from the value, so a remembered refusal says the same wherever it stands.
 */
const OWN_LEVEL = 64;

const HELD_TIP = "a value may not hold itself: write the part it repeats as its own value, or declare it with a slot and name it";
const NESTING_TIP = `the kit takes at most ${DEPTH_CEILING} levels of one named shape and ${NESTING_CEILING} shapes of any kind on the way down: flatten it, or declare a part with a slot and name it`;

/** What a value past the nesting ceiling is told. @param {string} what  `this <name>` or `this value` @param {number} steps */
const tooFarDown = (what, steps) => `${what} is ${steps} shapes down from its argument, and a value nests at most ${NESTING_CEILING} (the kit's limit for all shapes together: each name, object, list, record and oneOf on the way is one)`;

/**
 * Matches `v` against a named shape. Depth is counted per name: a value of `name` inside k other values of `name` is
 * k + 1 deep, whatever other shapes lie between. A value past the shape's `depth`, past the kit's ceiling for one name
 * or past the one for all shapes together (`NESTING_CEILING`) is B004 here and is not walked further. Every error
 * found inside takes the innermost name it was found under (`shape`). Names that are each other with nothing in between
 * never begin (defineGrammar's D036), so meeting one is the caller's mistake and throws.
 *
 * A value is matched once per name and place however many branches reach it (shape-memo.js's `stands`).
 * @param {string} name @param {unknown} v @param {Array<string | number>} path @param {Found} out @param {string | undefined} key @param {Env} env
 * @returns {unknown}
 */
function matchNamed(name, v, path, out, key, env) {
  if (env.shallow) return v;
  for (let o = env.open; o && o.at === path.length; o = o.up) if (o.name === name) throw new TypeError(`the shape ${name} is itself with nothing in between, which defineGrammar refuses (D036): these shapes were not checked`);
  const entry = env.shapes[name];
  const { limit, declared } = limitOf(entry);
  const deep = (env.counts.get(name) ?? 0) + 1;
  const steps = env.met.steps;
  const asked = env.asked;
  if (asked) {
    if (deep > limit) asked.refused.add(name);
    else {
      asked.most.set(name, Math.max(asked.most.get(name) ?? 0, deep));
      askSteps(asked, steps);
    }
  }
  const mark = (/** @type {Found} */ o) => { for (const e of o.errors) if (e.shape === undefined) e.shape = name; };
  if (deep > limit || steps > NESTING_CEILING) {
    // too deep is said only of a value that is otherwise this shape: its own level is matched, nothing under it
    const o = found();
    matchShape(entry, v, path, o, key, { ...env, shallow: steps + OWN_LEVEL });
    if (refusals(o).length) { mark(o); add(out.errors, o.errors); return v; }
    const message = deep > limit ? `this ${name} is ${deep} deep, and ${an(name)} nests at most ${limit} (${limit === declared ? `depth: ${limit}` : `the kit's limit of ${DEPTH_CEILING}`})` : tooFarDown(`this ${name}`, steps);
    const tip = deep > limit && limit === declared ? "move it up a level, or raise depth in the Grammar's shapes"
      : deep > limit ? `a value may not hold itself, and the kit takes at most ${DEPTH_CEILING} levels of one named shape: flatten it, or declare a part with a slot and name it`
      : NESTING_TIP;
    out.errors.push({ code: "B004", path, message: `${where(path)}: ${message}`, tip, deep: true, shape: name });
    return v;
  }
  // a shape name is an identifier and a key is quoted here, so the three parts cannot run together
  // a record's form is read otherwise than a call's (a name where a builder chain stood), so the two are kept apart
  const id = `${name} ${key === undefined ? "" : JSON.stringify(key)} ${JSON.stringify(path)}${env.held ? "" : " record"}`;
  let matches = env.memo.get(id);
  if (!matches) env.memo.set(id, matches = []);
  // the value itself is part of what was matched: a record's form is matched at the place of the call's form
  let hit = matches.find((m) => Object.is(m.v, v) && stands(m, env, steps));
  if (!hit) {
    const o = found();
    /** @type {Asked} */
    const mine = { most: new Map(), steps, refused: new Set(), refusedSteps: false };
    const value = matchShape(entry, v, path, o, key, { ...env, counts: new Map(env.counts).set(name, deep), asked: mine, open: { name, at: path.length, up: env.open } });
    mark(o);
    // a node is an object or a list: a plain value under a name (a ref a oneOf took, a bounded number) is read from its node
    if (v !== null && typeof v === "object" && !o.nodes.some((n) => n.path.length === path.length)) o.nodes.unshift({ shape: name, path });
    hit = {
      v, o, value,
      most: new Map([...mine.most].map(([n, most]) => [n, most - (env.counts.get(n) ?? 0)])),
      steps: mine.steps - steps,
      exact: new Map([...mine.refused].map((n) => [n, env.counts.get(n) ?? 0])),
      step: mine.refusedSteps ? steps : undefined,
    };
    matches.push(hit);
  }
  carry(hit, env, steps);
  // copies: the builder edits the errors it reports
  add(out.errors, hit.o.errors.map((e) => ({ ...e })));
  add(out.refs, hit.o.refs);
  add(out.handles, hit.o.handles);
  add(out.lambdas, hit.o.lambdas);
  add(out.nodes, hit.o.nodes);
  return hit.value;
}

/**
 * The refusal of a whole argument that cannot be matched, or undefined: a value that holds itself, or one that spells
 * more than `VALUE_CEILING` values (spelled.js).
 * @param {unknown} v @param {Array<string | number>} path @returns {Found["errors"][number] | undefined}
 */
function unfit(v, path) {
  const m = spelled(v, path, VALUE_CEILING);
  if ("held" in m) return { code: "B004", path: m.held, message: `${where(m.held)}: this value is the one at ${where(m.of)}: it holds itself, so it has no end`, tip: HELD_TIP };
  if (m.count > VALUE_CEILING) return { code: "B004", path, message: `${where(path)}: this value spells more than ${VALUE_CEILING} values, and an argument holds at most ${VALUE_CEILING} (an object used in several places counts once per place)`, tip: "pass less in one argument: declare the parts with a slot and name them" };
  return undefined;
}

/**
 * The argument's measure reads own enumerable keys, so what a value gives otherwise (a class's getter, an inherited or
 * non-enumerable property) is measured here, on its own, before it is matched. A way round that passes through such a
 * key is not in either measure: an object left that way twice on one path holds itself. Which objects a path left
 * follows from the path, so a remembered match is unchanged.
 * @param {unknown} shape @param {object} from  the object left @param {unknown} x  what it gave @param {Array<string | number>} at @param {Found} out @param {Env} env
 * @returns {unknown}
 */
function matchUnmeasured(shape, from, x, at, out, env) {
  const { left } = env.met;
  if (left.has(from)) { out.errors.push({ code: "B004", path: at, message: `${where(at)}: this value holds itself through a getter or a property that is not enumerable, so it has no end`, tip: HELD_TIP }); return x; }
  const refusal = unfit(x, at);
  if (refusal) { out.errors.push(refusal); return x; }
  left.add(from);
  const made = matchShape(shape, x, at, out, undefined, env);
  left.delete(from);
  return made;
}

/**
 * Matches `v` against a shape, collecting into `out`; returns the value with lambdas as source text. Where no shape is
 * above this one, `v` is a whole argument, and it is measured first: one that holds itself or spells too much is one
 * B004, and nothing of it is matched.
 * @param {unknown} shape @param {unknown} v @param {Array<string | number>} path @param {Found} out @param {string} [key]
 * @param {Env} [env]  the Grammar's named shapes and where the match is among them; none for a shape that names none
 * @returns {unknown}
 */
export function matchShape(shape, v, path, out, key, env = envOf()) {
  if (env.met.steps === 0) {
    const refusal = unfit(v, path);
    if (refusal) { out.errors.push(refusal); return v; }
  }
  // one more shape down, for as long as this call lasts (NESTING_CEILING)
  env.met.steps++;
  try {
    const fail = (/** @type {string} */ m, /** @type {string} */ tip = "", /** @type {{ kind?: true, unquote?: string }} */ extra = {}) => { out.errors.push({ code: "B004", path, message: `${where(path)}: ${m}`, ...(tip ? { tip } : {}), ...extra }); return v; };
    if (typeof shape === "string" && Object.hasOwn(env.shapes, shape)) return matchNamed(shape, v, path, out, key, env);
    // the nesting ceiling is asked of every shape: a name asks above, to say which name
    if (!env.shallow) {
      const { steps } = env.met;
      if (env.asked) askSteps(env.asked, steps);
      if (steps > NESTING_CEILING) return fail(tooFarDown("this value", steps), NESTING_TIP);
    } else if (env.met.steps > env.shallow) return v;
    if (typeof shape === "string") {
      const ok = shape === "number" ? typeof v === "number" : shape === "string" ? typeof v === "string" : shape === "boolean" ? typeof v === "boolean"
        : Array.isArray(v) && v.every((x) => typeof x === (shape === "string[]" ? "string" : "number"));
      if (!ok) return fail(`expected ${shape === "string[]" ? "a list of strings" : shape === "number[]" ? "a list of numbers" : `a ${shape}`}, got ${describeValue(v)}`, "", { kind: true });
      // A record holds finite numbers only: no target, nor the IR's JSON form, can hold Infinity or NaN.
      (Array.isArray(v) ? v.map((x, i) => [x, [...path, i]]) : [[v, path]]).forEach(([x, at]) => { if (typeof x === "number" && !Number.isFinite(x)) out.errors.push(nonFinite(x, at)); });
      return Array.isArray(v) ? [...v] : v;
    }
    if (isPlainObject(shape)) {
      // a builder chain, a handle and a side are Proxies over an object: none is the plain object a shape takes
      if (!isPlainObject(v) || typeof v === "function" || isKitValue(v)) return fail(`expected an object, got ${describeValue(v)}`, "", { kind: true });
      const keys = Object.keys(shape).map((k) => [k.replace(/\?$/, ""), k.endsWith("?")]);
      /** @type {Record<string, unknown>} */
      const made = {};
      for (const [k, optional] of /** @type {Array<[string, boolean]>} */ (keys)) {
        if (!(k in v) || (optional && v[k] === undefined)) { if (!optional) fail(`missing the key '${k}'`); continue; }
        const part = shape[optional ? `${k}?` : k], x = v[k], at = [...path, k];
        // called from here, not through one more function: each frame on the way down is stack (NESTING_CEILING)
        made[k] = x === null || typeof x !== "object" || Object.prototype.propertyIsEnumerable.call(v, k) ? matchShape(part, x, at, out, undefined, env) : matchUnmeasured(part, v, x, at, out, env);
      }
      for (const k of Object.keys(v)) if (!keys.some(([s]) => s === k)) fail(`has the key '${k}', which this shape does not take (it takes ${keys.map(([s, o]) => `'${s}'${o ? "?" : ""}`).join(", ")})`);
      return made;
    }
    const s = /** @type {T.Tagged} */ (tagged(shape));
    switch (s[TAG]) {
      case "oneOf": {
        const tries = s.of.map((alt) => { const o = found(); return { o, value: matchShape(alt, v, path, o, key, env) }; });
        // The record keeps a lambda as text, which a "string" branch also takes, so a call and a later re-match
        // of its record must agree: among the branches that fit, the one holding the most lambdas wins (the
        // first on a tie). At any depth, text that parses as an arrow function is then the lambda. A number
        // that is not finite still picks the number's branch, whose B004 then says what is wrong with it.
        const shaped = tries.filter((t) => fitsType(t.o));
        const kinded = shaped.filter((t) => !t.o.handles.some((h) => h.off));
        const fits = kinded.length ? kinded : shaped;
        const hit = fits.reduce((/** @type {(typeof fits)[number] | undefined} */ best, t) => (!best || t.o.lambdas.length > best.o.lambdas.length ? t : best), undefined);
        if (hit && hit.o.lambdas.length && recordPicksOther(s.of, hit, path, key, env)) {
          return fail(`once its lambdas are text, as the record keeps them, it fits another of its forms with lambdas in other places, which the record would be read as; pass every lambda of it as a function, or as text, so the call and its record agree`);
        }
        if (hit) {
          add(out.refs, hit.o.refs);
          add(out.handles, hit.o.handles);
          add(out.lambdas, hit.o.lambdas);
          add(out.nodes, hit.o.nodes);
          add(out.errors, hit.o.errors);
          // Text that looks like an arrow function but does not parse stays text; say so, since the author
          // most likely meant the lambda.
          const broken = hit.o.lambdas.length === 0 && typeof v === "string" && /=>/.test(v) ? tries.flatMap((t) => refusals(t.o)).find((e) => e.code === "B007" && e.lambda) : undefined;
          if (broken) out.errors.push({ ...broken, severity: "warning", message: `${broken.message.replace(/\.$/, "")}; it is taken as text, not as a lambda`, tip: "fix the arrow function so it parses, if a lambda was meant" });
          return hit.value;
        }
        // A function can only have meant a lambda branch: keep that branch's B007 and its detail.
        const lambdaTries = typeof v === "function" ? tries.filter((t) => refusals(t.o).some((e) => e.code === "B007")) : [];
        if (lambdaTries.length === 1) { out.errors.push(...lambdaTries[0].o.errors); return v; }
        // A handle, or text that reads as one, meant the form that takes a handle, where one form alone does.
        const meant = isHandle(v) || (typeof v === "string" && HANDLE_TEXT.test(v)) ? tries.filter((_, i) => tagged(s.of[i])?.[TAG] === "handle") : [];
        if (meant.length === 1) { out.errors.push(refusals(meant[0].o)[0]); return v; }
        // Name the nearest form only when it is the unique best; on a tie list the forms (a few, shortened). A form
        // of another kind than the value (an object's, where a number stands) is the nearest only when every form is.
        const offKind = (/** @type {(typeof tries)[number]} */ t) => refusals(t.o).some((e) => e.kind && e.path.length === path.length);
        const pool = tries.some((t) => !offKind(t)) ? tries.filter((t) => !offKind(t)) : tries;
        const least = Math.min(...pool.map((t) => refusals(t.o).length));
        const best = pool.filter((t) => refusals(t.o).length === least);
        if (best.length === 1) {
          const e = refusals(best[0].o)[0];
          // A misfit inside a named shape (this oneOf is in one, or its nearest form is one) is said once, at its own
          // place, so a tree's message does not grow with its depth. It is one that refuses the form: a number that is
          // merely not finite would read, to a oneOf around this one, as a form the value fits.
          if (e.shape !== undefined || env.asked !== undefined) { out.errors.push(refusals(best[0].o).find((x) => !x.finite) ?? e); return v; }
          return fail(`fits none of its ${s.of.length} forms; nearest: ${e.message}`);
        }
        // every form, since the one the author meant may be the last; a long one is cut, not the list
        const shown = s.of.map((alt) => describeShape(alt)).map((text) => (text.length > FORM_WIDTH ? `${text.slice(0, FORM_WIDTH - 1)}…` : text));
        return fail(`fits none of its ${s.of.length} forms: ${shown.join(" | ")}`, "", tries.every(offKind) ? { kind: true } : {});
      }
      case "enum": return /** @type {unknown[]} */ (s.values).includes(v) ? v : fail(`expected one of ${/** @type {unknown[]} */ (s.values).map((x) => JSON.stringify(x)).join(", ")}, got ${describeValue(v)}`, "", v !== null && typeof v === "object" ? { kind: true } : {});
      case "recordOf": {
        if (!isPlainObject(v) || isKitValue(v)) return fail(`expected an object, got ${describeValue(v)}`, "", { kind: true });
        return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, matchShape(s.of, x, [...path, k], out, k, env)]));
      }
      case "listOf": {
        if (!Array.isArray(v)) return fail(`expected a list, got ${describeValue(v)}`, "", { kind: true });
        const least = /** @type {{ min?: unknown } | undefined} */ (s.opts)?.min;
        if (typeof least === "number" && v.length < least) fail(`this list takes at least ${least} item${least === 1 ? "" : "s"}, got ${v.length}`, `give it at least ${least} item${least === 1 ? "" : "s"}`);
        return v.map((x, i) => matchShape(s.of, x, [...path, i], out, key, env));
      }
      case "ref": {
        const ns = /** @type {string} */ (s.ns);
        const { kind, use, tip } = /** @type {any} */ (s).opts ?? {};
        const more = { ...(typeof kind === "string" ? { kind } : {}), ...(typeof use === "string" ? { use } : {}), ...(typeof tip === "string" ? { tip } : {}) };
        // a Program is named by its value, never by text: at a call, a ref of a program() namespace takes the builder chain
        if (env.held?.has(ns)) {
          const p = programOf(v);
          if (!p) return fail(`expected ${an(ns)}, a Program this one holds, got ${describeValue(v)}`, typeof v === "string" ? `pass the Program itself, not its name: ${IDENT.test(v) ? v : "<part>"}, the builder chain, without the quotes` : `pass the builder chain of a Program this one holds as ${an(ns)}`, { kind: true });
          out.refs.push({ ns, value: p.heldName(), path, program: p, ...more });
          return p.heldName();
        }
        if (typeof v !== "string") return fail(`expected the name of ${an(ns)}, got ${describeValue(v)}`, "", { kind: true });
        out.refs.push({ ns, value: v, path, ...more });
        return v;
      }
      case "handle": return matchHandle(s, v, path, out, env.held !== null, fail);
      case "data": {
        // data(shape, { min, max, whole }): the shape, then a number shape's bounds
        const before = refusals(out).length;
        const made = matchShape(/** @type {T.DataTag} */ (s).shape, v, path, out, key, env);
        const o = /** @type {Record<string, unknown> | undefined} */ (/** @type {T.DataTag} */ (s).opts);
        if (refusals(out).length > before || typeof v !== "number" || !o) return made;
        if (typeof o.min === "number" && !(v >= o.min)) return fail(`${v} is below its min, ${o.min}`, `give a value of at least ${o.min}`);
        if (typeof o.above === "number" && !(v > o.above)) return fail(`${v} is not above ${o.above}`, `give a value above ${o.above}`);
        if (typeof o.max === "number" && !(v <= o.max)) return fail(`${v} is above its max, ${o.max}`, `give a value of at most ${o.max}`);
        if (typeof o.below === "number" && !(v < o.below)) return fail(`${v} is not below ${o.below}`, `give a value below ${o.below}`);
        if (o.whole === true && !Number.isInteger(v)) return fail(`${v} is not a whole number (whole: true)`, "give a whole number");
        return made;
      }
      case "lambda": {
        const l = lambdaSource(v);
        if ("error" in l) { out.errors.push({ code: "B007", path, message: `${where(path)}: ${l.error}`, ...(l.src !== undefined ? { lambda: { src: l.src, ...(l.loc ? { loc: l.loc } : {}) } } : {}), ...(typeof v !== "string" && typeof v !== "function" ? { kind: /** @type {const} */ (true) } : {}) }); return v; }
        out.lambdas.push({ convention: /** @type {string} */ (s.convention), src: l.src, ast: l.ast, path, ...(key !== undefined ? { key } : {}), given: typeof v === "function" ? "function" : "text" });
        return l.src;
      }
    }
    return fail("is not checkable");
  } finally {
    env.met.steps--;
  }
}

/**
 * Matches one argument against its spec (name and opt/rest are handled by the caller).
 * @param {T.Tagged} spec @param {unknown} v @param {number} i @param {Found} out @param {Record<string, unknown>} [shapes]  the Grammar's named shapes
 * @param {Set<string>} [held]  the Grammar's program() namespaces
 */
export function matchArg(spec, v, i, out, shapes, held = new Set()) {
  switch (spec[TAG]) {
    case "data": case "ref": case "lambda": case "handle": return matchShape(spec, v, [i], out, undefined, envOf(shapes, held));
    case "program": return matchProgram(/** @type {T.ProgramTag} */ (spec), v, i, out);
  }
  return v;
}

/**
 * A program() argument at a call: a builder chain, of the spec's Dialect when it names one (B004). The value kept is
 * the Program's opening name, which the caller declares in the spec's namespace.
 * @param {T.ProgramTag} spec @param {unknown} v @param {number} i @param {Found} out
 */
function matchProgram(spec, v, i, out) {
  const ns = /** @type {string} */ (spec.ns);
  const want = /** @type {{ dialect?: string } | undefined} */ (spec.opts)?.dialect;
  const p = programOf(v);
  if (!p) {
    out.errors.push({ code: "B004", path: [i], message: `${where([i])}: expected a Program (${an(ns)}), got ${describeValue(v)}`, tip: "pass a builder chain: what a package's builder returned, <builder>(\"<name>\").<…>, held in a const or written in place", kind: true });
    return v;
  }
  if (want !== undefined && p.g.dialect.name !== want) {
    out.errors.push({ code: "B004", path: [i], message: `${where([i])}: '${p.heldName()}' is a Program of the ${p.g.dialect.name} language, and this takes only a Program of the ${want} language`, tip: `pass a Program built with the ${want} package's builder` });
    return p.heldName();
  }
  out.programs.push({ ns, name: p.heldName(), dialect: p.g.dialect.name, program: p, path: [i] });
  return p.heldName();
}
