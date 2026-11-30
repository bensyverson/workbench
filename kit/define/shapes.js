// Argument values against their specs: a data shape (B004), a lambda's source (B007), the refs and lambdas a
// value holds. One walk serves the call (checking), the record (lambdas become source text) and lowering.

import { TAG, tagged, isPlainObject, describe } from "./tags.js";
import { parseLambda } from "../parse/index.js";
import { an } from "./codes.js";
import { isHandle, handleText } from "./handles.js";
import { programOf, describeValue, isKitValue } from "./programs.js";

/** @import { ArrowFunctionExpression, Expression, Loc } from "../parse/ast.js" */
/** @import * as T from "./define.js" */

/**
 * @typedef {object} Found
 * @property {Array<{ code: string, path: Array<string | number>, message: string, lambda?: LambdaAt, severity?: "warning", tip?: string, fix?: string, unquote?: string, finite?: true, value?: number, kind?: true, shape?: string, deep?: true }>} errors  errors, and warnings that do not refuse the call; `finite` marks a number that is not finite (`value`), which still fits its shape's type; `kind` a value of another kind than the shape (a number where an object goes); `shape` the innermost named shape the error was found in; `deep` a value nested past its named shape's depth
 * @property {Array<{ of: string, part: string, side: string, name: string, path: Array<string | number>, kind?: string, program?: any, off?: true }>} handles  each handle() value: the namespace its Program must be held in, its record form, the kind asked for, (at the call, not from a record) the Program it is a handle of, and `off` when its port is of the other kind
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
const HANDLE_TEXT = /^[A-Za-z_$][\w$]*\.(?:out|in|frame|param|view)\.[A-Za-z_$][\w$]*$/;
const IDENT = /^[A-Za-z_$][\w$]*$/;

/** How many characters of one form a oneOf's misfit shows, when it lists its forms. */
const FORM_WIDTH = 60;

/** How deep one named shape nests at most, whatever its own `depth` says: a JavaScript value can hold itself. */
export const DEPTH_CEILING = 64;

/**
 * How deep a value nests at most, counted in the shapes on the way down to it from its argument's spec: every shape
 * name, object, list, record, oneOf and data() is one. The per-name ceiling alone lets shapes that hold each other in
 * a ring nest to 64 times their number, and the matcher goes down one call per shape, so this count is what bounds
 * its stack, whatever a Grammar spends per level. V8's default stack overflows from 1,090 shapes down with cold code
 * (kit/define/README.md, "Depth", has the measurement), so this is half of that.
 */
export const NESTING_CEILING = 512;

/**
 * One named value the match is inside: `at` is its path's length (the trail's values lie on one path, so two of one
 * length are at one place).
 * @typedef {{ name: string, value: unknown, at: number }} Step
 */

/**
 * What matching one named value asked of the trail above it, gathered while it is matched, so that the match can
 * stand under another trail that answers the same. Counts are as the trail it was matched under counts them.
 * @typedef {object} Asked
 * @property {number} at  the path's length at the value
 * @property {Map<string, number>} most  per name, the deepest a value of it inside was found, and passed
 * @property {number} steps  the most shapes down that a value inside was found at, and passed
 * @property {Set<string>} refused  the names a value inside was refused as too deep under
 * @property {boolean} refusedSteps  whether a value inside was refused as past the nesting ceiling
 * @property {number} heldBy  the lowest place in the trail that held a value inside (Infinity when none did)
 * @property {Array<{ name: string, value: unknown }>} here  the values asked about at the value's own place that the trail did not hold
 */

/**
 * A named value matched (`v`): what was found and made of it, and what its match asked of the trail (`Asked`, made relative to it: `most`
 * and `steps` count from the trail's own, `exact` and `step` are the trail's counts that a refusal inside spelled
 * out, `pinned` a value inside that the trail itself held, which only the same trail answers the same).
 * @typedef {{ v: unknown, o: Found, value: unknown, trail: Step[], at: number, most: Map<string, number>, steps: number, exact: Map<string, number>, step: number | undefined, pinned: boolean, heldBy: number, here: Array<{ name: string, value: unknown }> }} Matched
 */

/**
 * What a match carries down: the Grammar's named shapes (`shapes`); the named values the match is inside, outermost
 * first (`trail`), and how many of each name (`counts`); each named value matched so far, by its name, place and the
 * value itself (`memo`: a oneOf whose branches all hold a shape would otherwise match every nested value once per
 * branch, per level); what the named value being matched has asked of the trail so far (`asked`); where each object
 * was met, whether one was met in two places, the matches made since then, by the trail each was made under
 * (`own`), and how many shapes down the match is (`met`, one for the whole match); and `shallow` while only a
 * value's own level is asked about, when a named shape inside it fits whatever it holds. `held` is the Grammar's
 * program() namespaces while a call's arguments are matched (a ref of one takes a builder chain, a handle() a handle),
 * and null while a record is read again (the name, the handle's record form).
 * @typedef {{ held: Set<string> | null, shapes: Record<string, unknown>, trail: Step[], counts: Map<string, number>, memo: Map<string, Matched[]>, asked: Asked | undefined, met: { places: Map<unknown, string>, twice: boolean, own: Map<Step[], Map<string, Matched[]>>, steps: number }, shallow: boolean }} Env
 */

/** A match's start, under a Grammar's named shapes. @param {Record<string, unknown>} [shapes] @param {Set<string> | null} [held]  the Grammar's program() namespaces at a call; null for a record @returns {Env} */
export const envOf = (shapes, held = null) => ({ held, shapes: shapes ?? {}, trail: [], counts: new Map(), memo: new Map(), asked: undefined, met: { places: new Map(), twice: false, own: new Map(), steps: 0 }, shallow: false });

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

/** How deep a named shape nests at most: its `depth`, under the kit's ceiling. @param {unknown} entry @returns {{ limit: number, declared: unknown }} */
function limitOf(entry) {
  const declared = /** @type {{ depth?: unknown } | undefined} */ (tagged(entry)?.[TAG] === "data" ? /** @type {T.DataTag} */ (entry).opts : undefined)?.depth;
  return { limit: typeof declared === "number" ? Math.min(declared, DEPTH_CEILING) : DEPTH_CEILING, declared };
}

/**
 * Whether a named value matched under one trail would match the same under this one, `steps` shapes down: everything its
 * match asked of its trail is answered the same here. A value that passed its depth still passes; a refusal that
 * spelled a depth out sees the same count; no value it asked about at its own place is held by this trail. A match
 * that its own trail held a value of, or any match once an object has been met in two places (then a value far
 * inside can be one the trail holds), stands only under the same trail, the same number of shapes down as far as a
 * refusal inside spelled that out.
 * @param {Matched} m @param {Env} env @param {number} steps
 */
function stands(m, env, steps) {
  // how many shapes down is not the trail's to say: one trail reaches one place through a oneOf inside a oneOf, or not
  if (steps + m.steps > NESTING_CEILING) return false;
  if (m.step !== undefined && m.step !== steps) return false;
  if (m.pinned || env.met.twice) return m.trail.length === env.trail.length && m.trail.every((t, i) => t.name === env.trail[i].name && t.value === env.trail[i].value);
  for (const [name, more] of m.most) if ((env.counts.get(name) ?? 0) + more > limitOf(env.shapes[name]).limit) return false;
  for (const [name, count] of m.exact) if ((env.counts.get(name) ?? 0) !== count) return false;
  return !m.here.some((h) => env.trail.some((t) => t.name === h.name && t.value === h.value));
}

/**
 * Hands what a matched value asked of its trail on to the named value it was matched inside, counted under this trail.
 * @param {Matched} m @param {Env} env @param {number} steps
 */
function carry(m, env, steps) {
  const asked = env.asked;
  if (!asked) return;
  for (const [name, more] of m.most) asked.most.set(name, Math.max(asked.most.get(name) ?? 0, (env.counts.get(name) ?? 0) + more));
  asked.steps = Math.max(asked.steps, steps + m.steps);
  for (const name of m.exact.keys()) asked.refused.add(name);
  if (m.step !== undefined) asked.refusedSteps = true;
  // a pinned match stands only under its own trail, so its place in that trail is a place in this one
  if (m.pinned) asked.heldBy = Math.min(asked.heldBy, m.heldBy);
  if (m.at === asked.at) add(asked.here, m.here);
}

/**
 * Matches `v` against a named shape. Depth is counted per name: a value of `name` inside k other values of `name` is
 * k + 1 deep, whatever other shapes lie between. A value past the shape's `depth`, past the kit's ceiling for one name
 * or for all shapes together (`NESTING_CEILING`), or that holds itself is B004 here and is not
 * walked further, so a value that holds itself ends. Every error found inside takes the innermost name it was found
 * under (`shape`).
 *
 * A value is matched once per name and place however many trails reach it (`stands`): the match is kept with what it
 * asked of its trail, and stands under any trail that answers the same.
 * @param {string} name @param {unknown} v @param {Array<string | number>} path @param {Found} out @param {string | undefined} key @param {Env} env
 * @returns {unknown}
 */
function matchNamed(name, v, path, out, key, env) {
  if (env.shallow) return v;
  const entry = env.shapes[name];
  const { limit, declared } = limitOf(entry);
  const deep = (env.counts.get(name) ?? 0) + 1;
  const steps = env.met.steps;
  const isObject = v !== null && typeof v === "object";
  const heldBy = isObject ? env.trail.findLastIndex((t) => t.name === name && t.value === v) : -1;
  const held = heldBy >= 0;
  const place = JSON.stringify(path);
  // a handle and a builder chain are one object however often named, and hold no named value to meet again
  if (isObject && !isKitValue(v)) {
    const before = env.met.places.get(v);
    if (before === undefined) env.met.places.set(v, place);
    else if (before !== place) env.met.twice = true;
  }
  const asked = env.asked;
  if (asked) {
    if (held) asked.heldBy = Math.min(asked.heldBy, heldBy);
    else {
      if (deep > limit) asked.refused.add(name);
      else {
        asked.most.set(name, Math.max(asked.most.get(name) ?? 0, deep));
        if (steps > NESTING_CEILING) asked.refusedSteps = true;
        else asked.steps = Math.max(asked.steps, steps);
      }
      if (isObject && asked.at === path.length) asked.here.push({ name, value: v });
    }
  }
  const mark = (/** @type {Found} */ o) => { for (const e of o.errors) if (e.shape === undefined) e.shape = name; };
  if (held || deep > limit || steps > NESTING_CEILING) {
    // too deep is said only of a value that is otherwise this shape: its own level is matched, nothing under it
    const o = found();
    matchShape(entry, v, path, o, key, { ...env, shallow: true });
    if (refusals(o).length) { mark(o); add(out.errors, o.errors); return v; }
    const kit = `the kit's limit of ${DEPTH_CEILING}`;
    const message = held ? `this ${name} holds itself, so it has no end (${kit})`
      : deep > limit ? `this ${name} is ${deep} deep, and ${an(name)} nests at most ${limit} (${limit === declared ? `depth: ${limit}` : kit})`
      : `this ${name} is ${steps} shapes down from its argument, and a value nests at most ${NESTING_CEILING} (the kit's limit for all shapes together: each name, object, list, record and oneOf on the way is one)`;
    const tip = !held && deep > limit && limit === declared ? "move it up a level, or raise depth in the Grammar's shapes"
      : held || deep > limit ? `a value may not hold itself, and the kit takes at most ${DEPTH_CEILING} levels of one named shape: flatten it, or declare a part with a slot and name it`
      : `the kit takes at most ${DEPTH_CEILING} levels of one named shape and ${NESTING_CEILING} shapes of any kind on the way down: flatten it, or declare a part with a slot and name it`;
    out.errors.push({ code: "B004", path, message: `${where(path)}: ${message}`, tip, deep: true, shape: name });
    return v;
  }
  // a shape name is an identifier and a key is quoted here, so the three parts cannot run together
  // a record's form is read otherwise than a call's (a name where a builder chain stood), so the two are kept apart
  const id = `${name} ${key === undefined ? "" : JSON.stringify(key)} ${place}${env.held ? "" : " record"}`;
  let matches = env.memo.get(id);
  if (!matches) env.memo.set(id, matches = []);
  // the value itself is part of what was matched: a record's form is matched at the place of the call's form
  let hit = matches.find((m) => Object.is(m.v, v) && stands(m, env, steps));
  // Once an object has been met in two places a match stands only under its own trail, and a oneOf of names makes
  // a trail per branch, per level. Those matches are kept by their trail (the array itself: a trail is made once
  // and never changed), so that asking for one does not read every other trail's.
  hit ??= env.met.twice ? env.met.own.get(env.trail)?.get(id)?.find((m) => Object.is(m.v, v) && stands(m, env, steps)) : undefined;
  if (!hit) {
    const o = found();
    /** @type {Asked} */
    const mine = { at: path.length, most: new Map(), steps, refused: new Set(), refusedSteps: false, heldBy: Infinity, here: [] };
    const trail = [...env.trail, { name, value: v, at: path.length }];
    const value = matchShape(entry, v, path, o, key, { ...env, trail, counts: new Map(env.counts).set(name, deep), asked: mine });
    // this trail was this call's, so nothing asks under it again: what was kept by it is let go
    env.met.own.delete(trail);
    mark(o);
    // a node is an object or a list: a plain value under a name (a ref a oneOf took, a bounded number) is read from its node
    if (isObject && !o.nodes.some((n) => n.path.length === path.length)) o.nodes.unshift({ shape: name, path });
    hit = {
      v, o, value, trail: env.trail, at: path.length,
      most: new Map([...mine.most].map(([n, most]) => [n, most - (env.counts.get(n) ?? 0)])),
      steps: mine.steps - steps,
      exact: new Map([...mine.refused].map((n) => [n, env.counts.get(n) ?? 0])),
      step: mine.refusedSteps ? steps : undefined,
      // held from this value down is the value's own doing; held from above it is the trail's
      pinned: mine.heldBy < env.trail.length, heldBy: mine.heldBy, here: mine.here,
    };
    if (!env.met.twice) matches.push(hit);
    else {
      let byId = env.met.own.get(env.trail);
      if (!byId) env.met.own.set(env.trail, byId = new Map());
      const kept = byId.get(id);
      if (kept) kept.push(hit); else byId.set(id, [hit]);
    }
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
 * Matches `v` against a shape, collecting into `out`; returns the value with lambdas as source text.
 * @param {unknown} shape @param {unknown} v @param {Array<string | number>} path @param {Found} out @param {string} [key]
 * @param {Env} [env]  the Grammar's named shapes and where the match is among them; none for a shape that names none
 * @returns {unknown}
 */
export function matchShape(shape, v, path, out, key, env = envOf()) {
  // one more shape down, for as long as this call lasts (NESTING_CEILING)
  env.met.steps++;
  try {
    const fail = (/** @type {string} */ m, /** @type {string} */ tip = "", /** @type {{ kind?: true, unquote?: string }} */ extra = {}) => { out.errors.push({ code: "B004", path, message: `${where(path)}: ${m}`, ...(tip ? { tip } : {}), ...extra }); return v; };
    if (typeof shape === "string") {
      if (Object.hasOwn(env.shapes, shape)) return matchNamed(shape, v, path, out, key, env);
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
        made[k] = matchShape(shape[optional ? `${k}?` : k], v[k], [...path, k], out, undefined, env);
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
          if (e.shape !== undefined || env.trail.length) { out.errors.push(refusals(best[0].o).find((x) => !x.finite) ?? e); return v; }
          return fail(`fits none of its ${s.of.length} forms; nearest: ${e.message}`);
        }
        // every form, since the one the author meant may be the last; a long one is cut, not the list
        const shown = s.of.map((alt) => describeShape(alt)).map((text) => (text.length > FORM_WIDTH ? `${text.slice(0, FORM_WIDTH - 1)}…` : text));
        return fail(`fits none of its ${s.of.length} forms: ${shown.join(" | ")}`, "", tries.every(offKind) ? { kind: true } : {});
      }
      case "enum": return /** @type {unknown[]} */ (s.values).includes(v) ? v : fail(`expected one of ${/** @type {unknown[]} */ (s.values).map((x) => JSON.stringify(x)).join(", ")}, got ${describeValue(v)}`);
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
      case "handle": {
        const sides = /** @type {string[]} */ (Array.isArray(s.sides) ? s.sides : [s.sides]);
        const { of, kind } = /** @type {{ of: string, kind?: string }} */ (s.opts);
        const asked = kind === undefined ? {} : { kind };
        if (env.held === null) {
          // a record's form, read again: { part, side, name }
          const r = /** @type {Record<string, unknown>} */ (v);
          if (!isPlainObject(v) || isKitValue(v) || typeof r.part !== "string" || typeof r.name !== "string" || !sides.includes(/** @type {string} */ (r.side)) || Object.keys(r).length !== 3) return fail(`expected a handle's record form, { part, side, name } with the side ${sides.join(" or ")}, got ${describeValue(v)}`, "", { kind: true });
          out.handles.push({ of, part: r.part, side: /** @type {string} */ (r.side), name: r.name, path, ...asked });
          return { part: r.part, side: r.side, name: r.name };
        }
        const member = `<part>.${sides[0]}.<member>`;
        if (!isHandle(v)) {
          const text = typeof v === "string" && HANDLE_TEXT.test(v) ? v : undefined;
          const tip = text ? `write the handle, not text: ${text}, without the quotes`
            : programOf(v) ? `a Program is not one of its members: name one, ${member}`
            : `pass a handle of a Program this one holds as ${an(of)}: ${member}`;
          return fail(`expected a handle (${sides.join(" or ")} of ${an(of)}), got ${describeValue(v)}`, tip, { kind: true, ...(text ? { unquote: text } : {}) });
        }
        if (!sides.includes(v.side)) return fail(`${handleText(v)} is ${an(v.side)} handle, and this takes ${sides.join(" or ")}`, `pass ${sides.map((x) => `${v.part}.${x}.<member>`).join(" or ")}`);
        // known at the call: the port's kind, which picks the form of a oneOf. Refusing it is heldProblems' (B003)
        const port = kind !== undefined && v.known ? /** @type {any} */ (v.program).g.dialect.seams?.[v.side]?.[v.name] : undefined;
        const off = port !== undefined && (port.seam.kind === "event") !== (kind === "event");
        out.handles.push({ of, part: v.part, side: v.side, name: v.name, path, program: v.program, ...asked, ...(off ? { off: /** @type {const} */ (true) } : {}) });
        return { part: v.part, side: v.side, name: v.name };
      }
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
