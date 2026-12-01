// Task G's behavior checks: the words of ordinary and generated texts against the oracle (oracle-g.js), once with the
// advance table the scaffold ships and once with another table written into the data file (R7: widths come from the
// data file only). A part that stops on a text under 1,000 characters is ST151; N015 on a longer one is a note.

import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { t, loadLeg, packageFolders } from "../../playground-trial/checker/load.js";
import { hashDir } from "../../pkg/dir.js";
import { oracleG } from "./oracle-g.js";
import { openRun } from "./play.js";
import { G_TEXTS } from "./spec.js";

/** @typedef {import("../../playground-trial/checker/load.js").Diagnostic} Diagnostic */

const show = (/** @type {string} */ s) => JSON.stringify(s.length > 40 ? `${s.slice(0, 37)}...` : s);
const close = (/** @type {number} */ a, /** @type {number} */ b) => typeof a === "number" && Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(b));
const BIG = 1000;

/** @param {number} seed */
function rng(seed) {
  let a = seed >>> 0;
  return () => { a = (a + 0x6d2b79f5) >>> 0; let x = a; x = Math.imul(x ^ (x >>> 15), x | 1); x ^= x + Math.imul(x ^ (x >>> 7), x | 61); return ((x ^ (x >>> 14)) >>> 0) / 4294967296; };
}

/** The ordinary texts, seeded generated ones, and the long ones. @returns {string[]} */
export function gTexts() {
  const r = rng(20261201);
  const alphabet = ["a", "b", "W", "z", "0", "9", ".", "~", "é", "\u{1F600}", " ", " ", " ", "\t"];
  /** @type {string[]} */
  const out = [...G_TEXTS];
  for (let i = 0; i < 50; i++) {
    let s = "";
    const n = Math.floor(r() * 40);
    for (let k = 0; k < n; k++) s += alphabet[Math.floor(r() * alphabet.length)];
    out.push(s);
  }
  out.push("word ".repeat(700), "a ".repeat(2000), "ab".repeat(1900), `${"x".repeat(1500)} ${"\u{1F600}".repeat(400)}`);
  return [...new Set(out)];
}

/**
 * The words of each text against the oracle, for one advance table.
 * @param {any} loaded @param {number[]} advances @param {number} fallback @param {string} label
 * @returns {{ diagnostics: Diagnostic[], notes: string[] }}
 */
export function checkTexts(loaded, advances, fallback, label) {
  /** @type {Diagnostic[]} */
  const diagnostics = [];
  /** @type {string[]} */
  const notes = [];
  let play = openRun(loaded, "g");
  /** @type {Map<string, number>} */
  const seen = new Map();
  /** @param {string} code @param {string} message @param {string} fix */
  const add = (code, message, fix) => {
    if ((seen.get(code) ?? 0) >= 4) return;
    seen.set(code, (seen.get(code) ?? 0) + 1);
    diagnostics.push(t(code, `${label}${message}`, fix));
  };
  for (const text of gTexts()) {
    play.send(text);
    const stop = play.stopped();
    if (stop) {
      if (text.length >= BIG && stop.code === "N015") notes.push(`design finding: the ${text.length}-character text ${show(text)} stopped the part with N015 (${stop.message})`);
      else add("ST151", `${show(text)} stopped the part: ${stop.code} ${stop.message}`, "a text must come back as an answer: a loop with no end traps (N015)");
      play = openRun(loaded, "g");
      continue;
    }
    const want = oracleG(text, advances, fallback);
    const o = play.read();
    const st = play.state();
    const words = Array.isArray(st?.words) ? st.words : null;
    if (o.count !== want.words.length) { add("ST170", `${show(text)} has ${want.words.length} words and the count output is ${o.count}`, "break on U+0020 only, and skip runs of spaces: no empty words"); continue; }
    if (words === null) { add("ST130", "the state has no `words` list", "keep the scaffold's runtime: it stores the kernel's `words` in the state"); continue; }
    if (words.length !== want.words.length) { add("ST170", `${show(text)} has ${want.words.length} words and the state's words has ${words.length}`, "the runtime keeps the kernel's list as it is"); continue; }
    if (!close(o.total, want.total)) add("ST171", `${show(text)}: the line's total width is ${want.total} and the output is ${o.total}`, "the total is the last word's x plus its width, 0 with no words");
    for (let i = 0; i < want.words.length; i++) {
      const w = want.words[i];
      const g = words[i];
      if (g.text !== w.text || g.start !== w.start) { add("ST170", `${show(text)}: word ${i} should be ${show(w.text)} at unit ${w.start} and is ${show(String(g.text))} at ${g.start}`, "start counts UTF-16 code units from 0; the text is the word as typed (fromUtf16Codes)"); break; }
      if (!close(g.width, w.width) || !close(g.x, w.x)) { add("ST171", `${show(text)}: word ${i} (${show(w.text)}) should be ${w.width} wide at x ${w.x} and is ${g.width} at ${g.x}`, "a character below code 128 has the table's advance for its code, any other character (a character above U+FFFF counts once) the fallback; x advances by each word's width plus the space's advance"); break; }
    }
  }
  return { diagnostics, notes };
}

/**
 * A copy of the leg with the advance table in its data file replaced, rehashed and loaded: R7's mutation.
 * @param {string} dir @returns {Promise<{ loaded: any, advances: number[], fallback: number, diagnostics: Diagnostic[] } | { problem: string }>}
 */
export async function withOtherTable(dir) {
  const tmp = mkdtempSync(join(tmpdir(), "strings-g-"));
  cpSync(dir, tmp, { recursive: true });
  for (const label of packageFolders(tmp)) {
    /** @param {string} rel @returns {string | null} */
    const find = (rel) => {
      for (const e of readdirSync(join(tmp, label, rel), { withFileTypes: true })) {
        const p = rel ? `${rel}/${e.name}` : e.name;
        if (e.isDirectory()) { const f = find(p); if (f) return f; }
        else if (e.name.endsWith(".json") && e.name !== "wb-package.json") {
          try { const j = JSON.parse(readFileSync(join(tmp, label, p), "utf8")); if (Array.isArray(j.advances) && j.advances.length === 128 && typeof j.fallback === "number") return p; } catch { /* not the table */ }
        }
      }
      return null;
    };
    const file = find("");
    if (!file) continue;
    const j = JSON.parse(readFileSync(join(tmp, label, file), "utf8"));
    const advances = j.advances.map((/** @type {number} */ a, /** @type {number} */ c) => (c === 0 ? a : a * 1.5 + ((c * 3) % 5) / 32));
    const fallback = j.fallback * 1.5 + 0.0625;
    writeFileSync(join(tmp, label, file), JSON.stringify({ ...j, advances, fallback }, null, 1));
    await hashDir(join(tmp, label));
    const { loaded, diagnostics } = await loadLeg(tmp);
    return { loaded, advances, fallback, diagnostics };
  }
  return { problem: existsSync(dir) ? "no JSON data file in a package folder holds { advances: [128 numbers], fallback: number }" : "the folder is missing" };
}

/** Reads the table the leg ships. @param {string} dir @returns {{ advances: number[], fallback: number } | null} */
export function shippedTable(dir) {
  for (const label of packageFolders(dir)) {
    /** @param {string} rel @returns {{ advances: number[], fallback: number } | null} */
    const walk = (rel) => {
      for (const e of readdirSync(join(dir, label, rel), { withFileTypes: true })) {
        const p = rel ? `${rel}/${e.name}` : e.name;
        if (e.isDirectory()) { const f = walk(p); if (f) return f; }
        else if (e.name.endsWith(".json") && e.name !== "wb-package.json") {
          try { const j = JSON.parse(readFileSync(join(dir, label, p), "utf8")); if (Array.isArray(j.advances) && j.advances.length === 128 && typeof j.fallback === "number") return j; } catch { /* not the table */ }
        }
      }
      return null;
    };
    const f = walk("");
    if (f) return f;
  }
  return null;
}
