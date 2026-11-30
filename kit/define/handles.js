// The handles every generated builder has (the seams draft's "Handles"): `.out.<port>`, `.in.<port>`,
// `.frame.<name>`, `.param.<name>` (a declared param, the target of a param wire) and `.view.<view>` (a view the
// package's UI declares, for a glue's layout: the view contract), read-only, on any builder of a Program's chain. A handle names a port or a frame of one part
// for kit/compose's `.wire` and `.frame`; it is not a value. Reading one as a number or a string (arithmetic, a
// comparison, a template) records where on its Program, which kit/compose reports as S301. A handle tested as a
// condition cannot be caught this way (an object is always truthy); kit/compose's scanGlue finds it in the glue's text.
// The handles live here, inside kit/define, so a builder diagnostic still points at the author's line (site.js
// skips this folder's frames); a wrapper around the builder would move every one into the wrapper's file.

import { callSite } from "./site.js";

/** @import { Seams } from "./define.js" */
/** @import { Loc } from "../parse/ast.js" */

const HANDLE = Symbol("kit/define handle");
/** The sides a builder answers. */
export const SIDES = Object.freeze(/** @type {const} */ (["out", "in", "frame", "param"]));

/**
 * A handle: the part (its Program and name), its Dialect, which side, which name, and whether the part has it.
 * A port's carries its seam type's text, a frame's its dims, a param's the seam its declaration's value gives (when it
 * has one: `paramSeam`); `known` is false for a name the part lacks, which kit/compose reports (S111) with what the
 * part does have.
 * @typedef {{ readonly program: object, readonly part: string, readonly dialect: string, readonly side: "out" | "in" | "frame" | "param" | "view", readonly name: string, readonly known: boolean, readonly seam?: string, readonly dims?: number, readonly label?: string, readonly frame?: string | null }} Handle
 */

/** @param {unknown} v @returns {v is Handle} */
export const isHandle = (v) => v !== null && typeof v === "object" && /** @type {any} */ (v)[HANDLE] === true;

/** Every side object made (`<part>.out`, `.param`, `.view`): a value that is not a handle, though it holds them. @type {WeakSet<object>} */
const SIDE_OBJECTS = new WeakSet();

/** Whether a value is one side of a Program, `<part>.out`: all its handles, not one of them. @param {unknown} v */
export const isSide = (v) => v !== null && (typeof v === "object" || typeof v === "function") && SIDE_OBJECTS.has(v);

/** A handle as messages write it: `level.out.picked`. @param {Handle} h */
export const handleText = (h) => `${h.part}.${h.side}.${h.name}`;

/** Properties a handle may lack (`seam` on a frame, `dims` on a port) and the one promises probe: reading them is not a mistake. */
const OPTIONAL = new Set(["seam", "dims", "then", "label", "frame"]);

/**
 * The views each package declares, by its builder's own `lower` (two builders may share a definition, and a wrapper
 * that copies a builder keeps it): what the latest `defineUI` on that builder said, each
 * view's label (its name when it gives none) and the Dialect frame it draws in (null when none).
 * @type {WeakMap<object, Readonly<Record<string, { label: string, frame: string | null }>>>}
 */
const VIEWS = new WeakMap();

/**
 * defineUI tells a builder's Grammar the views its package declares, so `<part>.view.<view>` is known like a port. A
 * second defineUI on one builder replaces the first: a package has one UI, and the latest is the one in force.
 * @param {object} grammar  the builder's `lower` @param {unknown} views  the UI's `views`
 */
export function noteViews(grammar, views) {
  const declared = views !== null && typeof views === "object" ? /** @type {Record<string, any>} */ (views) : {};
  VIEWS.set(grammar, Object.freeze(Object.fromEntries(Object.entries(declared).map(([n, v]) => [n, Object.freeze({ label: typeof v?.label === "string" ? v.label : n, frame: typeof v?.frame === "string" ? v.frame : null })]))));
}

/** The views a builder's package declares, or undefined while no UI is defined for it. @param {object} grammar  the builder's `lower` */
export const viewsOf = (grammar) => VIEWS.get(grammar);

/** Each Program's sides, made once. @type {WeakMap<object, Partial<Record<"out" | "in" | "frame", object>>>} */
const made = new WeakMap();
/** Where each Program's handles were read as values. @type {WeakMap<object, Array<{ handle: string, file: string, loc: Loc }>>} */
const reads = new WeakMap();

/**
 * Where a Program's handles were read as values at build time, in order.
 * @param {object | undefined} program
 * @returns {ReadonlyArray<{ handle: string, file: string, loc: Loc }>}
 */
export const valueReadsOf = (program) => (program ? reads.get(program) ?? [] : []);

/**
 * One handle, frozen; reading a property it lacks throws S301, and reading it as a number or string records where.
 * @param {object} program @param {string} part @param {string} dialect @param {Handle["side"]} side @param {string} name
 * @param {boolean} known @param {string | null} seam @param {number} [dims] @param {{ label: string, frame: string | null }} [view]  a declared view's label and frame
 * @returns {Handle}
 */
function makeHandle(program, part, dialect, side, name, known, seam, dims, view) {
  const text = `${part}.${side}.${name}`;
  const handle = Object.freeze({
    [HANDLE]: true, program, part, dialect, side, name, known,
    ...(seam !== null ? { seam } : {}),
    ...(dims !== undefined ? { dims } : {}),
    ...(view ? { label: view.label, frame: view.frame } : {}),
    [Symbol.toPrimitive]() {
      const list = reads.get(program) ?? [];
      reads.set(program, list);
      list.push({ handle: text, ...callSite() });
      return Number.NaN;
    },
    toString() { return `[handle ${text}]`; },
    toJSON() { return `[handle ${text}]`; },
  });
  // A property the handle lacks would read as undefined, so `a.out.x.y` in a test takes a branch silently: it throws.
  return new Proxy(handle, {
    get(t, prop, receiver) {
      if (typeof prop === "symbol" || prop in t || OPTIONAL.has(prop)) return Reflect.get(t, prop, receiver);
      const { file, loc } = callSite();
      throw Object.assign(new Error(`${text}.${prop} is read at build time; a handle is not a value: it only names a port, a frame or a param, for .wire and .frame (S301 at ${file}:${loc.start.line})`), { code: "S301", file, loc });
    },
  });
}

/**
 * One side of a Program: a read-only object of its handles. Its own keys are the names the Dialect declares
 * (so Object.keys lists them); any other name gives a handle with `known: false`, for kit/compose to report.
 * @param {object} program @param {"out" | "in" | "frame"} side @param {Seams} seams @param {string} part @param {string} dialect
 * @returns {object}
 */
export function sideOf(program, side, seams, part, dialect) {
  const all = made.get(program) ?? {};
  made.set(program, all);
  const done = all[side];
  if (done) return done;
  const declared = side === "out" ? seams.out : side === "in" ? seams.in : seams.frames;
  /** @param {string} name @param {boolean} known @returns {Handle} */
  const make = (name, known) => {
    const port = side === "frame" ? undefined : known ? /** @type {any} */ (declared)[name] : undefined;
    const frame = side === "frame" && known ? seams.frames[name] : undefined;
    return makeHandle(program, part, dialect, side, name, known, port ? /** @type {string} */ (port.seamText) : null, frame ? frame.dims : undefined);
  };
  const target = Object.freeze(Object.assign(Object.create(null), Object.fromEntries(Object.keys(declared).map((n) => [n, make(n, true)]))));
  /** @type {Map<string, Handle>} */
  const unknown = new Map();
  const proxy = new Proxy(target, {
    get(t, prop) {
      if (typeof prop === "symbol" || prop === "then") return undefined;
      if (Object.hasOwn(t, prop)) return t[prop];
      let h = unknown.get(prop);
      if (!h) unknown.set(prop, (h = make(prop, false)));
      return h;
    },
    set() { return false; },
  });
  all[side] = proxy;
  SIDE_OBJECTS.add(proxy);
  return proxy;
}

/**
 * The seam a param's declaration gives a wire into it: its value's type, `f64` for a number, `bool`, `str`, or the
 * enum of its `options` for a string that has them; null for a declaration a wire cannot set (a date, an object).
 * @param {unknown} decl @returns {string | null}
 */
export function paramSeam(decl) {
  if (decl === null || typeof decl !== "object") return null;
  const d = /** @type {{ value?: unknown, options?: unknown, kind?: unknown }} */ (decl);
  if (d.kind !== undefined) return null;
  if (typeof d.value === "number") return "f64";
  if (typeof d.value === "boolean") return "bool";
  if (typeof d.value !== "string") return null;
  return Array.isArray(d.options) && d.options.length && d.options.every((o) => typeof o === "string") ? d.options.map((o) => `'${o}'`).join(" | ") : "str";
}

/** Each Program's view handles, by name, each with the declared view it was made for. @type {WeakMap<object, Map<string, { view: unknown, handle: Handle }>>} */
const viewHandles = new WeakMap();

/**
 * A Program's view side: `<part>.view.<view>` for any name, each `known: false`, since the views are the package's
 * UI's, which a builder does not hold: kit/compose judges the name against the UI when a layout places it (S111). With
 * `method` (the Grammar has a slot or a child construct named `view`), the side is that method too: calling it is the
 * Grammar's, and every name answers as a view handle.
 * @param {object} program @param {string} part @param {string} dialect @param {Function} [method]
 * @param {object} [grammar]  the `lower` of the Program's builder, whose views `defineUI` tells (noteViews): a declared view's handle is `known` and carries its `label` and `frame`
 * @returns {object}
 */
export function viewSideOf(program, part, dialect, method, grammar) {
  const cache = viewHandles.get(program) ?? new Map();
  viewHandles.set(program, cache);
  /** @param {string} name */
  const handle = (name) => {
    const views = grammar ? VIEWS.get(grammar) : undefined;
    const view = views && Object.hasOwn(views, name) ? views[name] : undefined;
    // one handle per view while the UI stands; a UI defined since (or again) makes it anew
    let made = cache.get(name);
    if (!made || made.view !== view) cache.set(name, (made = { view, handle: makeHandle(program, part, dialect, "view", name, view !== undefined, null, undefined, view) }));
    return made.handle;
  };
  const side = new Proxy(method ?? Object.create(null), {
    get(t, prop, receiver) {
      if (typeof prop === "symbol") return method ? Reflect.get(t, prop, receiver) : undefined;
      if (!method && prop === "then") return undefined;
      return handle(prop);
    },
    set() { return false; },
  });
  SIDE_OBJECTS.add(side);
  return side;
}

/** Each Program's param handles, by name and whether it was declared when first read. @type {WeakMap<object, Map<string, Handle>>} */
const paramHandles = new WeakMap();

/**
 * A Program's param side: `<part>.param.<name>` for each param it declares (`declared()`, read at each access, since
 * the chain declares them as it goes), and a `known: false` handle for any other name. With `method` (the Grammar's
 * param slot is itself named `param`), the side is that method too: calling it declares a param, and every name, the method's own
 * properties (`call`, `bind`, `length` …) among them, answers as a param handle: a call never reads them.
 * @param {{ declared(): Map<string, unknown> }} program @param {string} part @param {string} dialect @param {Function} [method]
 * @returns {object}
 */
export function paramSideOf(program, part, dialect, method) {
  const cache = paramHandles.get(program) ?? new Map();
  paramHandles.set(program, cache);
  /** @param {string} name */
  const handle = (name) => {
    const decl = program.declared().get(name);
    const known = program.declared().has(name);
    const k = `${known}:${name}`;
    let h = cache.get(k);
    if (!h) cache.set(k, (h = makeHandle(program, part, dialect, "param", name, known, known ? paramSeam(decl) : null)));
    return h;
  };
  const side = new Proxy(method ?? Object.create(null), {
    get(t, prop, receiver) {
      if (typeof prop === "symbol") return method ? Reflect.get(t, prop, receiver) : undefined;
      if (program.declared().has(prop)) return handle(prop);
      if (!method && prop === "then") return undefined;
      return handle(prop);
    },
    set() { return false; },
  });
  SIDE_OBJECTS.add(side);
  return side;
}
