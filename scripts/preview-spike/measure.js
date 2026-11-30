// How far a text width computed in Node is from what headless WebKit lays out. Verbs: widths, wrap, truncate,
// table, all. Spike code.

import { parseArgs } from "node:util";
import { inBrowser } from "./browser.js";
import { CORPUS, COMMON } from "./corpus.js";
import { classOf, split, truncate, width, wrap } from "./estimate.js";

/** @import { Metrics } from "./estimate.js" */

const FAMILIES = {
  menlo: "Menlo",
  "ui-monospace": "ui-monospace",
  courier: "'Courier New'",
  arial: "Arial",
  helvetica: "Helvetica",
  "system-ui": "system-ui",
};
const SIZES = [10.5, 11, 12, 15];
const WEIGHTS = [400, 700];
const PLAIN = "font-kerning:none;font-variant-ligatures:none;";

const range = (/** @type {number} */ lo, /** @type {number} */ hi) => Array.from({ length: hi - lo + 1 }, (_, i) => String.fromCodePoint(lo + i));
const ASCII = range(32, 126);
/** The characters a shipped table might hold: ASCII, Latin-1, Latin Extended-A, Greek, Cyrillic, punctuation, arrows. */
const TABLE_CHARS = [...ASCII, ...range(0xa0, 0xff).filter((c) => c !== "­"), ...range(0x100, 0x17f), ...range(0x391, 0x3c9).filter((c) => c !== "΢"), ...range(0x410, 0x44f), ..."–—‘’“”•…←↑→↓≤≥≠"];

const strings = Object.entries(CORPUS).flatMap(([category, list]) => list.map((text) => ({ category, text })));

/**
 * @param {Array<{ key: string, family: string, size: number, weight: number }>} fonts
 * @returns {Record<string, { table: Record<string, number>, scaled: Record<string, number>, plain: number[], styled: number[] }>}
 */
function measureFonts(fonts) {
  return inBrowser(`
    const span = document.createElement("span");
    span.style.cssText = "white-space:pre;position:absolute;left:0;top:0";
    document.body.append(span);
    const w = (text) => { span.textContent = text; return span.getBoundingClientRect().width; };
    const style = (f, size, extra) => { span.style.font = f.weight + " " + size + "px " + f.family; span.style.fontKerning = extra ? "none" : "auto"; span.style.fontVariantLigatures = extra ? "none" : "normal"; };
    const out = {};
    for (const f of input.fonts) {
      const tableAt = (size) => { style(f, size, true); return Object.fromEntries(input.chars.map((c) => [c, w(c.repeat(40)) / 40 / size])); };
      const table = tableAt(f.size), scaled = tableAt(1000);
      style(f, f.size, true); const plain = input.strings.map(w);
      style(f, f.size, false); const styled = input.strings.map(w);
      out[f.key] = { table, scaled, plain, styled };
    }
    return out;
  `, { fonts, chars: TABLE_CHARS, strings: strings.map((s) => s.text) });
}

const fontsFor = (/** @type {number[]} */ sizes, /** @type {number[]} */ weights) => Object.entries(FAMILIES).flatMap(([name, family]) => sizes.flatMap((size) => weights.map((weight) => ({ key: `${name} ${size} ${weight}`, name, family, size, weight }))));

/** @param {Record<string, number>} table @returns {Metrics} */
const metrics = (table) => ({ table, narrow: 1, wide: 1, emoji: 1.37 });

/**
 * The estimators compared. Each takes a string and gives px.
 * @param {{ table: Record<string, number>, scaled: Record<string, number> }} measured
 * @param {number} size
 */
function estimators(measured, size) {
  const zero = measured.table["0"];
  const ascii = (/** @type {Record<string, number>} */ t) => Object.fromEntries(ASCII.map((c) => [c, t[c]]));
  return {
    // one advance for every grapheme, two cells for a wide one: the terminal's rule
    "cells": (/** @type {string} */ s) => width(s, { table: {}, narrow: zero, wide: 2 * zero, emoji: 2 * zero }, size),
    // one advance, a wide one 1 em: what a browser's fallback font does
    "cells+1em": (/** @type {string} */ s) => width(s, { table: {}, narrow: zero, wide: 1, emoji: 1.37 }, size),
    "ascii@1000": (/** @type {string} */ s) => width(s, metrics(ascii(measured.scaled)), size),
    "table@1000": (/** @type {string} */ s) => width(s, metrics(measured.scaled), size),
    "table@size": (/** @type {string} */ s) => width(s, metrics(measured.table), size),
  };
}

const round = (/** @type {number} */ n, d = 2) => Number(n.toFixed(d));

/** @param {Array<{ est: number, real: number }>} rows */
function stats(rows) {
  if (!rows.length) return null;
  const abs = rows.map((r) => Math.abs(r.est - r.real)).sort((a, b) => a - b);
  const rel = rows.map((r) => (r.real ? Math.abs(r.est - r.real) / r.real : 0)).sort((a, b) => a - b);
  return {
    n: rows.length,
    meanPx: round(abs.reduce((a, b) => a + b, 0) / abs.length),
    p95Px: round(abs[Math.floor(0.95 * (abs.length - 1))]),
    maxPx: round(abs[abs.length - 1]),
    maxPct: round(100 * rel[rel.length - 1], 1),
    // the share the estimate calls narrower than it is by over half a pixel: text that would be clipped unannounced
    under: round(100 * rows.filter((r) => r.real - r.est > 0.5).length / rows.length, 1),
  };
}

/** The groups errors are reported over. */
const GROUPS = {
  common: (/** @type {string} */ c) => COMMON.includes(c),
  latinPunct: (/** @type {string} */ c) => c === "latin" || c === "punct",
  greekCyr: (/** @type {string} */ c) => c === "greekCyrillic",
  wide: (/** @type {string} */ c) => c === "wide",
  emoji: (/** @type {string} */ c) => c === "emoji",
  other: (/** @type {string} */ c) => c === "other",
};

function widths(/** @type {boolean} */ detail) {
  const fonts = fontsFor(SIZES, WEIGHTS);
  const measured = measureFonts(fonts);
  /** @type {Record<string, Record<string, Record<string, Array<{ est: number, real: number }>>>>} */
  const acc = {};
  /** @type {Record<string, number>} */
  const kerning = {};
  for (const f of fonts) {
    const m = measured[f.key];
    const est = estimators(m, f.size);
    strings.forEach((s, i) => {
      if (COMMON.includes(s.category)) kerning[f.name] = Math.max(kerning[f.name] ?? 0, Math.abs(m.plain[i] - m.styled[i]));
      for (const [name, fn] of Object.entries(est)) {
        for (const [group, is] of Object.entries(GROUPS)) {
          if (is(s.category)) (((acc[f.name] ??= {})[name] ??= {})[group] ??= []).push({ est: fn(s.text), real: m.plain[i] });
        }
      }
    });
  }
  console.log(`widths: ${strings.length} strings, fonts at sizes ${SIZES.join("/")} px and weights ${WEIGHTS.join("/")}; error against WebKit with kerning and ligatures off`);
  console.log("font | estimator | group | n | mean px | p95 px | max px | max % | under by >0.5px %");
  for (const [font, byEst] of Object.entries(acc)) {
    for (const [est, byGroup] of Object.entries(byEst)) {
      for (const [group, rows] of Object.entries(byGroup)) {
        if (!detail && group !== "common") continue;
        const s = /** @type {NonNullable<ReturnType<typeof stats>>} */ (stats(rows));
        console.log([font, est, group, s.n, s.meanPx, s.p95Px, s.maxPx, s.maxPct, s.under].join(" | "));
      }
    }
  }
  console.log("\nlargest difference kerning and ligatures make on the common strings, px (any size, weight):");
  for (const [font, px] of Object.entries(kerning)) console.log(`  ${font}: ${round(px)}`);

  console.log("\nadvances at 1000 px, em (400): M, i, 0, space; and 'n' at 11 px against 1000 px");
  for (const name of Object.keys(FAMILIES)) {
    const t = measured[`${name} 11 400`];
    console.log(`  ${name}: M ${round(t.scaled.M, 5)} i ${round(t.scaled.i, 5)} 0 ${round(t.scaled["0"], 5)} space ${round(t.scaled[" "], 5)}; n at 11px ${round(t.table.n, 5)} / at 1000px ${round(t.scaled.n, 5)}`);
  }

  console.log("\nnon-ASCII graphemes in WebKit, em per grapheme (400), menlo and arial, each at 11 px and 100 px");
  const probes = ["漢", "あ", "한", "Ａ", "ｱ", "，", "👍", "👩‍👩‍👧", "🇺🇸", "⚠️", "⚠", "é", "​", "→", "✓", "─"];
  const probed = inBrowser(`
    const span = document.createElement("span"); span.style.cssText = "white-space:pre;position:absolute"; document.body.append(span);
    return input.families.flatMap((f) => [11, 100].map((size) => input.probes.map((p) => { span.style.font = "400 " + size + "px " + f; span.textContent = p; return span.getBoundingClientRect().width / size; })));
  `, { families: ["Menlo", "Arial"], probes });
  probes.forEach((p, i) => console.log(`  ${[...p].map((c) => `U+${/** @type {number} */ (c.codePointAt(0)).toString(16).toUpperCase()}`).join(" ")} ${p}: ${probed.map((/** @type {number[]} */ row) => round(row[i], 3)).join(" | ")}; class ${classOf(split(p)[0])}`));
}

const WRAP_WIDTHS = [160, 200, 240, 280, 320, 380, 440, 520];
const WRAP_FONTS = [{ name: "menlo", size: 11 }, { name: "arial", size: 12 }, { name: "system-ui", size: 12 }];

function wrapping() {
  const texts = [...CORPUS.diagnostics, ...CORPUS.wide.map((s) => `${s} ${s} ${s}`)];
  console.log(`wrap: ${texts.length} messages x ${WRAP_WIDTHS.length} widths (${WRAP_WIDTHS.join(",")} px); estimator: table@size`);
  console.log("font | cases | same line count | same break positions | counts too low | of those, Latin messages with other breaks | Node lines wider than the box when WebKit draws them unwrapped");
  for (const { name, size } of WRAP_FONTS) {
    const family = FAMILIES[/** @type {keyof typeof FAMILIES} */ (name)];
    const key = `${name} ${size} 400`;
    const table = measureFonts([{ key, family, size, weight: 400 }])[key].table;
    const cases = texts.flatMap((text) => WRAP_WIDTHS.map((box) => ({ text, box })));
    const real = inBrowser(`
      return input.cases.map(({ text, box }) => {
        const div = document.createElement("div");
        div.style.cssText = "width:" + box + "px;white-space:pre-wrap;overflow-wrap:anywhere;font:400 " + input.size + "px/16px " + input.family + ";" + input.plain;
        div.textContent = text; document.body.append(div);
        const node = div.firstChild, r = document.createRange(), lines = [];
        let top = null;
        const seg = new Intl.Segmenter("en", { granularity: "grapheme" });
        for (const { segment, index } of seg.segment(text)) {
          r.setStart(node, index); r.setEnd(node, index + segment.length);
          const rect = r.getClientRects()[0];
          if (segment !== " " && rect && (top === null || rect.top > top + 8)) { lines.push(""); top = rect.top; }
          lines[lines.length - 1] += segment;
        }
        const height = div.getBoundingClientRect().height; div.remove();
        return { count: Math.round(height / 16), lines: lines.map((l) => l.trimEnd()) };
      });
    `, { cases, family, size, plain: PLAIN });
    let counts = 0, same = 0, low = 0, latinOther = 0;
    /** @type {Array<{ text: string, box: number }>} */
    const drawn = [];
    /** @type {string[]} */
    const misses = [];
    cases.forEach((c, i) => {
      const lines = wrap(c.text, metrics(table), size, c.box).map((l) => l.trimEnd());
      if (lines.length === real[i].count) counts++;
      if (lines.length < real[i].count) low++;
      for (const line of lines) drawn.push({ text: line, box: c.box });
      if (JSON.stringify(lines) === JSON.stringify(real[i].lines)) { same++; return; }
      if (CORPUS.diagnostics.includes(c.text)) latinOther++;
      if (misses.length < 3) misses.push(`    box ${c.box}: node ${JSON.stringify(lines)}\n             web  ${JSON.stringify(real[i].lines)}`);
    });
    const over = inBrowser(`
      const span = document.createElement("span"); span.style.cssText = "white-space:pre;position:absolute;font:400 " + input.size + "px " + input.family + ";" + input.plain; document.body.append(span);
      return input.drawn.map((d) => { span.textContent = d.text; return span.getBoundingClientRect().width - d.box; });
    `, { drawn, family, size, plain: PLAIN });
    const wider = over.filter((/** @type {number} */ o) => o > 0.5).length;
    console.log(`${name} ${size} | ${cases.length} | ${counts} | ${same} | ${low} | ${latinOther} of ${CORPUS.diagnostics.length * WRAP_WIDTHS.length} | ${wider} of ${drawn.length}`);
    for (const m of misses) console.log(m);
  }
}

function truncation() {
  const boxes = [40, 60, 80, 120, 160, 240, 320];
  const fonts = fontsFor([11, 12], [400]);
  const measured = measureFonts(fonts);
  const texts = strings.filter((s) => COMMON.includes(s.category));
  console.log(`truncate: ${texts.length} strings x ${boxes.length} box widths (${boxes.join(",")} px), 11 and 12 px; "wrong" = Node and WebKit disagree on whether the text is clipped`);
  console.log("font | estimator | cases | wrong | said fits but clipped | wrong with |margin| over 2 px | cut text clipped again by WebKit");
  /** @type {Array<{ text: string, family: string, size: number, box: number }>} */
  const cuts = [];
  /** @type {Record<string, { cases: number, wrong: number, silent: number, far: number, first: number, last: number }>} */
  const rows = {};
  for (const f of fonts) {
    const m = measured[f.key];
    const est = estimators(m, f.size);
    for (const name of /** @type {const} */ (["cells+1em", "table@1000", "table@size"])) {
      if (name === "cells+1em" && !["menlo", "ui-monospace", "courier"].includes(f.name)) continue;
      const row = (rows[`${f.name} | ${name}`] ??= { cases: 0, wrong: 0, silent: 0, far: 0, first: cuts.length, last: cuts.length });
      strings.forEach((s, i) => {
        if (!COMMON.includes(s.category)) return;
        for (const box of boxes) {
          row.cases++;
          const e = est[name](s.text), r = m.plain[i];
          const wrong = (e > box + 1e-6) !== (r > box + 1e-6);
          if (wrong) row.wrong++;
          if (wrong && r > box) row.silent++;
          if (wrong && Math.abs(r - box) > 2) row.far++;
        }
      });
      if (name === "table@size") {
        row.first = cuts.length;
        for (const s of texts) for (const box of boxes) {
          const t = truncate(s.text, metrics(m.table), f.size, box);
          if (t.clipped) cuts.push({ text: t.text, family: f.family, size: f.size, box });
        }
        row.last = cuts.length;
      }
    }
  }
  const over = inBrowser(`
    const span = document.createElement("span"); span.style.cssText = "white-space:pre;position:absolute"; document.body.append(span);
    return input.cuts.map((c) => { span.style.font = "400 " + c.size + "px " + c.family; span.style.fontKerning = "none"; span.style.fontVariantLigatures = "none"; span.textContent = c.text; return span.getBoundingClientRect().width - c.box; });
  `, { cuts });
  for (const [name, r] of Object.entries(rows)) {
    const mine = over.slice(r.first, r.last);
    const again = mine.length ? `${mine.filter((/** @type {number} */ o) => o > 0.5).length}/${mine.length} (worst ${round(Math.max(...mine))} px)` : "-";
    console.log(`${name} | ${r.cases} | ${r.wrong} | ${r.silent} | ${r.far} | ${again}`);
  }
}

/** What a shipped width table costs. */
function table() {
  const measured = measureFonts([{ key: "a", family: "Arial", size: 1000, weight: 400 }, { key: "b", family: "Arial", size: 1000, weight: 700 }]);
  for (const [label, chars] of /** @type {Array<[string, string[]]>} */ ([["ASCII", ASCII], ["Latin, Greek, Cyrillic, punctuation", TABLE_CHARS]])) {
    // Arial's advances are units of 1/2048 em: one integer per character
    const json = JSON.stringify({ chars: chars.join(""), units: [measured.a, measured.b].map((m) => chars.map((c) => Math.round(m.table[c] * 2048))) });
    console.log(`${label}: ${chars.length} characters, Arial regular and bold as integers: ${Buffer.byteLength(json)} bytes of JSON`);
  }
  for (const [c, units] of /** @type {Array<[string, number]>} */ ([["a", 1139], [" ", 569], ["M", 1706]])) console.log(`  check '${c}': measured ${round(measured.a.table[c] * 2048, 1)} units, Arial's hmtx has ${units}`);
}

const { values, positionals } = parseArgs({ options: { detail: { type: "boolean", default: false } }, allowPositionals: true });
const VERBS = { widths: () => widths(values.detail), wrap: wrapping, truncate: truncation, table };
const verb = positionals[0] ?? "all";
const run = verb === "all" ? Object.values(VERBS) : [VERBS[/** @type {keyof typeof VERBS} */ (verb)]];
if (!run[0]) { console.error(`usage: node scripts/preview-spike/measure.js [${Object.keys(VERBS).join("|")}|all] [--detail]`); process.exit(2); }
for (const step of run) { step(); console.log(); }
