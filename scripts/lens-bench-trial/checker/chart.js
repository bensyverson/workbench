// What makes a view's markup an x/y chart, read from the markup alone (the kit has no chart view, so a package draws
// its own SVG). The test is structural: data, axes and labels. That the chart is the right chart is for a person.

import { parseMarkup, walkMarkup } from "../../../kit/view/index.js";

/** The least points one series (or one scatter) must have to be a chart and not a mark. */
export const CHART_MIN_POINTS = 8;
/** The least axis-like elements (lines, frames, further paths) beside the data. */
export const CHART_MIN_AXES = 2;
/** The least non-empty text elements: two axis titles and a tick or a unit at least. */
export const CHART_MIN_LABELS = 3;

const NUMBER = /-?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gi;

/** How many coordinate pairs a `points` or `d` attribute holds. @param {string | undefined} text */
const pairs = (text) => Math.floor((text?.match(NUMBER)?.length ?? 0) / 2);

/** The text under a node, all of it. @param {any} node @returns {string} */
const textUnder = (node) => (typeof node === "string" ? node : node.children.map(textUnder).join(""));

/**
 * @typedef {{ svg: boolean, points: number, axes: number, labels: number }} ChartFacts
 * `points` is the longest polyline or path (in coordinate pairs), or the circles when they are more; `axes` the
 * lines, rects and further polylines and paths; `labels` the text elements with something in them.
 */

/**
 * The facts of a view's markup, or null when it is not well formed.
 * @param {string} markup
 * @returns {ChartFacts | null}
 */
export function chartFacts(markup) {
  const parsed = parseMarkup(markup);
  if (!parsed.ok) return null;
  let svg = false, circles = 0, lines = 0, labels = 0;
  /** @type {number[]} */
  const series = [];
  walkMarkup(parsed.nodes, (node) => {
    switch (node.tag) {
      case "svg": svg = true; break;
      case "circle": circles++; break;
      case "line": case "rect": lines++; break;
      case "polyline": case "polygon": series.push(pairs(node.attrs.points)); break;
      case "path": series.push(pairs(node.attrs.d)); break;
      case "text": if (textUnder(node).trim() !== "") labels++; break;
      default:
    }
  });
  const longest = Math.max(0, ...series);
  const rest = series.length - (series.length ? 1 : 0);
  return { svg, points: Math.max(longest, circles), axes: lines + rest, labels };
}

/**
 * Why markup is no x/y chart, as one sentence each; none when it is one.
 * @param {ChartFacts | null} facts
 * @returns {{ points: string | null, axes: string | null }}  `points` is the T215 reason, `axes` the T216 one
 */
export function chartProblems(facts) {
  if (!facts?.svg) return { points: "its markup holds no <svg>", axes: null };
  const points = facts.points < CHART_MIN_POINTS ? `its longest series has ${facts.points} points and the least is ${CHART_MIN_POINTS}` : null;
  const need = [];
  if (facts.axes < CHART_MIN_AXES) need.push(`${facts.axes} axis elements (lines, rects or further paths) beside the data, the least is ${CHART_MIN_AXES}`);
  if (facts.labels < CHART_MIN_LABELS) need.push(`${facts.labels} text labels, the least is ${CHART_MIN_LABELS}`);
  return { points, axes: need.length ? need.join("; ") : null };
}
