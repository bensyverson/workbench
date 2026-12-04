// A leg's result as text, and the facts a log line and the exit code are made of.
import { CODES, TOLERANCE } from "./spec.js";

/** @import { LegResult, Judged, EntryResult } from "./leg.js" */
/** @import { Found, Refusal } from "./lower.js" */

const LABEL = { pass: "PASS", wrong: "WRONG", near: "NEAR (fails)", trap: "TRAP", threw: "THREW", apart: "BACKENDS DISAGREE", refused: "REFUSED", missing: "MISSING", crash: "KIT CRASH", open: "NO DECLARED SIGNATURE" };
const SHOWN = 8;

/** @param {Refusal[] | string} r */
const refused = (r) => (typeof r === "string" ? r : r.length === 0 ? "takes it" : r.map((x) => `${x.code} x${x.count}, first ${x.first}`).join("; "));

/**
 * @param {Judged} j @param {string} name @param {Map<string, string>} shown  diagnostics already printed, by the entry that printed them
 * @returns {string[]}
 */
function lines(j, name, shown) {
  /** @type {string[]} */
  const out = [];
  if (j.status === "missing") return [`no top-level function \`${name}\` in bench/`];
  if (j.status === "open") return ["signatures.js declares none (its note gives the original's shape): propose one in proposals.js"];
  if (j.crash) return [j.crash, "this is a kit bug: report it"];
  const found = (/** @type {Found[]} */ list) => {
    let printed = 0;
    const before = new Set();
    for (const d of list) {
      const key = `${d.where} ${d.code} ${d.message}`;
      if (!d.atEntry && shown.has(key)) { before.add(shown.get(key)); continue; }
      shown.set(key, name);
      if (printed++ >= SHOWN) continue;
      out.push(`${d.atEntry ? `at the signature of ${name} (${d.where})` : d.where}: ${d.code} ${d.message}`, `    fix: ${d.tip}`);
    }
    if (printed > SHOWN) out.push(`… and ${printed - SHOWN} more`);
    if (before.size) out.push(`also refused by diagnostics shown above under ${[...before].join(", ")}`);
  };
  if (j.status === "refused") { found(j.found); return out; }
  const o = /** @type {NonNullable<Judged["outcome"]>} */ (j.outcome);
  out.push(j.tier === "bench" ? "tier: Bench (no Needs)" : `tier: CPU. Needs: ${j.needs.join("; ") || "none of its own"}`);
  if (j.tier === "cpu") {
    const codes = [...new Set(j.bench.map((d) => d.code))];
    out.push(`a Bench slot refuses it: ${codes.join(", ")}; first ${j.bench[0]?.where}: ${j.bench[0]?.message}`);
  }
  out.push(`${o.agreed} of ${o.cases} inputs match the original (tolerance ${TOLERANCE}, largest difference met ${o.most.toExponential(1)}); ${o.interpreted} also run in the interpreter, ${o.apart === 0 ? "which agrees with the emitted JavaScript" : `${o.apart} disagreeing with the emitted JavaScript`}${o.trapped ? `; ${o.trapped} trapped` : ""}${o.threw ? `; ${o.threw} threw` : ""}`);
  if (j.tier === "cpu") out.push(`budgets: at most ${o.steps} steps and ${o.cells} list items in one interpreted call (limits 10000000 each)`);
  if (o.ms > 2000) out.push(`the interpreter took ${(o.ms / 1000).toFixed(1)} s`);
  out.push(...o.first);
  if (j.gpu) out.push(`GLSL, as written: ${refused(j.gpu.written)}`, `GLSL, with f64 made f32: ${refused(j.gpu.f32)}`);
  return out;
}

/** @param {LegResult} r */
export function summary(r) {
  const passed = r.entries.filter((e) => e.declared.status === "pass");
  const proposed = r.entries.filter((e) => e.declared.status !== "pass" && e.proposed?.status === "pass");
  const group = (/** @type {EntryResult["group"]} */ g) => ({ pass: passed.filter((e) => e.group === g).length, total: r.entries.filter((e) => e.group === g).length });
  return {
    pass: passed.length,
    total: r.entries.length,
    bench: passed.filter((e) => e.declared.tier === "bench").length,
    cpu: passed.filter((e) => e.declared.tier === "cpu").length,
    proposed: proposed.length,
    first: group("first"),
    further: group("further"),
    // an entry with no declared signature can only be met by a proposed one
    clean: passed.length + proposed.filter((e) => e.declared.status === "open").length === r.entries.length && !r.problems.length && !r.together?.length && r.report === null,
  };
}

/** @param {LegResult} r */
export function format(r) {
  /** @type {string[]} */
  const out = [];
  for (const p of r.problems) out.push(`${p.code} ${p.file ? `${p.file}${p.line ? `:${p.line}` : ""}: ` : ""}${p.message}`, `    (${CODES[/** @type {keyof typeof CODES} */ (p.code)]})`);
  const shown = new Map();
  for (const e of r.entries) {
    out.push("", `${e.name} [${e.group}]  ${LABEL[e.declared.status]}`, ...lines(e.declared, e.name, shown).map((l) => `    ${l}`));
    if (e.proposed) {
      out.push(`    PROPOSED SIGNATURE  ${LABEL[e.proposed.status]} (not counted as a pass of the declared one; a person reads its adapters)`, `    why: ${e.proposed.why}`);
      out.push(...lines(e.proposed, e.proposed.calls, new Map()).map((l) => `        ${l}`));
    }
  }
  out.push("");
  if (r.together) {
    if (r.together.length === 0) out.push("together: the passing entries also lower as one program");
    else out.push("together: the passing entries do NOT lower as one program (each helper then has one signature):", ...r.together.slice(0, SHOWN).map((d) => `    ${d.where}: ${d.code} ${d.message}`));
  }
  if (r.report) out.push(`BP180 ${r.report}`);
  const s = summary(r);
  out.push(`${s.pass} of ${s.total} entries pass (${s.bench} Bench, ${s.cpu} CPU tier); first ${s.first.pass} of ${s.first.total}, further ${s.further.pass} of ${s.further.total}${s.proposed ? `; ${s.proposed} more pass with a proposed signature` : ""}`);
  return out.join("\n").replace(/^\n+/, "");
}
