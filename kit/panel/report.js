// The text form of an inspected panel: the tree, the errors and the problems, kept short. Siblings that differ only
// in data print once with a count, and a fault repeated across them is one line.

import { DATA, canonical, hidden, repeats, shapes, every } from "./tree.js";

/** @import { Box, Diagnostic, Inspected } from "./panel.js" */

const brief = (/** @type {unknown} */ v) => JSON.stringify(v);
const more = (/** @type {number} */ count) => (count > 1 ? ` and ${count - 1} more like it` : "");
const at = (/** @type {Box} */ box) => `${Math.round(box.x)},${Math.round(box.y)}`;

/** One box's line. @param {Box} box */
function describe(box) {
  const { props } = box;
  const parts = [`${box.type} ${at(box)} ${Math.round(box.w)}x${Math.round(box.h)}`];
  if (box.type === "text") parts.push(brief(props.wrap ? box.text : box.lines?.[0]?.text ?? ""));
  if (box.type === "button") parts.push(brief(box.lines?.[0]?.text ?? ""));
  for (const [name, value] of Object.entries(props)) {
    if (name === "width" || name === "height") continue;
    // A string from data, a key, must not break the line.
    const shown = name === "columns" ? (box.columns ?? []).join(",") : typeof value === "string" && !/[\r\n]/.test(value) ? value : brief(value);
    parts.push(value === true ? name : `${name}=${shown}`);
  }
  if (box.content !== undefined) parts.push(`(content ${Math.round(box.content)} high)`);
  return parts.join(" ");
}

/** @param {Box} box @param {string} indent @param {Map<Box, Box>} gone @param {Box | undefined} parent @param {(box: Box) => number} shape @returns {string[]} */
function drawn(box, indent, gone, parent, shape) {
  const mark = gone.has(box) && !(parent && gone.has(parent)) ? " (scrolled out of sight)" : "";
  const out = [indent + describe(box) + mark];
  if (box.type === "text" && box.props.wrap) out.push(...(box.lines ?? []).map((l) => `${indent}  | ${l.text}`));
  const same = repeats(box, shape);
  box.children.forEach((child, i) => {
    const members = same.get(child);
    if (members && members[0] !== child) return;
    if (box.type === "tabs") out.push(`${indent}  tab ${brief(box.props.labels?.[i] ?? "")}`);
    out.push(...drawn(child, indent + (box.type === "tabs" ? "    " : "  "), gone, box, shape));
    if (members) {
      const last = members[members.length - 1];
      const unseen = members.filter((m) => gone.has(m)).length;
      out.push(`${indent}  … ${members.length - 1} more like ${child.path}, the last at ${at(last)}${unseen ? `; ${unseen} of ${members.length} scrolled out of sight` : ""}`);
    }
  });
  return out;
}

/** The errors, one that repeats across like boxes counted. @param {Box} root @param {Diagnostic[]} diagnostics */
function errors(root, diagnostics) {
  const paths = canonical(root);
  const boxes = new Map(every(root).map((b) => [b.path, b]));
  /** @type {Map<string, Diagnostic[]>} */
  const found = new Map();
  for (const d of diagnostics) {
    const box = boxes.get(d.path);
    // Data in a message (after ": ", or a number) does not make it a different mistake.
    const key = `${d.code} ${(box && paths.get(box)) ?? d.path} ${d.fix} ${d.message.replace(/: .*$/s, "").replace(/-?\d+(\.\d+)?/g, "#")}`;
    found.set(key, [...(found.get(key) ?? []), d]);
  }
  return [...found.values()].flatMap(([d, ...rest]) => [`  ${d.code} ${d.path}${more(rest.length + 1)}  ${d.message}`, `    fix: ${d.fix}`]);
}

/**
 * The lines of a preview, and whether there is nothing to fix.
 * @param {Inspected} inspected
 * @returns {{ lines: string[], clean: boolean }}
 */
export function report({ root, diagnostics, problems }) {
  const lines = drawn(root, "", hidden(root), undefined, shapes(DATA));
  if (diagnostics.length) lines.push("errors:", ...errors(root, diagnostics));
  lines.push(problems.length ? "problems:" : "problems: none");
  for (const p of problems) {
    lines.push(`  ${p.number} ${p.kind}  ${p.path}${more(p.paths.length)}  ${p.detail}${p.unseen ? " (scrolled out of sight)" : ""}`, `    fix: ${p.fix}`);
  }
  return { lines, clean: !diagnostics.length && !problems.length };
}
