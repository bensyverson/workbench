// The state of lowering one lambda: scopes and unique local names, the statement
// sink that expressions spill into, narrowing facts, effects, and diagnostics.

import { LineTable } from "../parse/lexer.js";
import { handleRoles } from "./handles.js";

/** @import { Diagnostic, Node, ArrowFunctionExpression, ReturnStatement } from "../parse/ast.js" */
/** @import { Type, Expr, Stmt, Local, Effect, EffectVerb, Span } from "../ir/ir.js" */
/** @import { Environment, SlotRef, SlotDecl, Signatures } from "./environment.js" */
/** @import { LowerCode } from "./codes.js" */

/**
 * @typedef {object} Binding
 * @property {string} name   The unique IR name.
 * @property {Type} t
 * @property {Local["kind"]} kind
 * @property {true} [dead]  In its temporal dead zone: declared, but its initializer is still running.
 * @property {{ code: LowerCode, message: string, tip: string }} [pending]  Reported at the first use: a type lowering could not infer.
 * @property {number} [site]  A `let`'s: where its name is declared, by offset.
 */

/** Effects a query callback may have: reads only. */
const PURE = new Set(["read", "input"]);

/** Expression kinds whose value cannot change between evaluation and use. */
const CONSTANT_KINDS = new Set(["num", "str", "bool", "null", "undef", "global"]);

/** Expression fields that hold child expressions. */
const CHILD_KEYS = ["args", "test", "then", "else", "recv", "of", "value", "init", "list", "index", "items", "parts"];

export class Lowerer {
  /**
   * @param {Environment} environment
   * @param {string} src
   * @param {SlotRef} slot
   * @param {SlotDecl} decl
   * @param {Signatures} sigs
   * @param {ArrowFunctionExpression} ast
   */
  constructor(environment, src, slot, decl, sigs, ast) {
    this.environment = environment;
    this.src = src;
    this.slot = slot;
    this.decl = decl;
    this.sigs = sigs;
    this.ast = ast;
    /** Whether this lambda is lowered under the CPU tier's rules: its slot's tier, or a helper a CPU slot reaches. */
    this.cpu = decl.tier === "cpu" || (slot.kind === "helper" && (sigs.cpu ?? []).includes(`${slot.on}.${slot.key}`));
    /** The CPU-only features it uses, the first of each kind (needs.js). @type {import("./environment.js").NeedSite[]} */
    this.needs = [];
    /** The record type a `let` takes from its declaration on, since a later assignment widens it, by the name's offset: what an earlier lowering of this lambda learned (index.js). @type {ReadonlyMap<number, Type>} */
    this.widened = new Map();
    /** What this lowering learned of the same, beyond `widened`. @type {Map<number, Type>} */
    this.wider = new Map();
    /** Empty list expressions whose item type is not known yet (needs.js). @type {Set<Expr>} */
    this.pendingLists = new Set();
    /** The item type each empty list literal of this lambda was given, by the literal's start offset (needs.js: it reaches the next pass). @type {Map<number, Type>} */
    this.listTypes = new Map();
    /** A helper's parameters: the first item type pushed onto the list each holds, by name (cpu.js). @type {Map<string, Type>} */
    this.paramPushes = new Map();
    this.lines = new LineTable(src);
    /** @type {Diagnostic[]} */
    this.diagnostics = [];
    /** @type {Local[]} */
    this.locals = [];
    /** @type {Map<string, Binding>[]} */
    this.scopes = [new Map()];
    /** Unique names of optional locals known to be present here. */
    this.narrowed = new Set();
    /** Counters of the enclosing loops that run to the end of a list, each with that list's unique name: `xs[i]` there is not past the end. @type {Map<string, string>} */
    this.countsTo = new Map();
    /** The one index node to lower without its loop narrowing. @type {Node | null} */
    this.keepEmpty = null;
    /** Unique names of consts bound to a loop-index read: narrowed, but still optional when checked. @type {Set<string>} */
    this.presumed = new Set();
    /** @type {Stmt[]} */
    this.out = [];
    /** Depth inside query callbacks, where only reads are allowed. */
    this.pure = 0;
    /** @type {Type[]} */
    this.returns = [];
    /** The `return;` statements of an inferred-return body, for the helper check that a value path has none. @type {ReturnStatement[]} */
    this.bareReturns = [];
    /** @type {Array<{ name: string, t: Type }>} */
    this.emits = [];
    /** @type {import("./index.js").LowerResult["calls"]} */
    this.calls = [];
    /** @type {WeakMap<object, Effect[]>} */
    this.fx = new WeakMap();
    this.temps = 0;
    /** Every identifier in the source, so generated names never collide. */
    this.taken = new Set();
    /** Names the lambda itself declares; a callback parameter with one of these is renamed. */
    this.reserved = new Set();
    scanNames(ast, this.taken, this.reserved, true);
    /** Where each identifier stands, for the handle rule (L018). */
    this.handleRoles = handleRoles(ast);
    /** @type {Set<string>} the expressions already refused L018 for a handle, by name and range */
    this.handleRefused = new Set();
    /** @type {Set<string>} helpers this lambda calls that do not lower: it gets no kernel, and no diagnostic of its own for that */
    this.blockedBy = new Set();
  }

  /**
   * Records a diagnostic.
   * @param {LowerCode} code
   * @param {{ range: [number, number] } | Span} at
   * @param {string} message
   * @param {string} tip
   */
  error(code, at, message, tip) {
    const range = /** @type {[number, number]} */ (Array.isArray(at) ? at : at.range);
    if (this.diagnostics.some((d) => d.code === code && d.range[0] === range[0] && d.range[1] === range[1])) return;
    this.diagnostics.push({
      code, severity: "error", message, tip,
      loc: { start: this.lines.at(range[0]), end: this.lines.at(range[1]) },
      range: [range[0], range[1]],
    });
  }

  /** Whether lowering has reported an error. */
  get failed() { return this.diagnostics.some((d) => d.severity === "error"); }

  /**
   * Declares a local in the current scope and returns its unique name.
   * @param {string} source
   * @param {Type} t
   * @param {Local["kind"]} kind
   * @param {{ callback?: boolean, pending?: Binding["pending"], site?: number }} [opts]
   */
  declare(source, t, kind, opts = {}) {
    let name = source;
    const used = (/** @type {string} */ n) => this.locals.some((l) => l.name === n);
    if (used(name) || (opts.callback && this.reserved.has(name))) {
      let n = 1;
      while (used(`${source}_${n}`) || this.taken.has(`${source}_${n}`)) n++;
      name = `${source}_${n}`;
    }
    this.locals.push({ name, t, kind, ...(name !== source ? { source } : {}) });
    this.scopes[this.scopes.length - 1].set(source, { name, t, kind, ...(opts.pending ? { pending: opts.pending } : {}), ...(opts.site === undefined ? {} : { site: opts.site }) });
    return name;
  }

  /**
   * A new temporary of type `t`.
   * @param {Type} t
   */
  temp(t) {
    let name;
    do name = `t${this.temps++}`; while (this.taken.has(name));
    this.locals.push({ name, t, kind: "temp" });
    return name;
  }

  /**
   * Binds `source` in the current scope to an existing local (a reduce accumulator).
   * @param {string} source
   * @param {Binding} b
   */
  alias(source, b) { this.scopes[this.scopes.length - 1].set(source, b); }

  /**
   * Runs `fn` with `names` declared but not yet initialized, as JavaScript has them while a
   * declaration's own initializer runs: a read of one is an error, never of an outer name.
   * @template R
   * @param {string[]} names
   * @param {() => R} fn
   * @returns {R}
   */
  deadZone(names, fn) {
    this.scopes.push(new Map());
    this.hoist(names);
    try { return fn(); } finally { this.scopes.pop(); }
  }

  /**
   * Declares `names` in the current scope as dead, until `declare` replaces each with its real binding.
   * @param {string[]} names
   */
  hoist(names) {
    const scope = this.scopes[this.scopes.length - 1];
    for (const n of names) scope.set(n, { name: n, t: /** @type {Type} */ ("unknown"), kind: /** @type {Local["kind"]} */ ("const"), dead: true });
  }

  /** @param {string} source */
  lookup(source) {
    for (let i = this.scopes.length - 1; i >= 0; i--) {
      const b = this.scopes[i].get(source);
      if (b) return b;
    }
    return undefined;
  }

  /**
   * Runs `fn` in a new scope; narrowing facts learned inside do not leak out.
   * @template R
   * @param {() => R} fn
   * @param {Iterable<string>} [facts]  Names known present inside.
   * @returns {R}
   */
  scoped(fn, facts = []) {
    const saved = new Set(this.narrowed);
    for (const f of facts) this.narrowed.add(f);
    this.scopes.push(new Map());
    try { return fn(); } finally { this.scopes.pop(); this.narrowed = saved; }
  }

  /**
   * Runs `fn` with a fresh statement sink and returns what it emitted.
   * @template R
   * @param {() => R} fn
   * @param {Iterable<string>} [facts]
   * @returns {{ stmts: Stmt[], value: R }}
   */
  capture(fn, facts) {
    const saved = this.out;
    this.out = [];
    try {
      const value = this.scoped(fn, facts);
      return { stmts: this.out, value };
    } finally { this.out = saved; }
  }

  /**
   * Finishes an expression node: its effects are its children's, then `own`.
   * @template {Expr} E
   * @param {E} e
   * @param {Effect[]} [own]
   * @returns {E}
   */
  ex(e, own = []) {
    this.checkEffects(own, e.span);
    this.fx.set(e, dedupe([...childEffects(e, this.fx), ...own]));
    return e;
  }

  /**
   * Appends a statement, recording its effects: those of its own expressions, then `own`.
   * @param {Stmt extends infer S ? S extends Stmt ? Omit<S, "effects"> : never : never} s
   * @param {Effect[]} [own]
   */
  emit(s, own = []) {
    this.checkEffects(own, s.span);
    const stmt = /** @type {Stmt} */ ({ ...s, effects: dedupe([...childEffects(s, this.fx), ...own]) });
    this.out.push(stmt);
    return stmt;
  }

  /**
   * The effects of an expression already lowered.
   * @param {Expr} e
   */
  effectsOf(e) { return this.fx.get(e) ?? []; }

  /**
   * Whether `e` yields the same value however late it is read.
   * @param {Expr} e
   * @returns {boolean}
   */
  stable(e) {
    if (CONSTANT_KINDS.has(e.k)) return true;
    // A read-only field that records no read (a handle like w.rng, a baked constant) cannot change.
    if (e.k === "load") return !e.place.store && this.effectsOf(e).length === 0 && this.stable(e.place.recv);
    if (e.k !== "local") return false;
    const local = this.locals.find((l) => l.name === e.name);
    return !local || local.kind !== "let";
  }

  /**
   * Judges one effect against the slot's `may`: a read of a total the slot may bump is L017 (whichever order the host
   * runs instances in would show), anything `may` does not list is L004.
   * @param {Effect} effect @param {EffectVerb} verb @param {Span} span
   * @param {string | null} via  the helper or method the effect comes through, null when it is the lambda's own
   */
  checkMay(effect, verb, span, via) {
    const may = /** @type {string[]} */ (this.decl.may);
    const target = effect.slice(verb.length + 1);
    if (verb === "read" && target && may.some((m) => mayMatch(m, `bump ${target}`))) {
      // Read here, the total is named as written; through a call, the span is the call, so it is named Owner.member.
      const what = via ? `'${target}' is a total this ${this.slot.kind} may bump, so it may not read it through ${via}.` : `'${this.src.slice(span[0], span[1])}' is a total this ${this.slot.kind} may bump, so it may not read it.`;
      this.error("L017", span, what, `A slot that bumps a total never reads it, so the order instances run in cannot show; read it in a slot that does not bump it.`);
      return;
    }
    if (may.some((m) => mayMatch(m, effect))) return;
    const helper = this.slot.kind === "helper";
    const allowed = may.length ? `it may only ${may.map((m) => `'${m}'`).join(", ")}` : "it may do nothing but compute";
    this.error("L004", span, `${helper ? `The helper ${this.slot.key}` : `A ${this.slot.kind}`} may not '${effect}'.`, helper ? `A helper may only read (${may.join(", ") || "nothing"}); ${verb === "read" ? this.passInTip(target) : "make the change in the lambda that calls it"}.` : `${allowed[0].toUpperCase()}${allowed.slice(1)}.`);
  }

  /**
   * How a helper gets a value it may not read: as an argument, read where reading it is allowed. A slot that may
   * bump a total may not read it (L017), so for a total that is a slot that does not bump it.
   * @param {string} target  `Owner.member`
   */
  passInTip(target) {
    const [owner, name] = target.split(".");
    const member = name === undefined ? undefined : this.environment.objects[owner]?.members[name];
    if (member?.kind === "value" && member.bump) return `pass ${target} in as an argument, read in a slot that may read it and does not bump it (a slot that may bump a total never reads it)`;
    return "read it in a lambda whose slot may read it and pass the value in";
  }

  /**
   * Reports effects this position may not have: state changes inside a query callback, verbs the slot forbids, and
   * effects outside its `may`.
   * @param {Effect[]} effects
   * @param {Span} span
   */
  checkEffects(effects, span) {
    // A call lists `call <callee>` before the callee's effects, so the others come through that callee.
    const via = effects.find((e) => e.startsWith("call "))?.slice("call ".length) ?? null;
    for (const effect of effects) {
      const verb = /** @type {EffectVerb} */ (effect.split(" ")[0]);
      // `call` only marks that a program function was called; the callee's own effects are listed beside it and judged here.
      if (this.pure > 0 && !PURE.has(verb) && verb !== "call") {
        this.error("L006", span, `A query callback must be pure, but this has the effect '${effect}'.`, "Keep callbacks pure: compute the effect after the query, from its result.");
      }
      if (this.decl.may && verb !== "call") this.checkMay(effect, verb, span, via);
      if (this.decl.forbid.includes(verb)) {
        const why = this.decl.forbidWhy ?? `a ${this.slot.kind} does not allow ${verb}`;
        this.error("L004", span, `A ${this.slot.kind} may not '${effect}'.`, this.decl.forbidMove ? `${this.decl.forbidMove}: ${why}.` : `${why[0].toUpperCase()}${why.slice(1)}.`);
      }
    }
  }
}

/**
 * Whether a `may` pattern allows an effect: the same verb, and the pattern's target absent, the same, or holding it.
 * @param {string} pattern @param {string} effect
 */
export function mayMatch(pattern, effect) {
  const [pv, pt = ""] = splitVerb(pattern), [ev, et = ""] = splitVerb(effect);
  return pv === ev && (pt === "" || et === pt || et.startsWith(`${pt}.`));
}

/** @param {string} s */
function splitVerb(s) {
  const at = s.indexOf(" ");
  return at < 0 ? [s] : [s.slice(0, at), s.slice(at + 1)];
}

/**
 * Child expressions' effects, in evaluation order.
 * @param {object} node
 * @param {WeakMap<object, Effect[]>} fx
 * @returns {Effect[]}
 */
function childEffects(node, fx) {
  /** @type {Effect[]} */
  const out = [];
  const o = /** @type {Record<string, unknown>} */ (node);
  if (o.k === "load" || o.k === "store" || o.k === "bump") out.push(...(fx.get(/** @type {{ place: { recv: object } }} */ (o).place.recv) ?? []));
  if (o.k === "struct") for (const v of Object.values(/** @type {Record<string, object>} */ (o.fields))) out.push(...(fx.get(v) ?? []));
  for (const key of CHILD_KEYS) {
    const v = o[key];
    // Statements are never in `fx`, so an `if`'s branches add nothing here.
    if (Array.isArray(v)) { for (const x of v) if (x && typeof x === "object") out.push(...(fx.get(x) ?? [])); }
    else if (v && typeof v === "object") out.push(...(fx.get(v) ?? []));
  }
  return out;
}

/**
 * @param {Effect[]} effects
 * @returns {Effect[]}
 */
export function dedupe(effects) { return [...new Set(effects)]; }

/**
 * Collects every identifier name, and the names the lambda declares outside callbacks.
 * @param {unknown} node
 * @param {Set<string>} taken
 * @param {Set<string>} reserved
 * @param {boolean} top  True for the lambda itself, whose parameters are reserved.
 */
function scanNames(node, taken, reserved, top) {
  if (Array.isArray(node)) { for (const n of node) scanNames(n, taken, reserved, false); return; }
  if (!node || typeof node !== "object") return;
  const n = /** @type {Node & Record<string, unknown>} */ (node);
  if (n.type === "Identifier") taken.add(/** @type {string} */ (n.name));
  if (n.type === "VariableDeclarator" && n.id.type === "Identifier") reserved.add(n.id.name);
  if (top && n.type === "ArrowFunctionExpression") for (const p of n.params) if (p.type === "Identifier") reserved.add(p.name);
  for (const [k, v] of Object.entries(n)) if (k !== "loc" && k !== "range") scanNames(v, taken, reserved, false);
}
