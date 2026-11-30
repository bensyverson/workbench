// The text form of a solved panel: the tree, the errors and the problems, kept short. Siblings that differ only
// in data print once with a count, and a fault repeated across them is one line. Trial code.

/** @typedef {import("./layout.js").Box} Box */
/** @typedef {import("./problems.js").Problem} Problem */
/** @typedef {{ code: string, path: string, message: string, fix: string }} Diagnostic */
/** @typedef {{ number: number, path: string, boxes: Box[], worst: Problem }} Group  one line of the problems */

/** How many siblings of one shape it takes before only the first prints: a few buttons stay readable. */
const COLLAPSE = 4;
/** Props that hold a box's data rather than its look. */
const DATA = ["key", "value", "min", "max", "step"];
/** Props that change how a box looks and not where it goes, so not what is wrong with it. */
const LOOKS = ["color", "background", "tone", "bold", "line", "disabled"];

const brief = (/** @type {unknown} */ v) => JSON.stringify(v);

/**
 * A node apart from its data: what two siblings must share to print as one.
 * @param {import("./ui.js").UiNode} node
 * @param {string[]} ignore
 * @returns {string}
 */
function shape(node, ignore) {
  const props = Object.entries(node.props).filter(([name]) => !ignore.includes(name))
    .map(([name, value]) => (name === "send" ? [name, Object.keys(/** @type {object} */ (value)).sort()] : [name, value]))
    .sort(([a], [b]) => String(a).localeCompare(String(b)));
  const each = (/** @type {import("./ui.js").UiNode} */ c) => shape(c, ignore);
  const children = node.type === "gridRow" ? node.cells.map((c) => (c ? each(c) : null)) : node.children.map(each);
  return brief([node.type, props, children]);
}

/** A box's children of one shape, where there are enough to collapse them; tabs keep every child. @param {Box} box @param {string[]} [ignore] */
function repeats(box, ignore = DATA) {
  /** @type {Map<string, Box[]>} */
  const alike = new Map();
  if (box.type !== "tabs") {
    for (const c of box.children) {
      const key = shape(c.node, ignore);
      alike.set(key, [...(alike.get(key) ?? []), c]);
    }
  }
  /** @type {Map<Box, Box[]>} */
  const of = new Map();
  for (const members of alike.values()) if (members.length >= COLLAPSE) for (const m of members) of.set(m, members);
  return of;
}

/** @param {Box} root @param {string[]} [ignore] @returns {Map<Box, string>} each box's path with every repeated sibling read as the first */
function canonical(root, ignore) {
  /** @type {Map<Box, string>} */
  const paths = new Map([[root, root.path]]);
  const walk = (/** @type {Box} */ box) => {
    const same = repeats(box, ignore);
    for (const c of box.children) {
      const first = same.get(c)?.[0] ?? c;
      paths.set(c, `${paths.get(box)}${first.path.slice(box.path.length)}`);
      walk(c);
    }
  };
  walk(root);
  return paths;
}

/**
 * The boxes wholly below the bottom of a box that scrolls, each with the scrolling box that hides it.
 * @param {Box} root
 * @returns {Map<Box, Box>}
 */
export function hidden(root) {
  /** @type {Map<Box, Box>} */
  const out = new Map();
  const walk = (/** @type {Box} */ box, /** @type {Box | undefined} */ scroller) => {
    if (scroller && box.y >= scroller.y + scroller.h) out.set(box, scroller);
    const tighter = box.node.props.scroll && (!scroller || box.y + box.h < scroller.y + scroller.h) ? box : scroller;
    for (const c of box.children) walk(c, tighter);
  };
  walk(root, undefined);
  return out;
}

/**
 * Problems of one kind at one place in repeated boxes become one group, numbered as printed.
 * @param {Box} root
 * @param {Problem[]} problems
 * @returns {Group[]}
 */
export function group(root, problems) {
  const paths = canonical(root, [...DATA, ...LOOKS]);
  /** @type {Map<string, Problem[]>} */
  const found = new Map();
  for (const p of problems) {
    const key = `${p.kind} ${p.axis ?? ""} ${paths.get(p.box)}`;
    found.set(key, [...(found.get(key) ?? []), p]);
  }
  return [...found.values()].map((list, i) => {
    const worst = list.reduce((a, b) => (b.excess > a.excess ? b : a));
    return { number: i + 1, path: worst.path, boxes: [...new Set(list.map((p) => p.box))], worst };
  });
}

const more = (/** @type {number} */ count) => (count > 1 ? ` and ${count - 1} more like it` : "");

/** @param {Box} box */
function describe(box) {
  const { props, text } = box.node;
  const parts = [`${box.type} ${Math.round(box.x)},${Math.round(box.y)} ${Math.round(box.w)}x${Math.round(box.h)}`];
  if (box.type === "text") parts.push(brief(props.wrap ? text : box.lines?.[0] ?? ""));
  if (box.type === "button") parts.push(brief(box.lines?.[0] ?? ""));
  for (const [name, value] of Object.entries(props)) {
    if (name === "width" || name === "height") continue;
    parts.push(value === true ? name : `${name}=${typeof value === "string" ? value : brief(value)}`);
  }
  if (props.scroll) {
    const pad = Array.isArray(props.pad) ? props.pad[0] : props.pad ?? 0;
    const bottom = box.children.reduce((low, c) => Math.max(low, c.y + c.h + pad), box.y);
    parts.push(`(content ${Math.round(bottom - box.y)} high)`);
  }
  return parts.join(" ");
}

/** @param {Box} box @param {string} indent @param {Map<Box, Box>} gone @returns {string[]} */
function drawn(box, indent, gone) {
  const mark = gone.has(box) && !(box.parent && gone.has(box.parent)) ? " (scrolled out of sight)" : "";
  const out = [indent + describe(box) + mark];
  if (box.type === "text" && box.node.props.wrap) out.push(...(box.lines ?? []).map((l) => `${indent}  | ${l}`));
  const same = repeats(box);
  box.children.forEach((child, i) => {
    const members = same.get(child);
    if (members && members[0] !== child) return;
    if (box.type === "tabs") out.push(`${indent}  tab ${brief(box.node.props.labels?.[i] ?? "")}`);
    out.push(...drawn(child, indent + (box.type === "tabs" ? "    " : "  "), gone));
    if (members) {
      const last = members[members.length - 1];
      const unseen = members.filter((m) => gone.has(m)).length;
      out.push(`${indent}  … ${members.length - 1} more like ${child.path}, the last at ${Math.round(last.x)},${Math.round(last.y)}${unseen ? `; ${unseen} of ${members.length} scrolled out of sight` : ""}`);
    }
  });
  return out;
}

/** Mistakes recorded on the nodes, a repeated one counted. @param {Box} root @returns {Diagnostic[]} */
function mistakes(root) {
  const paths = canonical(root);
  /** @type {Map<string, Diagnostic[]>} */
  const found = new Map();
  const walk = (/** @type {Box} */ box) => {
    for (const issue of box.node.issues) {
      // Data in a message (after ": ", or a number) does not make it a different mistake.
      const key = `${issue.code} ${paths.get(box)} ${issue.fix} ${issue.message.replace(/: .*$/s, "").replace(/-?\d+(\.\d+)?/g, "#")}`;
      found.set(key, [...(found.get(key) ?? []), { ...issue, path: box.path }]);
    }
    box.children.forEach(walk);
  };
  walk(root);
  return [...found.values()].map((list) => ({ ...list[0], path: `${list[0].path}${more(list.length)}` }));
}

/** @param {Diagnostic[]} list */
export const errorLines = (list) => ["errors:", ...list.flatMap((d) => [`  ${d.code} ${d.path}  ${d.message}`, `    fix: ${d.fix}`])];

/**
 * @param {Box} root
 * @param {Problem[]} problems
 * @param {Diagnostic[]} [others]  errors that belong to no node
 * @returns {{ lines: string[], clean: boolean }}
 */
export function report(root, problems, others = []) {
  const gone = hidden(root);
  const lines = drawn(root, "", gone);
  const errors = [...mistakes(root), ...others];
  if (errors.length) lines.push(...errorLines(errors));
  lines.push(problems.length ? "problems:" : "problems: none");
  for (const g of group(root, problems)) {
    const unseen = g.boxes.every((b) => gone.has(b)) ? " (scrolled out of sight)" : "";
    lines.push(`  ${g.number} ${g.worst.kind}  ${g.path}${more(g.boxes.length)}  ${g.worst.detail}${unseen}`, `    fix: ${g.worst.fix}`);
  }
  return { lines, clean: !errors.length && !problems.length };
}
