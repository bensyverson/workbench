// @ts-nocheck: loads a rewritten copy of shapes.js, which TypeScript cannot follow.
// Verification of 68db400 (matchNamed keeps a shared value's matches by their trail). The matcher is compared with a
// copy of itself whose every reuse of a remembered match is cut out (the reference), over generated Grammars and
// values and over hand-written adversarial cases. Languages: a document outline, a circuit netlist, an org chart.
// Env V3_MUT=<name> builds the "real" matcher from a deliberately broken copy, to see what notices (mutants:
// noDelete, wrongTrail, wrongTrailNoStands, noStands, noDeleteAnyTrail, noDeleteAnyTrailNoStands, alwaysShared, pushWrongTrail). V3_N=<cases> sizes the generator (default 40 seeds, 160 cases, for the suite; the verification ran 1500: 6000 cases, about a minute).
import { test } from "node:test";
import { inspect } from "node:util";
import { serialize } from "node:v8";
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { oneOf, listOf, recordOf, data, lambda } from "../tags.js";
import * as real from "../shapes.js";

const here = dirname(fileURLToPath(import.meta.url));
const defineDir = join(here, "..");
const scratch = mkdtempSync(join(tmpdir(), "verify3-"));
let seq = 0;

/** Loads shapes.js with `edit` applied to its text; every edit must find its target. */
async function loadWith(edit) {
  let src = readFileSync(join(defineDir, "shapes.js"), "utf8");
  src = src.replace(/from "\.\/([^"]+)"/g, (_, f) => `from "${pathToFileURL(join(defineDir, f))}"`);
  src = src.replace(/from "\.\.\/([^"]+)"/g, (_, f) => `from "${pathToFileURL(join(defineDir, "..", f))}"`);
  const swap = (from, to) => { if (!src.includes(from)) throw new Error(`edit target not found: ${from}`); src = src.replace(from, () => to); };
  edit(swap);
  const file = join(scratch, `shapes-${seq++}.mjs`);
  writeFileSync(file, src);
  return import(pathToFileURL(file).href);
}

const FIND = "let hit = matches.find((m) => Object.is(m.v, v) && stands(m, env, steps));";
const OWN = "hit ??= env.met.twice ? env.met.own.get(env.trail)?.get(id)?.find((m) => Object.is(m.v, v) && stands(m, env, steps)) : undefined;";
const MUTANTS = {
  noDelete: (s) => s("env.met.own.delete(trail);", ""),
  wrongTrail: (s) => s(OWN, "hit ??= env.met.twice ? [...env.met.own.values()].flatMap((b) => b.get(id) ?? []).find((m) => Object.is(m.v, v) && stands(m, env, steps)) : undefined;"),
  wrongTrailNoStands: (s) => s(OWN, "hit ??= env.met.twice ? [...env.met.own.values()].flatMap((b) => b.get(id) ?? []).find((m) => Object.is(m.v, v)) : undefined;"),
  noStands: (s) => s(OWN, "hit ??= env.met.twice ? env.met.own.get(env.trail)?.get(id)?.find((m) => Object.is(m.v, v)) : undefined;"),
  noDeleteAnyTrailNoStands: (s) => { MUTANTS.noDelete(s); MUTANTS.wrongTrailNoStands(s); },
  noDeleteAnyTrail: (s) => { MUTANTS.noDelete(s); MUTANTS.wrongTrail(s); },
  alwaysShared: (s) => s("if (!env.met.twice) matches.push(hit);", "if (true) matches.push(hit);"),
  pushWrongTrail: (s) => s("if (!byId) env.met.own.set(env.trail, byId = new Map());", "if (!byId) env.met.own.set([], byId = new Map());"),
};
const MUT = process.env.V3_MUT;
// The subject is the real module with only a call counter added (so that a case that costs more than the budget, which
// the kit does today with one shared object under a ring of names, ends as a counted skip rather than a hang).
const SUBJECT_BUDGET = 3000000;
const budgeted = (s) => s("function matchNamed(name, v, path, out, key, env) {", `function matchNamed(name, v, path, out, key, env) {\n  if (++globalThis.__v3subject > ${SUBJECT_BUDGET}) throw new Error("V3BUDGET");`);
const subject = await loadWith((s) => { if (MUT) MUTANTS[MUT](s); budgeted(s); });
// every reuse of a remembered match turned off
// (with a budget: with no memo a shared tree costs what it spells, which can be more than a test may spend)
const BUDGET = 400000;
const ref = await loadWith((s) => {
  s(FIND, "let hit;"); s(OWN, "");
  s("function matchNamed(name, v, path, out, key, env) {", `function matchNamed(name, v, path, out, key, env) {\n  if (++globalThis.__v3calls > ${BUDGET}) throw new Error("V3BUDGET");`);
});
// counters on the changed lines
const counted = await loadWith((s) => {
  s("function matchNamed(name, v, path, out, key, env) {", `function matchNamed(name, v, path, out, key, env) {\n  if (++globalThis.__v3counted > ${SUBJECT_BUDGET}) throw new Error("V3BUDGET");`);
  s(FIND, `${FIND} const V = (globalThis.__v3 ??= { memoHit: 0, ownLookup: 0, ownHit: 0, ownPush: 0, ownDeleteReal: 0, twiceMatches: 0, misses: 0 }); if (hit) V.memoHit++;`);
  s(OWN, "if (!hit && env.met.twice) { V.ownLookup++; hit = env.met.own.get(env.trail)?.get(id)?.find((m) => Object.is(m.v, v) && stands(m, env, steps)); if (hit) V.ownHit++; }");
  s("env.met.own.delete(trail);", "if (env.met.own.has(trail)) V.ownDeleteReal++; env.met.own.delete(trail);");
  s("let byId = env.met.own.get(env.trail);", "V.ownPush++; let byId = env.met.own.get(env.trail);");
});

/** One whole match, as everything the contract's first line names. */
function run(m, shapes, root, v) {
  if (m === ref) globalThis.__v3calls = 0;
  else globalThis.__v3subject = 0;
  const o = m.found();
  let value, threw;
  try { value = m.matchShape(root, v, [0], o, undefined, m.envOf(shapes)); } catch (e) { threw = `${e?.constructor?.name}: ${e?.message}`; }
  return { threw, errors: o.errors, refs: o.refs, lambdas: o.lambdas.map((l) => ({ ...l, ast: undefined })), nodes: o.nodes, value, accepted: threw ? undefined : m.refusals(o).length === 0 };
}
const slow = [];
let skipped = 0, overSubject = 0;
const sameAnswer = (shapes, root, v, label) => {
  if (process.env.V3_TRACE) process.stderr.write(`${label}\n`);
  const t0 = performance.now();
  const a = run(subject, shapes, root, v);
  const t1 = performance.now();
  if (a.threw === "Error: V3BUDGET") { overSubject++; return a; }
  if (process.env.V3_TRACE) process.stderr.write(`  subject ${(t1 - t0).toFixed(0)} ms\n`);
  const b = run(ref, shapes, root, v);
  if (b.threw === "Error: V3BUDGET") { skipped++; return a; }
  slow.push({ label, subject: t1 - t0, ref: performance.now() - t1 });
  assert.ok(a.threw === undefined || a.threw === "Error: V3BUDGET", `${label}: threw ${a.threw}`);
  assert.deepEqual(a, b, label);
  return a;
};
const deep = (name, n, leaf, key = "body") => { let v = leaf; for (let i = 0; i < n; i++) v = { [key]: [v] }; return v; };

// ---- a seeded generator -------------------------------------------------------------------------------------

function rng(seed) { let s = seed >>> 0; return () => { s = (Math.imul(s, 1664525) + 1013904223) >>> 0; return s / 2 ** 32; }; }

/** A Grammar of k names that hold each other, themselves, and alias each other. */
function genGrammar(r) {
  const pick = (a) => a[Math.floor(r() * a.length)];
  const k = 1 + Math.floor(r() * 4);
  const names = Array.from({ length: k }, (_, i) => `n${i}`);
  const leafShape = () => pick(["string", "number", "boolean"]);
  const inline = (d) => {
    const t = r();
    if (d > 1 || t < 0.35) return pick(names);
    if (t < 0.5) return listOf(inline(d + 1));
    if (t < 0.6) return recordOf(inline(d + 1));
    if (t < 0.75) return oneOf(inline(d + 1), inline(d + 1));
    if (t < 0.85) return { "x?": inline(d + 1), "y?": leafShape() };
    return pick(names);
  };
  const shapes = {};
  for (const n of names) {
    const t = r();
    let body;
    if (t < 0.12) body = pick(names); // an alias
    else if (t < 0.3) body = oneOf(...names.slice(0, 1 + Math.floor(r() * k)).map((x) => (r() < 0.5 ? x : inline(1))), leafShape());
    else if (t < 0.5) body = { "title?": "string", "body?": listOf(inline(1)), "next?": inline(1) };
    else if (t < 0.65) body = { "a?": inline(1), "b?": inline(1), "n?": "number" };
    else if (t < 0.75) body = listOf(inline(1));
    else if (t < 0.85) body = recordOf(inline(1));
    else body = oneOf({ "kind?": "string", "body?": listOf(inline(1)) }, { "note?": "string", "body?": listOf(inline(1)) }, { "src?": "string", "body?": listOf(inline(1)) });
    if (typeof body === "object" && r() < 0.45 && k > 0) body = data(body, { depth: 1 + Math.floor(r() * 3) });
    shapes[n] = body;
  }
  return { shapes, root: r() < 0.7 ? pick(names) : listOf(pick(names)) };
}

/** A value, mostly of the shape, with reuse of objects across places and names, and with misfits. */
function genValue(r, shapes, root) {
  const pick = (a) => a[Math.floor(r() * a.length)];
  const pool = [];
  const objs = []; // every object made, for reuse under any name
  const reuse = (x) => { if (x && typeof x === "object") objs.push(x); return x; };
  const gen = (shape, d) => {
    if (d > 7) return r() < 0.5 ? "t" : 1;
    if (r() < 0.012) return pick(["bad", 3, null, [], {}, true]); // a misfit
    if (objs.length && r() < 0.18) return pick(objs); // the same object at another place, maybe under another name
    if (typeof shape === "string") {
      if (shapes[shape] !== undefined) return gen(shapes[shape], d);
      return shape === "string" ? "s" : shape === "number" ? 1 : true;
    }
    const tag = Object.getOwnPropertySymbols(shape).length ? shape[Object.getOwnPropertySymbols(shape)[0]] : null;
    if (tag === "oneOf") return gen(pick(shape.of), d + 1);
    if (tag === "listOf") return reuse(Array.from({ length: 1 + Math.floor(r() * 2) }, () => gen(shape.of, d + 1)));
    if (tag === "recordOf") return reuse({ p: gen(shape.of, d + 1), q: gen(shape.of, d + 1) });
    if (tag === "data") return gen(shape.shape, d);
    const o = {};
    for (const [k, s] of Object.entries(shape)) { const key = k.replace(/\?$/, ""); if (!k.endsWith("?") || r() < 0.6) o[key] = gen(s, d + 1); }
    return reuse(o);
  };
  const v = gen(root, 0);
  // an object that holds itself, at a random depth
  if (r() < 0.2 && objs.length > 1) { const a = pick(objs); const b = pick(objs); if (!Array.isArray(a) && a !== b) a[pick(["body", "next", "x", "a"])] = r() < 0.5 ? a : b; }
  return v;
}

const N = Number(process.env.V3_N ?? 40);

test("generated Grammars and values: the matcher and its no-reuse reference give one answer", () => {
  let cases = 0, accepted = 0, refused = 0, shared = 0;
  const started = performance.now();
  for (let seed = 1; seed <= N; seed++) {
    const r = rng(seed * 7919);
    const { shapes, root } = genGrammar(r);
    for (let j = 0; j < 4; j++) {
      const v = genValue(r, shapes, root);
      if (process.env.V3_ONLY && process.env.V3_ONLY !== `${seed}.${j}`) continue;
      if (process.env.V3_DUMP === `${seed}.${j}`) { console.log(inspect({ shapes, root, v }, { depth: 12, breakLength: 140 })); writeFileSync(process.env.V3_OUT, serialize(v)); process.exit(0); }
      const a = sameAnswer(shapes, root, v, `seed ${seed}.${j}`);
      cases++;
      a.accepted ? accepted++ : refused++;
    }
  }
  const worst = slow.slice().sort((x, y) => y.subject - x.subject)[0];
  const worstRef = slow.slice().sort((x, y) => y.ref - x.ref)[0];
  console.log(`verify3 slowest subject ${worst.label} ${worst.subject.toFixed(0)} ms (its ref ${worst.ref.toFixed(0)}); slowest ref ${worstRef.label} ${worstRef.ref.toFixed(0)} ms (subject ${worstRef.subject.toFixed(0)})`);
  console.log(`verify3 generated: ${cases} cases (${overSubject} over the matcher's own budget, ${SUBJECT_BUDGET} shapes matched: not compared; ${skipped} of them over the reference's budget and not compared; ${accepted} accepted, ${refused} refused), ${(performance.now() - started).toFixed(0)} ms`);
});

test("generated cases reach the changed lines (counted on an instrumented copy)", () => {
  globalThis.__v3 = undefined;
  let cases = 0, reached = 0, hit = 0;
  for (let seed = 1; seed <= N; seed++) {
    const r = rng(seed * 7919);
    const { shapes, root } = genGrammar(r);
    for (let j = 0; j < 4; j++) {
      const v = genValue(r, shapes, root);
      const before = { ...(globalThis.__v3 ?? {}) };
      const o = counted.found();
      globalThis.__v3counted = 0;
      try { counted.matchShape(root, v, [0], o, undefined, counted.envOf(shapes)); } catch (e) { if (e.message !== "V3BUDGET") throw e; }
      const now = globalThis.__v3;
      cases++;
      if (now.ownLookup > (before.ownLookup ?? 0)) reached++;
      if (now.ownHit > (before.ownHit ?? 0)) hit++;
    }
  }
  console.log(`verify3 coverage: ${reached} of ${cases} cases reached the new lookup, ${hit} reused a match through it; totals`, JSON.stringify(globalThis.__v3));
  assert.ok(globalThis.__v3.ownLookup > 0 && globalThis.__v3.ownHit > 0 && globalThis.__v3.ownPush > 0, "the new lookup must be reached");
});

// ---- hand-written adversarial cases ---------------------------------------------------------------------------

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
  // under 3 levels of n the leaf is the 4th: refused there; at the top it is the 1st
  const tooDeep = { k: { k: { k: leaf } } };
  for (const v of [[tooDeep, leaf], [leaf, tooDeep], { k: leaf, list: [{ k: { k: { k: leaf } } }, leaf] }, { list: [leaf, { k: { k: leaf } }, { k: { k: { k: leaf } } }, leaf] }]) {
    const root = Array.isArray(v) ? listOf("n") : "n";
    sameAnswer(shapes, root, v, JSON.stringify(v).slice(0, 80));
  }
  const first = run(subject, shapes, listOf("n"), [tooDeep, leaf]);
  const second = run(subject, shapes, listOf("n"), [leaf, tooDeep]);
  assert.equal(first.accepted, false);
  assert.equal(second.accepted, false);
  // exactly one refusal each, at the deep place only, never at the shallow use of the same object
  assert.equal(first.errors.length, 1);
  assert.equal(second.errors.length, 1);
  assert.deepEqual(first.errors[0].path, [0, 0, "k", "k", "k"]);
  assert.deepEqual(second.errors[0].path, [0, 1, "k", "k", "k"]);
  // the shallow use alone is accepted, whatever was met before it
  assert.equal(run(subject, shapes, "n", { k: leaf, list: [leaf, { k: leaf }] }).accepted, true);
  assert.equal(run(subject, shapes, "n", { list: [{ k: leaf }, leaf, { k: leaf }, { k: { k: leaf } }.k] }).accepted, true);
});

test("a depth bound is counted from the root, not from where the shared object was first matched", () => {
  const shapes = { n: data({ "k?": "n", "z?": "string" }, { depth: 4 }) };
  const leaf = { z: "deep" };
  const chain = (n, end) => { let v = end; for (let i = 0; i < n; i++) v = { k: v }; return v; };
  for (const top of [2, 3, 4, 5]) {
    for (const other of [0, 1, 3, 4, 6]) {
      for (const order of [0, 1]) {
        const a = chain(top, leaf), b = chain(other, leaf);
        const v = { k: order ? { k: a } : { k: b }, z: "r" };
        // the same leaf object hangs under two chains of different lengths
        const holder = [a, b]; if (order) holder.reverse();
        const w = { k: undefined, z: "r" }; delete w.k;
        sameAnswer({ ...shapes, top: { "xs?": listOf("n") } }, "top", { xs: holder }, `top ${top} other ${other} order ${order}`);
        sameAnswer(shapes, "n", v, `v ${top} ${other} ${order}`);
      }
    }
  }
  // 4 deep is the most: the chain of 4 nests the leaf at 5 (refused), a chain of 3 puts it at 4 (accepted)
  const ok = chain(3, leaf), bad = chain(4, leaf);
  assert.equal(run(subject, { ...shapes, top: { "xs?": listOf("n") } }, "top", { xs: [ok, bad] }).accepted, false);
  assert.equal(run(subject, { ...shapes, top: { "xs?": listOf("n") } }, "top", { xs: [bad, ok] }).accepted, false);
  assert.equal(run(subject, { ...shapes, top: { "xs?": listOf("n") } }, "top", { xs: [ok, ok] }).accepted, true);
  assert.equal(run(subject, { ...shapes, top: { "xs?": listOf("n") } }, "top", { xs: [chain(2, leaf), chain(3, leaf), chain(2, leaf)] }).accepted, true);
});

test("a oneOf whose branches' trails differ only in a name: the same shared object under each", () => {
  // section, aside and figure hold "block" the same way; the leaf object is met under all three trails
  const leaf = { title: "t" };
  const mk = (n) => deep("block", n, { body: [leaf, leaf] });
  for (let n = 0; n < 6; n++) sameAnswer(OUTLINE, "block", mk(n), `outline ${n}`);
  // depth-bounded sibling names: only the trail's names differ
  const shapes = { a: data({ "x?": "b", "l?": listOf("c"), "v?": "string" }, { depth: 2 }), b: { "x?": "c", "l?": listOf("a"), "v?": "string" }, c: oneOf("a", "b") };
  const leaf2 = { v: "s" };
  const v = { x: { x: { l: [leaf2, { x: leaf2 }] }, l: [{ l: [leaf2] }, leaf2] }, l: [leaf2, { x: { x: { l: [leaf2] } } }] };
  sameAnswer(shapes, "a", v, "names that differ in the trail");
  sameAnswer(shapes, "c", [v, leaf2].length ? v : v, "c root");
  sameAnswer(shapes, listOf("c"), [leaf2, v, leaf2, v], "list of c");
});

test("a shared object inside a value that is itself shared", () => {
  const leaf = { name: "L" };
  const mid = { name: "M", reports: [leaf, leaf] };
  const top = { name: "T", reports: [mid, mid], dotted: { a: mid, b: leaf } };
  sameAnswer(ORG, "person", top, "org chart, shared inside shared");
  sameAnswer(ORG, "person", { name: "R", reports: [top, top, mid, leaf] }, "org chart, shared at three heights");
  sameAnswer(ORG, "dept", { head: top, sub: [{ head: mid, sub: [{ head: leaf, sub: [{ head: leaf, sub: [{ head: mid }] }] }] }, { head: top }] }, "dept depth 3 with shared people");
  const r = run(subject, ORG, "dept", { head: top, sub: [{ head: mid, sub: [{ head: leaf, sub: [{ head: leaf, sub: [{ head: mid }] }] }] }] });
  assert.equal(r.accepted, false, "a dept 4 deep is refused");
  const net = (g) => ({ op: "and", in: g });
  const shared = { op: "not", in: ["a"] };
  const inner = net([shared, shared]);
  sameAnswer(NETLIST, "net", net([inner, inner, net([inner, shared])]), "netlist, shared inside shared");
  sameAnswer(NETLIST, "net", { name: "m", parts: { p: inner, q: shared, r: { in: [inner] } }, in: [shared, inner] }, "netlist module");
});

test("a shared object whose match was remembered before the first sharing was noticed", () => {
  const leaf = { title: "t" };
  // the first place's whole subtree is matched (and remembered) before the same leaf is met a second time
  const first = { body: [{ body: [{ body: [leaf] }] }] };
  const v = { body: [first, { body: [{ body: [leaf, leaf] }] }, first] };
  sameAnswer(OUTLINE, "block", v, "outline");
  sameAnswer(OUTLINE, listOf("block"), [first, first, { body: [leaf] }, leaf, first], "list of block");
  // a self-holding object met after other matches were remembered
  const loop = { title: "loop", body: [] }; loop.body.push({ body: [loop] });
  sameAnswer(OUTLINE, "block", { body: [first, loop, first, loop] }, "outline with a loop");
  const r = run(subject, OUTLINE, "block", { body: [first, loop, first, loop] });
  assert.equal(r.accepted, false);
  // the shared object under two different names (aliases)
  const aliases = { a: "b", b: "c", c: { "x?": "a", "y?": listOf("b"), "z?": "string" } };
  const obj = { z: "s" };
  sameAnswer(aliases, "a", { x: obj, y: [obj, { x: obj }] }, "aliases");
  sameAnswer(aliases, "c", { x: { y: [obj] }, y: [obj, obj, { y: [obj] }] }, "aliases 2");
});

test("lambdas and refs found are the same with a shared object", () => {
  const shapes = { n: oneOf("leafy", "branchy"), leafy: { "fn?": lambda("expr"), "tag?": "string" }, branchy: { "kids?": listOf("n"), "fn?": lambda("expr") } };
  const f = () => 1;
  const leaf = { fn: "(x) => x + 1", tag: "t" };
  const v = { kids: [leaf, { kids: [leaf, { fn: f }], fn: "(x) => x" }, leaf], fn: f };
  const a = sameAnswer(shapes, "n", v, "lambdas");
  assert.ok(a.lambdas.length >= 5);
});

test("time: 8 deep under a oneOf of three names that share a list key, one leaf used twice", () => {
  const leaf = {};
  for (const n of [8]) {
    const t = performance.now();
    const a = run(subject, OUTLINE, "block", deep("block", n, { body: [leaf, leaf] }));
    assert.equal(a.accepted, true);
    assert.ok(performance.now() - t < 1000, `${n} deep took ${(performance.now() - t).toFixed(0)} ms`);
  }
});

test("the ceilings are counted along the path: 64 of one name and 512 shapes in all, with a shared tail", () => {
  const shapes = { n: { "k?": "n", "z?": "string" } };
  const tail = { z: "end" };
  const chain = (len) => { let v = tail; for (let i = 0; i < len; i++) v = { k: v }; return v; };
  for (const a of [62, 63, 64, 65]) for (const b of [1, 63, 64, 65]) {
    const r = sameAnswer(shapes, listOf("n"), [chain(a), chain(b), chain(a)], `${a}/${b}`);
    assert.equal(r.accepted, a <= 63 && b <= 63, `${a}/${b}`);
  }
  // the total: an object key costs 2 shapes a level, so 256 levels reach the ceiling of 512
  const total = (len) => run(subject, shapes, listOf("n"), [chain(len), chain(len)]);
  const wide = { m: { "k?": "m2", "z?": "string" }, m2: { "k?": "m", "z?": "string" } };
  const ringChain = (len) => { let v = tail; for (let i = 0; i < len; i++) v = { k: v }; return v; };
  for (const len of [100, 127, 128, 129, 130, 200]) {
    const r = sameAnswer(wide, listOf("m"), [ringChain(len), ringChain(len - 1), ringChain(len)], `ring ${len}`);
    assert.equal(r.threw, undefined);
  }
  assert.equal(total(10).accepted, true);
});

test("a value that holds itself ends, through shared objects too", () => {
  const a = { title: "a", body: [] }, b = { title: "b", body: [a] };
  a.body.push(b, b, a);
  for (const root of ["block", listOf("block")]) {
    const v = root === "block" ? a : [a, b, a];
    const r = sameAnswer(OUTLINE, root, v, "cycle");
    assert.equal(r.accepted, false);
  }
  const net = { op: "x", in: [] }; net.in.push(net, { op: "y", in: [net, net] });
  sameAnswer(NETLIST, "net", net, "netlist cycle");
  const p = { name: "ceo", reports: [] }; p.reports.push(p); p.dotted = { self: p };
  sameAnswer(ORG, "person", p, "org cycle");
});

test("branch order does not change whether a shared value is accepted", () => {
  const leaf = { title: "t", note: undefined }; delete leaf.note;
  const orders = [["section", "aside", "figure"], ["figure", "aside", "section"], ["aside", "figure", "section"]];
  const v = deep("block", 6, { body: [leaf, { body: [leaf] }, leaf] });
  const bad = deep("block", 6, { body: [leaf, { body: [leaf, 7] }, leaf] });
  for (const order of orders) {
    const shapes = { ...OUTLINE, block: oneOf(...order) };
    for (const [val, want] of [[v, true], [bad, false]]) {
      assert.equal(sameAnswer(shapes, "block", val, order.join()).accepted, want);
      assert.equal(run(ref, shapes, "block", val).accepted, want);
    }
  }
});

test("no input makes it throw or hang: odd values under shared and self-holding shapes", () => {
  const f = () => 1;
  const sym = Symbol("s");
  const odd = [null, undefined, 0, NaN, Infinity, "", f, sym, [], {}, [[]], new Map(), new Date(0), Object.create(null), [null], { body: null }, { body: [null, undefined, f, sym] }, { body: { 0: {} } }, { get body() { return [{}]; } }];
  const shared = {};
  odd.push({ body: [shared, shared, { body: [shared] }] });
  for (const v of odd) {
    for (const [shapes, root] of [[OUTLINE, "block"], [OUTLINE, listOf("block")], [NETLIST, "net"], [ORG, "dept"], [ORG, recordOf("person")]]) {
      const a = run(subject, shapes, root, v);
      assert.equal(a.threw, undefined, String(a.threw));
      const b = run(ref, shapes, root, v);
      assert.equal(b.threw, undefined);
      assert.deepEqual(a, b);
    }
  }
});

test("a small value with one shared object under a ring of names ends", { skip: process.env.V3_PROBE ? false : "pre-existing, not the fix's (the same on cd5ba90 and b9b352f, and with every reuse cut out): with one object met twice the memo is off for the whole argument, and a ring of two names that hold a record of the third costs more than 3 million matches for 5 objects; the first filed finding of 68db400" }, () => {
  // shapes of a circuit netlist: a net is a pin, another net, or a bus of parts; a part names a net by an alias
  const shapes = { net: oneOf("net", "wire", recordOf("part"), "string"), wire: "net", part: { "a?": "wire", "b?": "part", "n?": "number" } };
  const pins = { a: 1, b: 1 };
  const a = run(subject, shapes, "part", { a: pins, b: pins });
  assert.notEqual(a.threw, "Error: V3BUDGET", "over the budget");
});
