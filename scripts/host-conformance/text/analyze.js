// What a browser's widths say about the bound: the strings it draws wider than the bound (the failures, each naming string,
// class, both widths) and the slack (bound minus browser) per class. Pure, so a fake browser can test it.

import { family } from "./corpus.js";

/** A f32 width the page sends back may sit a hair over the f64 it was rounded from; nothing real is this small. */
export const EPSILON = 1e-3;

/**
 * @typedef {object} Row one string's widths
 * @property {string} cls
 * @property {string} text
 * @property {number} bound Monospace.width, whole px (rounded up), from wb
 * @property {number} browser the canvas's width, CSS px
 */

/** @param {number} n */ const px = (n) => (Math.round(n * 100) / 100).toString();

/**
 * @param {readonly { cls: string, text: string }[]} samples
 * @param {readonly number[]} bounds
 * @param {readonly number[]} browser
 * @returns {Row[]}
 */
export function rows(samples, bounds, browser) {
  if (bounds.length !== samples.length || browser.length !== samples.length) throw new Error(`rows: ${samples.length} strings, ${bounds.length} bounds, ${browser.length} browser widths`);
  return samples.map((s, i) => ({ cls: s.cls, text: s.text, bound: bounds[i], browser: browser[i] }));
}

/** The rows the browser draws wider than the bound. @param {readonly Row[]} all */
export function failures(all) {
  return all.filter((r) => !(r.browser <= r.bound + EPSILON));
}

/**
 * One line naming everything the brief asks of a failure.
 * @param {Row} r
 * @param {string} engine
 * @param {string} face the family the browser resolved
 */
export function describe(r, engine, face) {
  const chars = [...r.text].slice(0, 12).map((c) => "U+" + c.codePointAt(0)?.toString(16).toUpperCase().padStart(4, "0")).join(" ");
  return `${JSON.stringify(r.text.length > 40 ? r.text.slice(0, 40) + "..." : r.text)} (${r.cls}; ${chars}) in ${engine} on ${face}: the browser draws ${px(r.browser)} px, the bound says ${r.bound} px (${px(r.browser - r.bound)} px too narrow)`;
}

/**
 * @typedef {object} ClassSlack
 * @property {string} family the class family (`ascii`, `greek`, ...)
 * @property {number} n strings
 * @property {number} failed strings wider than their bound
 * @property {number} worst least slack (bound minus browser), px: negative where the bound is too narrow
 * @property {number} median median slack, px
 * @property {number} ratio the largest browser/bound over the class (1 is the edge of the bound; above 1 it is too narrow)
 */

/**
 * Slack per class family, in the order the families first appear.
 * @param {readonly Row[]} all
 * @returns {ClassSlack[]}
 */
export function slackByClass(all) {
  /** @type {Map<string, Row[]>} */
  const groups = new Map();
  for (const r of all) groups.set(family(r.cls), [...(groups.get(family(r.cls)) ?? []), r]);
  return [...groups].map(([name, rs]) => {
    const slack = rs.map((r) => r.bound - r.browser).sort((a, b) => a - b);
    return {
      family: name,
      n: rs.length,
      failed: failures(rs).length,
      worst: slack[0],
      median: slack[Math.floor(slack.length / 2)],
      ratio: Math.max(...rs.map((r) => (r.bound > 0 ? r.browser / r.bound : r.browser > 0 ? Infinity : 0))),
    };
  });
}

/**
 * The table the test prints: one line per class family.
 * @param {readonly ClassSlack[]} table
 * @returns {string[]}
 */
export function slackLines(table) {
  const head = ["class".padEnd(26), "n".padStart(5), "failed".padStart(7), "worst slack".padStart(12), "median slack".padStart(13), "max browser/bound".padStart(18)].join(" ");
  return [
    head,
    ...table.map((c) => [c.family.padEnd(26), String(c.n).padStart(5), String(c.failed).padStart(7), px(c.worst).padStart(12), px(c.median).padStart(13), c.ratio.toFixed(3).padStart(18)].join(" ")),
  ];
}
