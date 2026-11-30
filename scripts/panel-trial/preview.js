// Prints a panel file's preview states: errors, the tree with each box's place, then the problems. Trial code.
// Exit 0 when every state is clean, 1 when there are errors or problems, 2 for a wrong command.

import { basename, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { solve } from "./solve.js";
import { UiNode, ui } from "./ui.js";

const USAGE = "usage: check.sh <panel file> [--state <name>] [--size <w>x<h>]";

/** @typedef {import("./solve.js").Box} Box */
/** @typedef {{ code: string, path: string, message: string, fix: string }} Diagnostic */

/** @returns {never} */
function usage(/** @type {string} */ why) {
  console.error(`${why}\n${USAGE}`);
  process.exit(2);
}

/** @returns {never} */
function stop(/** @type {string} */ code, /** @type {string} */ message, /** @type {string} */ fix) {
  console.log(`errors:\n  ${code} ${message}\n    fix: ${fix}`);
  process.exit(1);
}

const isRecord = (/** @type {unknown} */ v) => typeof v === "object" && v !== null && !Array.isArray(v);

/** @template T @param {T} value @returns {T} */
function freeze(value) {
  if (typeof value === "object" && value !== null) {
    Object.values(value).forEach(freeze);
    Object.freeze(value);
  }
  return value;
}

const brief = (/** @type {unknown} */ v) => JSON.stringify(v);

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

/** @param {Box} box @param {string} indent @returns {string[]} */
function drawn(box, indent) {
  const out = [indent + describe(box)];
  if (box.type === "text" && box.node.props.wrap) out.push(...(box.lines ?? []).map((l) => `${indent}  | ${l}`));
  box.children.forEach((child, i) => {
    if (box.type === "tabs") out.push(`${indent}  tab ${brief(box.node.props.labels?.[i] ?? "")}`);
    out.push(...drawn(child, indent + (box.type === "tabs" ? "    " : "  ")));
  });
  return out;
}

/** @param {Box} box @returns {Diagnostic[]} */
const mistakes = (box) => [...box.node.issues.map((i) => ({ ...i, path: box.path })), ...box.children.flatMap(mistakes)];

/** @param {Diagnostic[]} list */
const errorLines = (list) => ["errors:", ...list.flatMap((d) => [`  ${d.code} ${d.path}  ${d.message}`, `    fix: ${d.fix}`])];

/** The place in the panel file an error came from. @param {unknown} error @param {string} file */
function where(error, file) {
  const stack = error instanceof Error ? error.stack ?? "" : "";
  const line = stack.split("\n").find((l) => l.includes(`/${basename(file)}:`));
  return /([^/\\\s(]+:\d+:\d+)/.exec(line ?? "")?.[1] ?? "layout";
}

/**
 * @param {string} file
 * @param {(snapshot: unknown, kit: typeof ui) => unknown} layout
 * @param {unknown} snapshot
 * @param {{ width: number, height: number }} cell
 */
function state(file, layout, snapshot, cell) {
  const run = () => layout(freeze(structuredClone(snapshot)), ui);
  let first, second;
  try {
    first = run();
    second = run();
  } catch (error) {
    const message = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
    return { lines: errorLines([{ code: "L001", path: where(error, file),message: `layout threw ${message}`, fix: "make layout work on this snapshot, and do not change the snapshot" }]), clean: false };
  }
  if (!(first instanceof UiNode)) {
    return { lines: errorLines([{ code: "L002", path: "layout", message: "layout did not return a ui node", fix: "return one node, such as ui.col({}, …)" }]), clean: false };
  }
  const { root, problems } = solve(first, cell);
  const errors = mistakes(root);
  if (brief(first) !== brief(second)) {
    errors.push({ code: "L003", path: "layout", message: "layout gave two trees for one snapshot", fix: "use only the snapshot: no clock, no random numbers, no variable kept outside layout" });
  }
  const lines = drawn(root, "");
  if (errors.length) lines.push(...errorLines(errors));
  lines.push(problems.length ? "problems:" : "problems: none");
  lines.push(...problems.map((p, i) => `  ${i + 1} ${p.kind}  ${p.path}  ${p.detail}`));
  return { lines, clean: !errors.length && !problems.length };
}

async function main() {
  const { values, positionals } = (() => {
    try {
      return parseArgs({ allowPositionals: true, options: { state: { type: "string" }, size: { type: "string" }, help: { type: "boolean", short: "h" } } });
    } catch (error) {
      return usage(error instanceof Error ? error.message : String(error));
    }
  })();
  if (values.help) return console.log(USAGE);
  if (positionals.length !== 1) usage("name one panel file");
  const size = values.size === undefined ? undefined : /^(\d+)x(\d+)$/.exec(values.size);
  if (size === null) usage(`--size is <w>x<h>, not ${values.size}`);

  const file = positionals[0];
  const module = await import(pathToFileURL(resolve(file)).href).catch((error) =>
    stop("L011", `${file} did not load: ${error.message}`, "export function layout(snapshot, ui) and export const previews from one JavaScript module"));
  const { layout, previews } = module;
  if (typeof layout !== "function") stop("L011", `${file} exports no layout function`, "export function layout(snapshot, ui) { … }");
  if (!isRecord(previews) || !Object.keys(previews).length) {
    stop("L012", `${file} exports no previews`, "export const previews = { <name>: { size: [<w>, <h>], snapshot: <snapshot> } };");
  }
  const names = values.state === undefined ? Object.keys(previews) : [values.state];

  let clean = true;
  for (const name of names) {
    const preview = Object.hasOwn(previews, name) ? previews[name] : undefined;
    if (!preview) usage(`no preview state "${name}"; the file has ${Object.keys(previews).join(", ")}`);
    const given = size ? [Number(size[1]), Number(size[2])] : preview.size;
    if (!Array.isArray(given) || given.length !== 2 || !given.every((n) => Number.isInteger(n) && n > 0) || !("snapshot" in preview)) {
      stop("L012", `preview "${name}" needs a size and a snapshot`, "{ size: [<w>, <h>], snapshot: <snapshot> }, both sizes whole numbers of pixels above 0");
    }
    const [width, height] = given;
    console.log(`${file} · state ${name} · ${width}x${height}`);
    let result;
    try {
      result = state(file, layout, preview.snapshot, { width, height });
    } catch (error) {
      result = { lines: errorLines([{ code: "L000", path: "preview", message: `the preview tool failed: ${error instanceof Error ? error.stack : error}`, fix: "this is a fault in the tool; report it" }]), clean: false };
    }
    console.log(`${result.lines.join("\n")}\n`);
    clean &&= result.clean;
  }
  process.exitCode = clean ? 0 : 1;
}

await main();
