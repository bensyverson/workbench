// @ts-nocheck: loads rewritten copies of the matcher, which TypeScript cannot follow.
// The matcher against a copy of itself that reuses no remembered match (shape-memo.js's invariant: a reused match
// equals the match made afresh), over generated Grammars and values, shared, knotted and deep, and over hand-written
// cases; at the kit's ceilings and at lowered ones, which small values reach. Then mutants, each alone and in pairs:
// each drops one thing of the memo or of the measure and must be seen. Languages: a document outline, a circuit
// netlist, an org chart. Env V3_SEEDS=<n> and V3_GRAMMARS=<n> size the generator (5 seeds of 300).
import { test } from "node:test";
import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { oneOf, listOf, recordOf, data, lambda, ref, enumOf } from "../tags.js";
import { cannotStop } from "../validate-shapes.js";
import * as real from "../shapes.js";
import { spelled, VALUE_CEILING } from "../spelled.js";

const here = dirname(fileURLToPath(import.meta.url));
const defineDir = join(here, "..");
const scratch = mkdtempSync(join(tmpdir(), "verify3-"));
const COPIED = ["shapes.js", "shape-memo.js", "spelled.js"];
let seq = 0;

/** Loads copies of the matcher's three files with `edits` ([file, from, to]) applied; every `from` must be there. */
async function loadWith(edits) {
  const n = seq++;
  const at = (f) => join(scratch, `${n}-${f.replace(/\.js$/, ".mjs")}`);
  const sources = Object.fromEntries(COPIED.map((f) => [f, readFileSync(join(defineDir, f), "utf8")]));
  for (const [file, from, to] of edits) {
    if (!sources[file].includes(from)) throw new Error(`edit target not found in ${file}: ${from}`);
    sources[file] = sources[file].replace(from, () => to);
  }
  for (const f of COPIED) {
    const src = sources[f]
      .replace(/from "\.\/([^"]+)"/g, (_, x) => `from "${pathToFileURL(COPIED.includes(x) ? at(x) : join(defineDir, x))}"`)
      .replace(/from "\.\.\/([^"]+)"/g, (_, x) => `from "${pathToFileURL(join(defineDir, "..", x))}"`);
    writeFileSync(at(f), src);
  }
  return import(pathToFileURL(at("shapes.js")).href);
}

const FIND = "let hit = matches.find((m) => Object.is(m.v, v) && stands(m, env, steps));";
const NO_REUSE = ["shapes.js", FIND, "let hit;"];
const LOW = [["shape-memo.js", "DEPTH_CEILING = 64;", "DEPTH_CEILING = 3;"], ["shape-memo.js", "NESTING_CEILING = 512;", "NESTING_CEILING = 12;"], ["spelled.js", "VALUE_CEILING = 100000;", "VALUE_CEILING = 60;"]];
const reference = await loadWith([NO_REUSE]);
const low = await loadWith(LOW);
const lowReference = await loadWith([...LOW, NO_REUSE]);

/** One whole match, as everything the matcher says of it. */
function run(m, shapes, root, v) {
  const o = m.found();
  let value, threw;
  try { value = m.matchShape(root, v, [0], o, undefined, m.envOf(shapes)); } catch (e) { threw = `${e?.constructor?.name}: ${e?.message}`; }
  return { threw, errors: o.errors, refs: o.refs, lambdas: o.lambdas.map((l) => ({ ...l, ast: undefined })), nodes: o.nodes, value, accepted: !threw && m.refusals(o).length === 0 };
}
const sameAnswer = (shapes, root, v, label, m = real, oracle = reference) => {
  const a = run(m, shapes, root, v);
  assert.deepEqual(a, run(oracle, shapes, root, v), label);
  return a;
};

// ---- the generator ------------------------------------------------------------------------------------------

let state = 0;
const rnd = () => { state = (state + 0x6d2b79f5) >>> 0; let t = state; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const int = (n) => Math.floor(rnd() * n);
const pick = (xs) => xs[int(xs.length)];
const chance = (p) => rnd() < p;

// A shape is made as a plan, so that a value can be made to its measure.
const KEYS = ["a", "b", "kids", "kid", "kind", "w"];
const leafPlan = () => pick([["prim", "number"], ["prim", "string"], ["prim", "boolean"], ["prim", "number[]"], ["num", { min: 0, max: 9 }], ["num", { above: 0, whole: true }], ["enum", ["x", "y"]], ["enum", ["x"]], ["ref"], ["lambda"]]);
/** `direct`: the names a shape may be with nothing in between. */
const plan = (names, depth, direct) => {
  const r = rnd();
  const named = () => (direct.length ? ["name", pick(direct)] : leafPlan());
  if (depth <= 0) return r < 0.6 ? named() : leafPlan();
  if (r < 0.22) return named();
  if (r < 0.4) return leafPlan();
  if (r < 0.62) { const keys = KEYS.filter(() => chance(0.4)); return ["object", (keys.length ? keys : ["kids"]).map((k) => [k, chance(0.7), plan(names, depth - 1, names)])]; }
  if (r < 0.76) return ["list", plan(names, depth - 1, names), chance(0.15) ? 1 : 0];
  if (r < 0.84) return ["record", plan(names, depth - 1, names)];
  return ["oneOf", Array.from({ length: 2 + int(2) }, () => plan(names, depth - 1, direct))];
};
const entryPlan = (names, i) => {
  const r = rnd();
  const later = names.slice(i + 1);
  if (r < 0.3 && later.length) { const alts = later.map((n) => ["name", n]).concat(chance(0.3) ? [plan(names, 1, [])] : []); return ["oneOf", alts.length > 1 ? alts : [...alts, plan(names, 1, [])]]; }
  if (r < 0.75) { const keys = KEYS.filter(() => chance(0.45)); return ["object", (keys.length ? keys : ["kids"]).map((k) => [k, chance(0.8), k === "kind" ? ["enum", [pick(["x", "y"])]] : plan(names, 2, names)])]; }
  return plan(names, 3, later);
};
const namesOf = (n) => Array.from({ length: n }, (_x, i) => `n${i}`);
const child = (to) => pick([["kids", true, ["list", ["name", to], 0]], ["kid", true, ["name", to]], ["kids", true, ["record", ["name", to]]]]);
const deepen = (plans, p) => { for (const n of Object.keys(plans)) if (chance(p)) plans[n] = ["depth", plans[n], 1 + int(3)]; return plans; };
const oneKey = (entries) => entries.filter(([k], i, all) => all.findIndex(([x]) => x === k) === i);

/** The families of Grammar, each aimed at one thing the memo must get right. */
const FAMILIES = {
  // anything: most of these values misfit somewhere
  mixed: () => { const names = namesOf(1 + int(4)); const plans = Object.fromEntries(names.map((n, i) => [n, entryPlan(names, i)])); for (const n of names) if (chance(0.25) && /"name"/.test(JSON.stringify(plans[n]))) plans[n] = ["depth", plans[n], 1 + int(4)]; return { plans, budget: () => 2 + int(5) }; },
  // a oneOf of names whose shapes share a key, so every branch reaches the nested value under other names
  branches: () => {
    const names = namesOf(3 + int(2));
    const plans = { n0: ["oneOf", names.slice(1).map((n) => ["name", n]).concat(chance(0.2) ? [["object", oneKey([["kind", true, ["enum", ["x"]]], child("n0")])]] : [])] };
    for (const n of names.slice(1)) plans[n] = ["object", oneKey([...(chance(0.7) ? [["kind", chance(0.5), ["enum", [pick(["x", "y"])]]]] : []), child(chance(0.85) ? "n0" : pick(names.slice(1))), ...(chance(0.3) ? [child("n0")] : []), ...(chance(0.3) ? [["w", true, pick([["prim", "number"], ["num", { min: 0, max: 9 }], ["ref"]])]] : [])])];
    return { plans: deepen(plans, 0.4), budget: () => 3 + int(4), narrow: true };
  },
  // a lambda where another branch takes text: the record's form is matched again, as another value at the same place
  lambdas: () => {
    const side = (first) => ["object", [["a", chance(0.2), first ? ["lambda"] : ["prim", "string"]], ["b", chance(0.2), first ? ["prim", "string"] : ["lambda"]], ...(chance(0.7) ? [child("n0")] : [])]];
    const named = chance(0.7);
    const plans = { n0: ["oneOf", [named ? ["name", "n1"] : side(true), named ? ["name", "n2"] : side(false), ...(chance(0.5) ? [["object", [child("n0")]]] : []), ...(chance(0.3) ? [["lambda"]] : [])]] };
    if (named) { plans.n1 = side(true); plans.n2 = side(false); }
    return { plans: deepen(plans, 0.2), budget: () => 2 + int(5), narrow: true };
  },
  // shapes that hold each other in a ring, each with its own depth
  ring: () => {
    const names = namesOf(2 + int(3));
    const plans = Object.fromEntries(names.map((n, i) => [n, ["object", [["kid", true, ["name", names[(i + 1) % names.length]]], ...(chance(0.5) ? [["kids", true, ["list", ["name", pick(names)], 0]]] : []), ...(chance(0.3) ? [["kind", true, ["enum", ["x"]]]] : [])]]]));
    return { plans: deepen(plans, 0.5), budget: () => 3 + int(6), narrow: true };
  },
  // names that may be each other with nothing in between, which defineGrammar refuses (D036)
  loops: () => {
    const names = namesOf(2 + int(2));
    const plans = Object.fromEntries(names.map((n) => [n, ["oneOf", [...names.filter((m) => m !== n && chance(0.6)).map((m) => ["name", m]), ["object", [["kid", true, ["name", pick(names)]]]], ["object", [["w", true, ["prim", "number"]]]]]]]));
    return { plans, budget: () => 1 + int(3), narrow: true };
  },
};
const realize = (p) => {
  switch (p[0]) {
    case "prim": return p[1];
    case "num": return data("number", p[1]);
    case "enum": return enumOf(p[1]);
    case "ref": return ref("thing");
    case "lambda": return lambda("k");
    case "name": return p[1];
    case "object": return Object.fromEntries(p[1].map(([key, optional, x]) => [optional ? `${key}?` : key, realize(x)]));
    case "list": return p[2] ? listOf(realize(p[1]), { min: p[2] }) : listOf(realize(p[1]));
    case "record": return recordOf(realize(p[1]));
    case "oneOf": return oneOf(...p[1].map(realize));
    case "depth": return data(realize(p[1]), { depth: p[2] });
  }
  throw new Error(`plan ${p[0]}`);
};

const JUNK = [5, -1, "x", "() => 1", null, undefined, true, [], {}, [1], { zz: 1 }, NaN, Infinity, { kind: "x" }, { kids: [] }, () => 1];
/** A value made to a plan, spoiled here and there, with an object already made put at another place now and then. */
const value = (plans, p, budget, made, narrow) => {
  if (chance(0.04)) return structuredClone(pick(JUNK.slice(0, -1)));
  if (made.length && chance(0.07)) return pick(made);
  if (budget < -6) return pick(JUNK);
  const sub = (x, b) => value(plans, x, b, made, narrow);
  switch (p[0]) {
    case "prim": return p[1] === "number" ? pick([0, 1, 3.5, 7]) : p[1] === "string" ? pick(["s", "thing1", "() => 1", () => 4]) : p[1] === "boolean" ? chance(0.5) : [1, 2];
    case "num": return pick([0, 1, 5, 9, 10, 2.5, -1]);
    case "enum": return chance(0.85) ? pick(p[1]) : pick(["x", "y", "z"]);
    case "ref": return pick(["thing1", "nothing"]);
    case "lambda": return pick([() => 1, "() => 2", () => 3, "plain"]);
    case "name": return sub(plans[p[1]], budget - 1);
    case "depth": return sub(p[1], budget);
    case "object": {
      const o = {};
      for (const [key, optional, x] of p[1]) if (!optional || chance(budget > 0 ? 0.75 : 0.15)) o[key] = sub(x, budget - 1);
      if (chance(0.03)) o.extra = 1;
      made.push(o);
      return o;
    }
    case "list": { const xs = Array.from({ length: budget > 0 ? (narrow ? 1 + (chance(0.25) ? 1 : 0) : int(3) + (chance(0.3) ? 1 : 0)) : int(2) }, () => sub(p[1], budget - 1)); made.push(xs); return xs; }
    case "record": { const o = {}; for (const key of ["p", "q"].slice(0, budget > 0 ? (narrow ? 1 : int(3)) : int(2))) o[key] = sub(p[1], budget - 1); made.push(o); return o; }
    case "oneOf": return sub(pick(p[1]), budget);
  }
  throw new Error(`plan ${p[0]}`);
};
/** Ties a knot now and then: an object put where another is, so the value holds itself or one object in two places. */
const knot = (made) => {
  const holders = made.filter((o) => Object.values(o).some((x) => x !== null && typeof x === "object"));
  if (!holders.length || !chance(0.2)) return;
  for (let n = 1 + int(2); n > 0; n--) {
    const to = pick(holders);
    const keys = Object.keys(to).filter((k) => to[k] !== null && typeof to[k] === "object");
    if (keys.length) to[pick(keys)] = pick(made);
  }
};

/** Every case of a seed: a Grammar's shapes, a root, a value, and whether defineGrammar takes the shapes. */
function* cases(seed, grammars, values) {
  state = seed >>> 0;
  const families = Object.keys(FAMILIES);
  for (let g = 0; g < grammars; g++) {
    const family = families[g % families.length];
    const { plans, budget, narrow } = FAMILIES[family]();
    const shapes = Object.fromEntries(Object.entries(plans).map(([n, p]) => [n, realize(p)]));
    const taken = cannotStop(shapes).problems.length === 0;
    for (let i = 0; i < values; i++) {
      const made = [];
      // at most 4 levels of a plan: the matcher with no reuse takes (branches)^depth
      const v = value(plans, plans.n0, Math.min(budget(), 4), made, narrow);
      knot(made);
      const root = chance(0.15) ? listOf("n0") : "n0";
      yield { shapes, root, v: typeof root === "string" ? v : [v, ...made.slice(-2), v], taken, label: `seed ${seed}, grammar ${g} (${family}), value ${i}` };
    }
  }
}

const SEEDS = Number(process.env.V3_SEEDS ?? 5);
const GRAMMARS = Number(process.env.V3_GRAMMARS ?? 300);

/** What kind of case an answer is of. */
const kind = (c, a) => (a.threw ? "thrown" : a.errors.some((e) => /it holds itself/.test(e.message)) ? "holdsItself" : a.errors.some((e) => /spells more than/.test(e.message)) ? "overBudget" : a.errors.some((e) => e.deep || /shapes down/.test(e.message)) ? "tooDeep" : a.accepted ? "fits" : "misfits");

for (const [what, m, oracle, ceiling] of [["the kit's ceilings", real, reference, VALUE_CEILING], ["ceilings of 3, 12 and 60 values", low, lowReference, 60]]) {
  test(`generated Grammars and values at ${what}: a reused match is the match made afresh, and the record's form is a tree no larger than the call's`, () => {
    const tally = {};
    for (let seed = 1; seed <= SEEDS; seed++) {
      for (const c of cases(seed, GRAMMARS, 30)) {
        const a = sameAnswer(c.shapes, c.root, c.v, c.label, m, oracle);
        const k = kind(c, a);
        tally[k] = (tally[k] ?? 0) + 1;
        if (a.threw) { assert.ok(!c.taken && /^TypeError: .*D036/.test(a.threw), `${c.label}: ${a.threw}`); continue; }
        if (k === "holdsItself" || k === "overBudget") continue;
        const before = spelled(c.v, [0], ceiling), after = spelled(a.value, [0], ceiling);
        assert.ok("count" in after && after.count <= before.count, `${c.label}: the record's form spells ${JSON.stringify(after)}, the value ${JSON.stringify(before)}`);
      }
    }
    console.log(`verify3 ${what}: ${JSON.stringify(tally)}`);
    for (const k of ["fits", "misfits", "holdsItself", "thrown"]) assert.ok(tally[k] > 0, `no case was ${k}`);
    if (ceiling === 60) for (const k of ["tooDeep", "overBudget"]) assert.ok(tally[k] > 0, `no case was ${k}`);
  });
}

test("generated cases reach each condition a remembered match is judged by, both ways", async () => {
  const conditions = {
    stepsPast: "if (steps + m.steps > NESTING_CEILING) return false;",
    stepSeen: "if (m.step !== undefined && m.step !== steps) return false;",
    depthPast: "if ((env.counts.get(name) ?? 0) + more > limitOf(env.shapes[name]).limit) return false;",
    countSeen: "if ((env.counts.get(name) ?? 0) !== count) return false;",
  };
  const counted = await loadWith([...LOW,
    ["shape-memo.js", conditions.stepsPast, "if (steps + m.steps > NESTING_CEILING) { globalThis.__v3.stepsPast++; return false; } globalThis.__v3.stepsFit++;"],
    ["shape-memo.js", conditions.stepSeen, "if (m.step !== undefined && m.step !== steps) { globalThis.__v3.stepElsewhere++; return false; } if (m.step !== undefined) globalThis.__v3.stepSame++;"],
    ["shape-memo.js", conditions.depthPast, "if ((env.counts.get(name) ?? 0) + more > limitOf(env.shapes[name]).limit) { globalThis.__v3.depthPast++; return false; } else globalThis.__v3.depthFit++;"],
    ["shape-memo.js", conditions.countSeen, "if ((env.counts.get(name) ?? 0) !== count) { globalThis.__v3.countOther++; return false; } else globalThis.__v3.countSame++;"],
  ]);
  const reached = globalThis.__v3 = { stepsPast: 0, stepsFit: 0, stepElsewhere: 0, stepSame: 0, depthPast: 0, depthFit: 0, countOther: 0, countSame: 0 };
  for (let seed = 1; seed <= SEEDS; seed++) for (const c of cases(seed, GRAMMARS, 30)) run(counted, c.shapes, c.root, c.v);
  console.log(`verify3 reached: ${JSON.stringify(reached)}`);
  for (const [k, n] of Object.entries(reached)) assert.ok(n > 0, `${k} was never reached`);
});

// ---- mutants ------------------------------------------------------------------------------------------------

const MUTANTS = {
  "a match that passed the nesting ceiling is reused where it would not pass": ["shape-memo.js", "if (steps + m.steps > NESTING_CEILING) return false;", ""],
  "a refusal at the nesting ceiling is reused another number of shapes down": ["shape-memo.js", "if (m.step !== undefined && m.step !== steps) return false;", ""],
  "a match that passed its depth is reused where it would not pass": ["shape-memo.js", "if ((env.counts.get(name) ?? 0) + more > limitOf(env.shapes[name]).limit) return false;", ""],
  "a refusal that spelled a depth out is reused under another count": ["shape-memo.js", "if ((env.counts.get(name) ?? 0) !== count) return false;", ""],
  "a reused match does not hand on the depths it passed": ["shape-memo.js", "asked.most.set(name, Math.max(asked.most.get(name) ?? 0, (env.counts.get(name) ?? 0) + more));", ";"],
  "a reused match does not hand on the shapes down it passed": ["shape-memo.js", "asked.steps = Math.max(asked.steps, steps + m.steps);", ""],
  "a reused match does not hand on the names it refused": ["shape-memo.js", "for (const name of m.exact.keys()) asked.refused.add(name);", ""],
  "a reused match does not hand on that it was refused far down": ["shape-memo.js", "if (m.step !== undefined) asked.refusedSteps = true;", ""],
  "what a shape with no name asked of the nesting ceiling is not kept": ["shapes.js", "if (env.asked) askSteps(env.asked, steps);", ""],
  "the memo does not tell two values at one place apart": ["shapes.js", "Object.is(m.v, v) && stands", "stands"],
  "the measure's count ceiling is not asked": ["shapes.js", "if (m.count > VALUE_CEILING) return", "if (false) return"],
  "the measure counts an object used twice once": ["spelled.js", "if (known !== undefined) top.sum += known;", "if (known !== undefined) top.sum += 0;"],
};

/** Written by hand for what the generator seldom reaches: one object where it is too deep and where it is not. */
function* byHand() {
  const leaf = { tag: "x" };
  const shapes = { n: data({ "k?": "n", "list?": listOf("n"), "tag?": "string" }, { depth: 3 }) };
  const deepUse = () => ({ k: { k: { k: leaf } } });
  for (const v of [[deepUse(), leaf], [leaf, deepUse()], [leaf, { k: leaf }, { k: { k: leaf } }, leaf]]) yield { shapes, root: listOf("n"), v };
  // what a match two names down asked is handed up through the name between: an org chart in which one branch's match
  // of the box is met again under the other branch
  const boxes = { lead: data({ kind: enumOf(["lead"]), "box?": "box" }, { depth: 1 }), team: { kind: enumOf(["team"]), "box?": "box" }, box: { "inner?": "mid" }, mid: { "who?": "lead" } };
  const holding = (k) => ({ kind: k, box: { inner: { who: { kind: "lead" } } } });
  yield { shapes: boxes, root: oneOf("team", "lead"), v: holding("lead") };
  yield { shapes: boxes, root: oneOf("lead", "team"), v: holding("team") };
  // a record's form is matched at the place of the call's form
  const steer = { pair: oneOf({ f: "fn", g: "txt" }, { f: "txt", g: "fn" }), fn: { run: lambda("k") }, txt: { run: "string" } };
  yield { shapes: steer, root: "pair", v: { f: { run: "() => 1" }, g: { run: () => 2 } } };
}

/** The first case a mutant of the matcher answers otherwise than the reference, with the lowered ceilings; or null. */
function seen(mutant) {
  const differs = (c) => !isDeepStrictEqual(run(mutant, c.shapes, c.root, c.v), run(lowReference, c.shapes, c.root, c.v));
  for (const c of byHand()) if (differs(c)) return "a case written by hand";
  for (let seed = 1; seed <= SEEDS; seed++) for (const c of cases(seed, GRAMMARS, 30)) if (differs(c)) return c.label;
  return null;
}

test("each mutant is seen alone", async () => {
  // the control: with no mutant nothing differs, the cases written by hand among them
  assert.equal(seen(await loadWith(LOW)), null);
  const missed = [];
  for (const [what, edit] of Object.entries(MUTANTS)) if (!seen(await loadWith([...LOW, edit]))) missed.push(what);
  assert.deepEqual(missed, []);
});

test("no two mutants hide each other", async () => {
  const all = Object.entries(MUTANTS), missed = [];
  for (let i = 0; i < all.length; i++) for (let j = i + 1; j < all.length; j++) if (!seen(await loadWith([...LOW, all[i][1], all[j][1]]))) missed.push([all[i][0], all[j][0]]);
  assert.deepEqual(missed, []);
});

// ---- hand-written adversarial cases -------------------------------------------------------------------------

const deep = (n, leaf, key = "body") => { let v = leaf; for (let i = 0; i < n; i++) v = { [key]: [v] }; return v; };
const OUTLINE = { block: oneOf("section", "aside", "figure"), section: { "title?": "string", "body?": listOf("block") }, aside: { "note?": "string", "body?": listOf("block") }, figure: { "src?": "string", "body?": listOf("block") } };
const NETLIST = {
  net: oneOf("gate", "module", "pin"),
  pin: "string",
  gate: { op: "string", "in?": listOf("net") },
  module: { "name?": "string", "parts?": recordOf("net"), "in?": listOf("net") },
};
const ORG = { person: { name: "string", "reports?": listOf("person"), "dotted?": recordOf("person") }, dept: data({ "head?": "person", "sub?": listOf("dept") }, { depth: 3 }) };

test("the same object too deep (refused), then shallow enough (accepted), and the reverse order", () => {
  const shapes = { n: data({ "k?": "n", "list?": listOf("n"), "tag?": "string" }, { depth: 3 }) };
  const leaf = { tag: "x" };
  const tooDeep = { k: { k: { k: leaf } } };
  for (const [v, at] of [[[tooDeep, leaf], 0], [[leaf, tooDeep], 1]]) {
    const r = sameAnswer(shapes, listOf("n"), v, `at ${at}`);
    assert.equal(r.errors.length, 1);
    assert.deepEqual(r.errors[0].path, [0, at, "k", "k", "k"]);
  }
  assert.equal(sameAnswer(shapes, "n", { k: leaf, list: [leaf, { k: leaf }] }, "shallow").accepted, true);
});

test("a depth bound is counted from the root, not from where the shared object was first matched", () => {
  const shapes = { n: data({ "k?": "n", "z?": "string" }, { depth: 4 }), top: { "xs?": listOf("n") } };
  const leaf = { z: "deep" };
  const chain = (n) => { let v = leaf; for (let i = 0; i < n; i++) v = { k: v }; return v; };
  for (const a of [2, 3, 4, 5]) for (const b of [0, 1, 3, 4, 6]) {
    sameAnswer(shapes, "top", { xs: [chain(a), chain(b)] }, `${a} ${b}`);
    sameAnswer(shapes, "top", { xs: [chain(b), chain(a), chain(b)] }, `${b} ${a}`);
  }
  assert.equal(run(real, shapes, "top", { xs: [chain(3), chain(4)] }).accepted, false);
  assert.equal(run(real, shapes, "top", { xs: [chain(3), chain(3)] }).accepted, true);
});

test("objects shared inside objects that are themselves shared, and branch order", () => {
  const leaf = { name: "L" };
  const mid = { name: "M", reports: [leaf, leaf] };
  const top = { name: "T", reports: [mid, mid], dotted: { a: mid, b: leaf } };
  sameAnswer(ORG, "person", { name: "R", reports: [top, top, mid, leaf] }, "org chart, shared at three heights");
  assert.equal(sameAnswer(ORG, "dept", { head: top, sub: [{ head: mid, sub: [{ head: leaf, sub: [{ head: leaf, sub: [{ head: mid }] }] }] }] }, "dept").accepted, false);
  const shared = { op: "not", in: ["a"] };
  const inner = { op: "and", in: [shared, shared] };
  sameAnswer(NETLIST, "net", { name: "m", parts: { p: inner, q: shared, r: { in: [inner] } }, in: [shared, inner] }, "netlist module");
  const block = { title: "t" };
  const good = deep(6, { body: [block, { body: [block] }, block] }), bad = deep(6, { body: [block, { body: [block, 7] }, block] });
  for (const order of [["section", "aside", "figure"], ["figure", "aside", "section"], ["aside", "figure", "section"]]) {
    const shapes = { ...OUTLINE, block: oneOf(...order) };
    assert.equal(sameAnswer(shapes, "block", good, order.join()).accepted, true);
    assert.equal(sameAnswer(shapes, "block", bad, order.join()).accepted, false);
  }
});

test("lambdas and refs found are the same with a shared object", () => {
  const shapes = { n: oneOf("leafy", "branchy"), leafy: { "fn?": lambda("expr"), "tag?": "string" }, branchy: { "kids?": listOf("n"), "fn?": lambda("expr") } };
  const f = () => 1;
  const leaf = { fn: "(x) => x + 1", tag: "t" };
  const a = sameAnswer(shapes, "n", { kids: [leaf, { kids: [leaf, { fn: f }], fn: "(x) => x" }, leaf], fn: f }, "lambdas");
  assert.ok(a.lambdas.length >= 5);
});

test("the ceilings are counted along the path: 64 of one name and 512 shapes in all, with a shared tail", () => {
  const tail = { z: "end" };
  const chain = (len) => { let v = tail; for (let i = 0; i < len; i++) v = { k: v }; return v; };
  const shapes = { n: { "k?": "n", "z?": "string" } };
  for (const a of [62, 63, 64, 65]) for (const b of [1, 63, 64, 65]) {
    const r = sameAnswer(shapes, listOf("n"), [chain(a), chain(b), chain(a)], `${a}/${b}`);
    assert.equal(r.accepted, a <= 63 && b <= 63, `${a}/${b}`);
  }
  // eight names in a ring reach 512 shapes before any of them is 64 deep: a level is a name and its object
  const wide = Object.fromEntries(Array.from({ length: 8 }, (_, i) => [`m${i}`, { "k?": `m${(i + 1) % 8}`, "z?": "string" }]));
  for (const len of [253, 254, 255, 256, 300]) sameAnswer(wide, listOf("m0"), [chain(len), chain(len - 1), chain(len)], `ring ${len}`);
});

test("odd values, shared and not, give one answer and no throw", () => {
  const sym = Symbol("s");
  const odd = [null, undefined, 0, NaN, Infinity, "", () => 1, sym, [], {}, [[]], new Map(), new Date(0), Object.create(null), [null], { body: null }, { body: [null, undefined, sym] }, { body: { 0: {} } }, { get body() { return [{}]; } }];
  const shared = {};
  odd.push({ body: [shared, shared, { body: [shared] }] });
  for (const v of odd) {
    for (const [shapes, root] of [[OUTLINE, "block"], [OUTLINE, listOf("block")], [NETLIST, "net"], [ORG, "dept"], [ORG, recordOf("person")]]) {
      assert.equal(sameAnswer(shapes, root, v, "odd").threw, undefined);
    }
  }
});

test("a small value with one shared object under names that are each other ends: a TypeError naming D036", () => {
  // a net is a pin, another net, or a bus of parts; a part names a net by an alias (it did not end: 3 million matches)
  const shapes = { net: oneOf("net", "wire", recordOf("part"), "string"), wire: "net", part: { "a?": "wire", "b?": "part", "n?": "number" } };
  const pins = { a: 1, b: 1 };
  assert.match(run(real, shapes, "part", { a: pins, b: pins }).threw, /^TypeError: .*D036/);
});
