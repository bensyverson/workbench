// The checker's plays: the table of sources, the grammars sent through the grammar Control, and the views. Each takes
// the play session (load.js's openPlay) and returns diagnostics; none runs a leg's code but through the kit's session.

import { TABLE, GRAMMARS, BAD_GRAMMARS, OUTPUTS } from "./spec.js";
import { t } from "./load.js";
import { viewsOf } from "./views.js";

/** @typedef {import("./load.js").Diagnostic} Diagnostic */
/** @typedef {ReturnType<typeof import("./load.js").openPlay>} Play */

const show = (/** @type {string} */ s) => JSON.stringify(s.length > 40 ? `${s.slice(0, 37)}...` : s);
const close = (/** @type {number} */ a, /** @type {number} */ b) => Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(b));
/** At most this many rows of one kind are listed; the rest are counted. */
const LISTED = 6;

/** @param {Diagnostic[]} out @param {string} code @param {string[]} lines @param {string} fix */
function listed(out, code, lines, fix) {
  if (lines.length === 0) return;
  const more = lines.length > LISTED ? `; and ${lines.length - LISTED} more` : "";
  out.push(t(code, `${lines.slice(0, LISTED).join("; ")}${more}`, fix));
}

/** The outputs the checker reads exist and have their types. @param {Play} play @returns {Diagnostic[]} */
export function checkOutputs(play) {
  const read = play.read();
  const bad = Object.entries(OUTPUTS).filter(([name, type]) => typeof read[name] !== type).map(([name, type]) => `${name} (${type})`);
  return bad.length ? [t("T121", `the part has no value output, or one of another type, named ${bad.join(", ")}`, "declare each as a value output of the Dialect's ports.out, as the task lists them")] : [];
}

/** The texts the Controls show are the texts the run starts from, and they parse. @param {Play} play @returns {Diagnostic[]} */
export function checkDefaults(play) {
  /** @type {Diagnostic[]} */
  const out = [];
  const before = play.read();
  if (!(before.grammarOk && before.parsed && before.ok)) out.push(t("T130", `at the start the playground's own source and grammar do not parse and evaluate (grammarOk ${before.grammarOk}, parsed ${before.parsed}, ok ${before.ok})`, "start from a grammar and a source that work"));
  for (const key of ["source", "grammar"]) {
    const value = play.controls[key]?.decl?.value;
    if (typeof value !== "string" || value === "") { out.push(t("T122", `the ${key} Control declares no value, so its box starts empty while the run starts from a text`, `give the ${key} Control a value: the text the run starts from`)); continue; }
    play.send(key, value);
    const after = play.read();
    if (JSON.stringify(after) !== JSON.stringify(before)) out.push(t("T122", `sending the ${key} box's own starting text changes what the run shows (${JSON.stringify(before)} then ${JSON.stringify(after)}): the box is not the text the run started from`, `make the ${key} Control's value the text the runtime's first state is made from`));
  }
  return out;
}

/** The table of sources, through the leg's own grammar. @param {Play} play @returns {Diagnostic[]} */
export function checkTable(play) {
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {string[]} */ const wrongValue = [], wrongFlag = [], wrongAt = [];
  for (const row of TABLE) {
    const refused = play.send("source", row.src);
    const r = play.read();
    const at = `${r.errorLine}:${r.errorColumn}`;
    if (refused.length) { wrongFlag.push(`${show(row.src)} was refused by the Control (${refused[0].code})`); continue; }
    if ("value" in row) {
      if (!r.parsed) wrongFlag.push(`${show(row.src)} did not parse (error at ${at}) but is a valid source`);
      else if (!r.ok) wrongFlag.push(`${show(row.src)} parsed but did not evaluate`);
      else if (!close(r.value, row.value)) wrongValue.push(`${show(row.src)} gave ${r.value}, expected ${row.value}`);
    } else if ("evalError" in row) {
      if (!r.parsed) wrongFlag.push(`${show(row.src)} did not parse (error at ${at}) but its evaluation is the one that must fail`);
      else if (r.ok) wrongFlag.push(`${show(row.src)} evaluated (to ${r.value}) but must be an evaluation error`);
    } else if (r.parsed) wrongFlag.push(`${show(row.src)} parsed but must be a parse error at ${row.at[0]}:${row.at[1]}`);
    else if (r.errorLine !== row.at[0] || r.errorColumn !== row.at[1]) wrongAt.push(`${show(row.src)}: error at ${at}, expected ${row.at[0]}:${row.at[1]}`);
  }
  listed(out, "T140", wrongValue, "fix the evaluator or the grammar's precedence and associativity as the task states them");
  listed(out, "T141", wrongFlag, "parsed means the grammar accepted the source; ok means it also evaluated; the task says which sources are which");
  listed(out, "T142", wrongAt, "report the farthest index at which a literal, class or any-character test was tried and failed, outside a ! or & test, as a 1-based line and column");
  return out;
}

/** Grammars sent through the grammar Control: what parses follows the text. @param {Play} play @returns {Diagnostic[]} */
export function checkGrammars(play) {
  /** @type {Diagnostic[]} */
  const out = [];
  /** @type {string[]} */ const notTaken = [], wrongParse = [], wrongAt = [];
  for (const g of GRAMMARS) {
    const refused = play.send("grammar", g.grammar);
    const ok = play.read().grammarOk;
    if (refused.length || !ok) { notTaken.push(`the grammar "${g.name}" was ${refused.length ? `refused by the Control (${refused[0].code})` : "not taken as a grammar"}`); continue; }
    for (const p of g.probes) {
      play.send("source", p.src);
      const r = play.read();
      if (r.parsed !== p.parsed) wrongParse.push(`under "${g.name}", ${show(p.src)} ${r.parsed ? "parsed" : "did not parse"}, expected the other`);
      else if (!p.parsed && p.at && (r.errorLine !== p.at[0] || r.errorColumn !== p.at[1])) wrongAt.push(`under "${g.name}", ${show(p.src)}: error at ${r.errorLine}:${r.errorColumn}, expected ${p.at[0]}:${p.at[1]}`);
    }
  }
  listed(out, "T151", notTaken, "a grammar in the task's notation must be taken: grammarOk true, and the source parsed by it");
  listed(out, "T150", wrongParse, "the parser must read the grammar Control's text each time it changes, and parse by it: editing a rule changes what parses");
  listed(out, "T142", wrongAt, "report the farthest failure of the grammar in force, not of a fixed one");
  // a grammar that is not one, or cannot be run: the part stays up, says so, and a good grammar brings it back
  /** @type {string[]} */ const broke = [];
  const good = GRAMMARS[0];
  for (const b of BAD_GRAMMARS) {
    play.send("grammar", b.grammar);
    play.send("source", "abc");
    const stopped = play.stopped();
    if (stopped) { broke.push(`the grammar "${b.name}" stopped the part (${stopped.code})`); break; }
    // left recursion may be refused or handled: both are fine
    if (b.name !== "left recursion" && play.read().grammarOk) broke.push(`the grammar "${b.name}" was taken as a grammar`);
    play.send("grammar", good.grammar);
    play.send("source", "abc");
    if (!play.read().parsed) broke.push(`after "${b.name}", a good grammar did not bring the parser back`);
  }
  listed(out, "T152", broke, "catch a grammar that cannot be read or run (a rule that names nothing, an unclosed literal, left recursion): say so in the state, keep the part running, and parse again when the text is good");
  return out;
}

/** A hidden marker the checker looks for in a source's tokens. @param {string} s @returns {string[]} */
const tokensOf = (s) => s.match(/[A-Za-z_][A-Za-z0-9_]*|\d+(?:\.\d+)?/g)?.filter((x) => !["let", "fn"].includes(x)) ?? [];

/**
 * The views reflect the source: its tokens, the result, the error's line and column. Also whether a render view holds the
 * source box (the second gap). Returns the diagnostics and what the gap checks saw.
 * @param {any} loaded @param {Play} play
 * @returns {Promise<{ diagnostics: Diagnostic[], sourceInView: boolean, shown: string[] }>}
 */
export async function checkViews(loaded, play) {
  /** @type {Diagnostic[]} */
  const out = [];
  const views = await viewsOf(loaded, play);
  if (views.shown.length === 0) return { diagnostics: [t("T160", "the part has no render or panel view the checker can read (a custom element is not run in the checker)", "declare a panel or render view that shows the tree, as the task says")], sourceInView: false, shown: [] };
  const sources = [
    { src: "let alpha7 = 42\nalpha7 + 7.5", result: "49.5" },
    { src: "let beta3 = 11\nbeta3 * 2", result: "22" },
  ];
  /** @type {string[]} */ const texts = [];
  /** @type {Set<string>} */ const missing = new Set();
  for (const s of sources) {
    play.send("source", s.src);
    const text = views.text();
    texts.push(text);
    for (const tok of tokensOf(s.src)) if (!text.includes(tok)) missing.add(tok);
    if (!text.includes(s.result)) out.push(t("T162", `no view shows the result ${s.result} of ${show(s.src)}`, "show the evaluation of the tree as a result, in a view"));
  }
  listed(out, "T160", [...missing].map((m) => `no view shows ${m}, which is in the source`), "show the AST in a view: every number and name of the source is in it");
  if (texts[0] === texts[1]) out.push(t("T161", "the views show the same text for two different sources", "the views must follow the source: derive them from the state the run keeps"));
  play.send("source", "let a = 1\n2 +* 3");
  const errText = views.text();
  if (!/(?<!\d)2(?!\d)\D{1,24}(?<!\d)4(?!\d)/.test(errText)) out.push(t("T163", "no view shows a parse error's line and column (2 and 4 for a source whose error is on line 2, column 4)", "show the line and the column of a parse error in a view, as numbers"));
  play.send("source", play.controls.source.decl.value);
  const sourceInView = views.markups().some((m) => /<(textarea|input)\b[^>]*\bwb-control="source"/.test(m));
  return { diagnostics: out, sourceInView, shown: views.shown };
}

/**
 * The capacity gap: the boxes hold a program of a few dozen lines and the parse of it finishes inside the budget.
 * @param {Play} play @returns {string | null} why it is unmet, or null when met
 */
export function capacityGap(play) {
  const sourceMax = play.controls.source?.decl?.max ?? 256, grammarMax = play.controls.grammar?.decl?.max ?? 256;
  if (sourceMax < 2000) return `the source Control's max is ${sourceMax}, under 2,000`;
  if (grammarMax < 4000) return `the grammar Control's max is ${grammarMax}, under 4,000`;
  const grammar = play.controls.grammar.decl.value;
  const padded = `${grammar}${"# padding\n".repeat(Math.ceil((4000 - grammar.length) / 10) + 1)}`;
  if (play.send("grammar", padded).length || !play.read().grammarOk) return "a grammar of 4,000 characters was refused or not taken";
  const src = `1${"+1".repeat(999)}`;
  const started = Date.now();
  const refused = play.send("source", src);
  const r = play.read();
  play.send("grammar", grammar);
  if (refused.length) return `a source of ${src.length} characters was refused (${refused[0].code})`;
  if (!(r.parsed && r.ok && r.value === 1000)) return `a source of ${src.length} characters gave parsed ${r.parsed}, ok ${r.ok}, value ${r.value}`;
  if (Date.now() - started > 3000) return "a source of 2,000 characters took over 3 seconds";
  return null;
}
