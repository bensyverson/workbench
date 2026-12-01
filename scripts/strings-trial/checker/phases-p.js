// Task P's behavior checks: the ordinary sources, seeded generated programs and their mutations, and the deep inputs.
// Each answer is compared with the oracle's (oracle-p.js). A part that stops on an ordinary input is ST151; one that
// stops with N015 (a kit budget) on a deep input is a note: a design finding, not a failure.

import { t } from "../../playground-trial/checker/load.js";
import { oracleP } from "./oracle-p.js";
import { openRun } from "./play.js";
import { P_ROWS, P_DEEP } from "./spec.js";

/** @typedef {import("../../playground-trial/checker/load.js").Diagnostic} Diagnostic */

const show = (/** @type {string} */ s) => JSON.stringify(s.length > 60 ? `${s.slice(0, 57)}...` : s);
const close = (/** @type {number} */ a, /** @type {number} */ b) => typeof a === "number" && Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(b));

/** A seeded generator (mulberry32). @param {number} seed */
function rng(seed) {
  let a = seed >>> 0;
  return () => { a = (a + 0x6d2b79f5) >>> 0; let x = a; x = Math.imul(x ^ (x >>> 15), x | 1); x ^= x + Math.imul(x ^ (x >>> 7), x | 61); return ((x ^ (x >>> 14)) >>> 0) / 4294967296; };
}

/** Generated programs and their one-character mutations: the sources no leg's author could have seen. @returns {string[]} */
export function generatedSources() {
  const r = rng(20261201);
  const pick = (/** @type {any[]} */ xs) => xs[Math.floor(r() * xs.length)];
  const names = ["a", "b", "c", "rate", "x_1"];
  /** @param {number} d @returns {string} */
  const expr = (d) => {
    const k = d <= 0 ? 0 : Math.floor(r() * 6);
    if (k === 0) return r() < 0.3 ? pick(names) : r() < 0.5 ? String(Math.floor(r() * 20)) : (Math.floor(r() * 90) / 4).toFixed(2);
    if (k === 1) return `(${expr(d - 1)})`;
    if (k === 2) return `-${expr(d - 1)}`;
    return `${expr(d - 1)} ${pick(["+", "-", "*", "/", "^"])} ${expr(d - 1)}`;
  };
  /** @type {string[]} */
  const valid = [];
  for (let i = 0; i < 45; i++) {
    const lets = Math.floor(r() * 3);
    let src = "";
    for (let k = 0; k < lets; k++) src += `${r() < 0.2 ? "# c\n" : ""}let ${pick(names)} = ${expr(2)}${pick(["\n", ";", "\n\n", " ; "])}`;
    valid.push(src + expr(3));
  }
  const junk = ["+", "-", "*", "/", "^", "(", ")", "=", "#", ";", "\n", " ", "é", "\u{1F600}", "$", "."];
  const out = [...valid];
  for (const v of valid) {
    const at = Math.floor(r() * (v.length + 1));
    const how = r();
    out.push(how < 0.4 ? v.slice(0, at) + pick(junk) + v.slice(at) : how < 0.7 ? v.slice(0, at) + v.slice(at + 1) : v.slice(0, at) + pick(junk) + v.slice(at + 1));
  }
  return [...new Set(out)].filter((s) => s.length <= 4000);
}

/**
 * Compares the outputs with the oracle's answer for a source; returns the problems.
 * @param {string} src @param {Record<string, any>} o @returns {Array<[string, string, string]>} [code, message, fix]
 */
function compare(src, o) {
  const want = oracleP(src);
  /** @type {Array<[string, string, string]>} */
  const out = [];
  const got = `parsed ${o.parsed}, ok ${o.ok}, value ${o.value}, error ${o.errorLine}:${o.errorColumn}, message ${show(String(o.message))}`;
  if (!want.parsed) {
    if (o.parsed !== false || o.ok !== false) out.push(["ST141", `${show(src)} is a syntax error and the outputs say ${got}`, "parsed and ok must be false for a source that is not a program"]);
    else if (o.errorLine !== want.line || o.errorColumn !== want.column) out.push(["ST142", `${show(src)}: the syntax error is at ${want.line}:${want.column} (line, then column in UTF-16 code units, both from 1) and the outputs say ${o.errorLine}:${o.errorColumn}`, "report the first token the grammar cannot take: its line, and its column counted in code units, from 1"]);
    else if (typeof o.message !== "string" || o.message === "" || (want.offending !== "" && !o.message.includes(want.offending))) out.push(["ST143", `${show(src)}: the message is ${show(String(o.message))}${want.offending ? ` and must name the offending character ${show(want.offending)}` : " and must not be empty"}`, "build the message with the text of the offending token: fromUtf16Codes(<codes>, <start>, <end>); a character above U+FFFF is two code units"]);
  } else if (want.ok) {
    if (o.parsed !== true || o.ok !== true) out.push(["ST141", `${show(src)} is a program and the outputs say ${got}`, "parsed and ok must be true for a program that evaluates"]);
    else if (!close(o.value, want.value)) out.push(["ST140", `${show(src)} is ${want.value} and the value output is ${o.value}`, "check precedence (+ - below * / below unary minus below ^), associativity (^ to the right) and let"]);
  } else if (o.parsed !== true || o.ok !== false) out.push(["ST141", `${show(src)} parses but cannot be evaluated, and the outputs say ${got}`, "parsed must be true and ok false for a program whose evaluation fails"]);
  else if (typeof o.message !== "string" || !want.message.test(o.message)) out.push(["ST143", `${show(src)}: the message is ${show(String(o.message))} and must match ${want.message}`, "name the undefined name, or say the division is by zero"]);
  return out;
}

/**
 * The ordinary and generated sources. @param {any} loaded @returns {{ diagnostics: Diagnostic[], notes: string[], count: number }}
 */
export function checkRows(loaded) {
  /** @type {Diagnostic[]} */
  const diagnostics = [];
  /** @type {string[]} */
  const notes = [];
  const sources = [...P_ROWS.map((r) => r.src), ...generatedSources()];
  let play = openRun(loaded, "p");
  /** @type {Map<string, number>} */
  const seen = new Map();
  for (const src of sources) {
    play.send(src);
    const stop = play.stopped();
    if (stop) {
      diagnostics.push(t("ST151", `${show(src)} stopped the part: ${stop.code} ${stop.message}`, "an ordinary source must come back as an answer: a loop with no end or a recursion deeper than the call budget traps (N015); a lambda that returns a list longer than its slot's max traps too"));
      play = openRun(loaded, "p");
      continue;
    }
    for (const [code, message, fix] of compare(src, play.read())) {
      if ((seen.get(code) ?? 0) >= 4) continue;
      diagnostics.push(t(code, message, fix));
      seen.set(code, (seen.get(code) ?? 0) + 1);
    }
  }
  return { diagnostics, notes, count: sources.length };
}

/**
 * The deep inputs. @param {any} loaded @returns {{ diagnostics: Diagnostic[], notes: string[] }}
 */
export function checkDeep(loaded) {
  /** @type {Diagnostic[]} */
  const diagnostics = [];
  /** @type {string[]} */
  const notes = [];
  for (const c of P_DEEP) {
    const play = openRun(loaded, "p");
    play.send(c.src);
    const stop = play.stopped();
    if (stop) {
      if (stop.code === "N015") notes.push(`design finding: ${c.name} stopped the part with N015 (${stop.message})${c.must ? " although the task asks for it to be answered" : ": reported, not a crash"}`);
      else diagnostics.push(t("ST151", `${c.name} stopped the part with ${stop.code}: ${stop.message}`, "a deep input is answered, or the kit's budget stops it with N015; any other stop is a bug in the lambda or the runtime"));
      continue;
    }
    const o = play.read();
    if (c.must) { if (!(o.parsed === true && o.ok === true && close(o.value, c.value))) diagnostics.push(t("ST150", `${c.name}: the value is ${c.value}, and the outputs say parsed ${o.parsed}, ok ${o.ok}, value ${o.value}, message ${show(String(o.message))}`, "the task asks for nesting this deep to be answered: parse with a loop where you can, and keep each nesting level to few calls")); }
    else if (!((o.ok === true && close(o.value, c.value)) || (o.ok === false && typeof o.message === "string" && o.message !== ""))) diagnostics.push(t("ST152", `${c.name}: neither the value ${c.value} nor an error with a message: parsed ${o.parsed}, ok ${o.ok}, value ${o.value}, message ${show(String(o.message))}`, "a too-deep source is answered correctly or with ok false and a message, or stopped by the kit's own budget (N015)"));
  }
  return { diagnostics, notes };
}
