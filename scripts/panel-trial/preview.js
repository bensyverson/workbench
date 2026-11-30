// Prints a panel file's preview states: the tree with each box's place, the errors, then the problems; with
// --png, writes pictures of them too. Trial code.
// Exit 0 when every state is clean, 1 when there are errors or problems, 2 for a wrong command.

import { writeFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { deflated, png, scanlines } from "../preview-spike/png.js";
import { pictures } from "./picture.js";
import { errorLines, report } from "./report.js";
import { solve } from "./solve.js";
import { UiNode, ui } from "./ui.js";

const USAGE = "usage: check.sh <panel file> [--state <name>] [--size <w>x<h>] [--png <file>.png]";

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
 * @returns {{ lines: string[], clean: boolean, solved?: { root: import("./solve.js").Box, problems: import("./solve.js").Problem[] } }}
 */
function state(file, layout, snapshot, cell) {
  const run = () => layout(freeze(structuredClone(snapshot)), ui);
  let first, second;
  try {
    first = run();
    second = run();
  } catch (error) {
    const message = error instanceof Error ? `${error.name}: ${error.message}` : String(error);
    return { lines: errorLines([{ code: "L001", path: where(error, file), message: `layout threw ${message}`, fix: "make layout work on this snapshot, and do not change the snapshot" }]), clean: false };
  }
  if (!(first instanceof UiNode)) {
    return { lines: errorLines([{ code: "L002", path: "layout", message: "layout did not return a ui node", fix: "return one node, such as ui.col({}, …)" }]), clean: false };
  }
  const { root, problems } = solve(first, cell);
  const impure = JSON.stringify(first) === JSON.stringify(second) ? [] : [{ code: "L003", path: "layout", message: "layout gave two trees for one snapshot", fix: "use only the snapshot: no clock, no random numbers, no variable kept outside layout" }];
  return { ...report(root, problems, impure), solved: { root, problems } };
}

/** A name for each state that can be part of a file's name, no two alike. @param {string[]} names */
function safe(names) {
  /** @type {string[]} */
  const out = [];
  for (const name of names) {
    const base = name.replace(/[^\p{L}\p{N}_-]+/gu, "_");
    let next = base;
    for (let i = 2; out.includes(next); i++) next = `${base}-${i}`;
    out.push(next);
  }
  return out;
}

/**
 * Writes a state's pictures beside `file`: <stem>[.<state>][.tab<n>].png.
 * @param {string} file
 * @param {string | undefined} state  left out of the name when only one state is drawn
 * @param {Parameters<typeof pictures>} solved
 * @returns {Promise<string[]>} a line for each file
 */
async function write(file, state, ...solved) {
  const stem = file.slice(0, -".png".length);
  const lines = [];
  for (const { suffix, image, numbers } of pictures(...solved)) {
    const name = [stem, state, suffix].filter(Boolean).join(".") + ".png";
    writeFileSync(name, png(image, await deflated(scanlines(image))));
    lines.push(`picture: ${name}${numbers.length ? `  (problems ${numbers.join(", ")})` : ""}`);
  }
  return lines;
}

async function main() {
  const { values, positionals } = (() => {
    try {
      return parseArgs({ allowPositionals: true, options: { state: { type: "string" }, size: { type: "string" }, png: { type: "string" }, help: { type: "boolean", short: "h" } } });
    } catch (error) {
      return usage(error instanceof Error ? error.message : String(error));
    }
  })();
  if (values.help) return console.log(USAGE);
  if (positionals.length !== 1) usage("name one panel file");
  const size = values.size === undefined ? undefined : /^(\d+)x(\d+)$/.exec(values.size);
  if (size === null) usage(`--size is <w>x<h>, not ${values.size}`);
  if (values.png !== undefined && !values.png.endsWith(".png")) usage(`--png names a .png file, not ${values.png}`);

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
  const parts = safe(names);
  for (const [i, name] of names.entries()) {
    const preview = Object.hasOwn(previews, name) ? previews[name] : undefined;
    if (!preview) usage(`no preview state "${name}"; the file has ${Object.keys(previews).join(", ")}`);
    const given = size ? [Number(size[1]), Number(size[2])] : preview.size;
    if (!Array.isArray(given) || given.length !== 2 || !given.every((n) => Number.isInteger(n) && n > 0) || !("snapshot" in preview)) {
      stop("L012", `preview "${name}" needs a size and a snapshot`, "{ size: [<w>, <h>], snapshot: <snapshot> }, both sizes whole numbers of pixels above 0");
    }
    const [width, height] = given;
    console.log(`${file} · state ${name} · ${width}x${height}`);
    /** @type {ReturnType<typeof state>} */
    let result;
    try {
      result = state(file, layout, preview.snapshot, { width, height });
    } catch (error) {
      result = { lines: errorLines([{ code: "L000", path: "preview", message: `the preview tool failed: ${error instanceof Error ? error.stack : error}`, fix: "this is a fault in the tool; report it" }]), clean: false };
    }
    const lines = [...result.lines];
    if (values.png !== undefined && result.solved) {
      const { root, problems } = result.solved;
      const written = await write(values.png, names.length > 1 ? parts[i] : undefined, root, problems, { width, height })
        .catch((error) => usage(`could not write the picture: ${error.message}`));
      lines.push(...written);
    }
    console.log(`${lines.join("\n")}\n`);
    clean &&= result.clean;
  }
  process.exitCode = clean ? 0 : 1;
}

await main();
