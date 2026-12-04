// The checker on the reference (it passes) and on broken copies of it (each is refused for its own reason).
import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { checkLeg, TASK } from "../checker/leg.js";
import { format, summary } from "../checker/format.js";
import { random } from "../checker/random.js";
import { tagged, TAG } from "../../../kit/define/tags.js";

const REF = new URL("../fixtures/lens-ref/", import.meta.url).pathname;
const REFERENCED = ["indices", "sag", "firstOrder", "traceRay", "atPlane"];
const SCALE = 0.1;

/**
 * A folder holding `files`, over a copy of the reference when asked.
 * @param {Record<string, string>} files @param {{ ref?: boolean }} [o]
 */
function leg(files, o = {}) {
  const dir = mkdtempSync(join(tmpdir(), "bench-port-leg-"));
  if (o.ref) cpSync(REF, dir, { recursive: true });
  for (const [name, text] of Object.entries(files)) { mkdirSync(dirname(join(dir, name)), { recursive: true }); writeFileSync(join(dir, name), text); }
  return dir;
}

/** The reference with one edit. @param {string} file @param {string} from @param {string} to */
function edited(file, from, to) {
  const text = readFileSync(join(REF, file), "utf8");
  assert.ok(text.includes(from), `${file} no longer holds ${from}`);
  return leg({ [file]: text.replace(from, to) }, { ref: true });
}

/** @param {string} dir @param {string[]} only */
const check = (dir, only) => checkLeg("lens", dir, { only, scale: SCALE });
/** @param {Awaited<ReturnType<typeof check>>} r @param {string} name */
const entry = (r, name) => /** @type {any} */ (r.entries.find((e) => e.name === name));

test("the reference passes each entry it writes, in its tier, and together, but the trace the verifier refuses", async () => {
  const r = await check(REF, REFERENCED);
  assert.deepEqual(r.problems, []);
  // the trace's result lowers to Kernels whose list type never settled (a kit fault; it ran and matched all the same)
  assert.deepEqual(r.entries.map((e) => [e.name, e.declared.status, e.declared.tier]), [["indices", "pass", "bench"], ["sag", "pass", "bench"], ["firstOrder", "pass", "bench"], ["traceRay", "invalid", "cpu"], ["atPlane", "pass", "bench"]]);
  assert.ok(entry(r, "traceRay").declared.found.every((/** @type {any} */ f) => f.code === "V003"));
  assert.deepEqual(r.together, []);
  // a Bench entry says what GLSL would refuse of it: f64 as written, and what is left in f32
  assert.ok(entry(r, "indices").declared.gpu.written.some((/** @type {any} */ x) => x.code === "R001"));
  assert.ok(entry(r, "indices").declared.gpu.f32.every((/** @type {any} */ x) => x.code !== "R001"));
  assert.equal(summary(r).pass, 4);
  assert.match(format(r), /4 of 5 entries pass \(4 Bench, 0 CPU tier\)/);
});

test("a wrong paraxial entry is rejected, with the first field that differs and its arguments", async () => {
  const r = await check(edited("bench/paraxial.js", "u = (n * u - y * (next - n) * s.c) / next;", "u = (n * u - y * (next - n) * s.c) / n;"), ["firstOrder", "indices"]);
  const d = entry(r, "firstOrder").declared;
  assert.equal(d.status, "wrong");
  assert.ok(d.outcome.wrong > 0);
  assert.match(d.outcome.first.join("\n"), /result\.\w+.* is .*, the original's is .*, for the arguments/);
  assert.equal(entry(r, "indices").declared.status, "pass", "one wrong entry fails alone");
  assert.equal(summary(r).clean, false);
});

test("a small error is near, and still fails", async () => {
  const r = await check(edited("bench/geometry.js", "const SPLIT = 0.69;", "const SPLIT = 0.690001;"), ["indices"]);
  assert.equal(entry(r, "indices").declared.status, "near");
  assert.equal(summary(r).pass, 0);
});

test("a refused construct is the kit's code at the leg's own file and line, in a function declaration too", async () => {
  const dir = leg({ "bench/a.js": "import { half } from \"./b.js\";\n\nexport const sag = (r, y) => half(r) + y;\n", "bench/b.js": "// a comment\nexport function half(x) {\n  const o = { ...x };\n  return o;\n}\n" });
  const d = entry(await check(dir, ["sag"]), "sag").declared;
  assert.equal(d.status, "refused");
  assert.deepEqual(d.found.map((/** @type {any} */ f) => [f.code, f.where]), [["S109", "bench/b.js:3:15"]]);
});

test("a function an entry never reaches does not refuse it, and a missing one is missing", async () => {
  const dir = leg({ "bench/a.js": "export const sag = (r, y) => (r === 0 ? 0 : r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - y * y)));\nexport const broken = (x) => new Thing(x);\n" });
  const r = await check(dir, ["sag", "indices"]);
  assert.equal(entry(r, "sag").declared.status, "pass");
  assert.equal(entry(r, "indices").declared.status, "missing");
});

test("a result of the wrong type is refused at the entry's signature", async () => {
  const dir = leg({ "bench/a.js": "export const sag = (r, y) => ({ r, y });\n" });
  const d = entry(await check(dir, ["sag"]), "sag").declared;
  assert.equal(d.status, "refused");
  assert.ok(d.found.some((/** @type {any} */ f) => f.atEntry && f.code === "L003" && f.where === "bench/a.js:1:20"), JSON.stringify(d.found));
});

test("a call that runs out a budget is a trap, at the leg's line", async () => {
  const dir = leg({ "bench/a.js": "const again = (n) => {\n  if (n < 0) return n;\n  return again(n + 1);\n};\nexport const sag = (r, y) => again(Math.abs(r + y));\n" });
  const d = entry(await check(dir, ["sag"]), "sag").declared;
  assert.equal(d.status, "trap");
  assert.match(d.outcome.first.join("\n"), /trap depth: .*\(bench\/a\.js:\d+\)/);
});

test("passing entries that share a function at two types do not pass together", async () => {
  const dir = leg({ "bench/a.js": "const same = (x) => x;\nexport const sag = (r, y) => (r === 0 ? 0 : r - Math.sign(r) * Math.sqrt(Math.max(0, r * r - same(y) * y)));\nexport const indices = (nd, vd) => same([nd + 0.69 * ((nd - 1) / vd), nd, nd - (1 - 0.69) * ((nd - 1) / vd)]);\n" });
  const r = await check(dir, ["sag", "indices"]);
  assert.deepEqual(r.entries.map((e) => e.declared.status), ["pass", "pass"]);
  assert.ok(r.together?.some((d) => d.code === "L014"), JSON.stringify(r.together));
});

test("the folder's own rules: an outside import, a let, a name twice and a missing import", async () => {
  const dir = leg({
    "bench/a.js": "import { readFileSync } from \"node:fs\";\nlet n = 0;\nexport const sag = (r, y) => helper(r, y);\nexport const twice = 1;\n",
    "bench/b.js": "export const helper = (r, y) => r + y;\nexport const twice = 2;\n",
  });
  const r = await check(dir, ["sag"]);
  assert.deepEqual(r.problems.map((p) => p.code).sort(), ["BP102", "BP103", "BP104", "BP106"]);
  assert.equal((await check(leg({}), ["sag"])).problems[0].code, "BP100");
});

test("a proposed signature is judged apart: it never counts as a pass of the declared one", async () => {
  const dir = leg({
    "bench/a.js": "export const sagOf = (s) => (s.r === 0 ? 0 : s.r - Math.sign(s.r) * Math.sqrt(Math.max(0, s.r * s.r - s.y * s.y)));\n",
    "proposals.js": "import { struct } from \"kit/define\";\nexport default { sag: { why: \"one record\", calls: \"sagOf\", params: [[\"s\", struct({ r: \"f64\", y: \"f64\" })]], returns: \"f64\", args: (r, y) => [{ r, y }] } };\n",
  });
  const r = await check(dir, ["sag"]);
  assert.equal(entry(r, "sag").declared.status, "missing");
  assert.equal(entry(r, "sag").proposed.status, "pass");
  assert.deepEqual([summary(r).pass, summary(r).proposed], [0, 1]);
  assert.match(format(r), /PROPOSED SIGNATURE {2}PASS[\s\S]*why: one record/);
  const bad = await check(leg({ "bench/a.js": "export const sag = (r, y) => r + y;\n", "proposals.js": "export default { nothing: {} };\n" }), ["sag"]);
  assert.equal(bad.problems[0].code, "BP120");
});

test("REPORT.md is held to its sections and a difficulty score", async () => {
  const report = ["Difficulty", "What I built", "What I guessed", "Where the docs or rules misled me", "What could not be expressed", "What I bent", "Checker runs"].map((s) => `## ${s}\n\n3\n`).join("\n");
  assert.match(/** @type {string} */ ((await check(leg({}), ["sag"])).report), /missing/);
  assert.equal((await check(leg({ "REPORT.md": report }), ["sag"])).report, null);
  assert.match(/** @type {string} */ ((await check(leg({ "REPORT.md": report.replace("## What I bent", "## Other") }), ["sag"])).report), /What I bent/);
});

/**
 * Where a value does not fit a signature type, or null.
 * @param {unknown} v @param {any} t @param {string} path @returns {string | null}
 */
function misfit(v, t, path) {
  if (t === "f64") return typeof v === "number" ? null : path;
  if (t === "bool") return typeof v === "boolean" ? null : path;
  if (t === "str") return typeof v === "string" ? null : path;
  const h = /** @type {any} */ (tagged(t));
  if (h[TAG] === "opt") return v === null ? null : misfit(v, h.of, path);
  if (h[TAG] === "enum") return h.values.includes(v) ? null : path;
  if (h[TAG] === "list") {
    if (!Array.isArray(v) || v.length > h.max) return path;
    return v.map((x, i) => misfit(x, h.of, `${path}[${i}]`)).find((x) => x !== null) ?? null;
  }
  if (typeof v !== "object" || v === null) return path;
  const optional = h.options?.optional ?? [];
  const extra = Object.keys(v).find((k) => !Object.hasOwn(h.fields, k));
  if (extra) return `${path}.${extra}`;
  return Object.entries(h.fields).map(([k, f]) => (/** @type {any} */ (v)[k] === undefined && optional.includes(k) ? null : misfit(/** @type {any} */ (v)[k], f, `${path}.${k}`))).find((x) => x !== null) ?? null;
}

test("every entry of every task has inputs the original takes, and a declared signature fits them and its answers", () => {
  for (const [task, { entries, spec }] of Object.entries(TASK)) {
    assert.deepEqual(Object.keys(spec).sort(), Object.keys(entries).sort(), task);
    for (const [name, signature] of Object.entries(entries)) {
      const r = random(7);
      for (let i = 0; i < Math.min(spec[name].n, name === "photograph" ? 1 : 12); i++) {
        const args = spec[name].cases(r, i);
        if ("open" in signature) { assert.notEqual(spec[name].oracle(...structuredClone(args)), undefined, name); continue; }
        assert.equal(args.length, signature.params.length, name);
        signature.params.forEach(([p, t], k) => assert.equal(misfit(args[k], t, p), null, `${task} ${name} case ${i}`));
        assert.equal(misfit(spec[name].oracle(...structuredClone(args)), signature.returns, "result"), null, `${task} ${name} case ${i}`);
      }
    }
  }
});
