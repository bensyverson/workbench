// The Dialect form's semantics page, made from kit/compose/README.md so that both forms read the same rules in the
// same words:   node scripts/workbench-trial/semantics.js > scripts/workbench-trial/docs/dialect/semantics.md
// It keeps the sections that say what a composition means (wires and their options, the page, queue bounds, the clock,
// what a view may play, how a diagnostic prints, the codes, a layout's checks, an anchored edge's form), drops what is
// about the glue's own builder and its loader, and respells the three things the workbench
// Program spells otherwise (WORDS). test/docs.test.js holds the committed page to this file's output.

import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const README = new URL("../../kit/compose/README.md", import.meta.url);

/** What is kept: a whole `##` section, or the blocks of a section that start with one of these texts. */
export const KEEP = Object.freeze(/** @type {Array<{ section: string, title?: string, starts?: string[], drop?: string[] }>} */ ([
  { section: "## API", title: "## Wire options", starts: ["**A wire constant**", "**A param wire**"] },
  { section: "## Invariants", drop: ["> **Corrected 2026-11-27 (declared Controls"] },
  { section: "## The clock source" },
  { section: "## What a view may play" },
  { section: "## Printing" },
  { section: "## Codes", drop: ["The codes are the relay trial checker's"] },
  { section: "## Layout: views in tabs, splits and stacks", title: "## Layout", starts: ["**The composed record's `layout`**", "**A stack is layout, not a part.**", "**Checks.**"] },
  { section: "## An anchored edge", title: "## An anchored edge", starts: ["An anchored edge is an ordinary", "```js\n.frame(", "### The form", "| Key | Takes | Means |", "The kit's offset, per axis"] },
]));

/** The codes' rows left out: the glue loader's two (the workbench Program's loader has its own), and those of port families' members, which the workbench Program of the trial has no verbs for. */
export const DROPPED_CODES = Object.freeze(["S103", "S104", "S124", "S125", "S126", "S127", "B003, B004"]);

/** The respellings, in order: the edge verb, the opening call, and what the file is called. */
export const WORDS = Object.freeze(/** @type {Array<[RegExp, string]>} */ ([
  [/\.frame\(/g, ".edge("],
  [/`\.frame`/g, "`.edge`"],
  [/\bcompose\(/g, "workbench("],
  [/`scanGlue`/g, "the loader's scan"],
  [/\b([Aa]) glue program\b/g, "$1 workbench Program"],
  [/\b([Aa]|[Tt]he) glue\b/g, "$1 workbench Program"],
  [/\bGlue line order\b/g, "The order of the Program's calls"],
  [/\bglue order\b/g, "the order of the Program's calls"],
  [/\bglue `\.edge`/g, "`.edge`"],
  [/\bglue-level\b/g, "workbench-level"],
  [/\bevery glue\b/g, "every workbench Program"],
  [/`callGlue\(exported, path, \{ args \}\)`/g, "The loader"],
]));

const HEAD = `# What a workbench Program means

*The rules a workbench Program is checked by, and the codes it can be refused with. The reference (reference.md) says how a Program is written; this page says what its wires, edges, clock and layout mean. A link that points outside this folder is not there to read.*
`;

/** The page's text. @param {string} [readme] */
export function semantics(readme = readFileSync(README, "utf8")) {
  /** @type {string[]} */
  const out = [HEAD];
  /** @type {Set<string>} */
  const titled = new Set();
  let section = "";
  for (const block of readme.split(/\n{2,}/)) {
    if (block.startsWith("## ")) section = block.split("\n")[0];
    const rule = KEEP.find((k) => k.section === section);
    if (!rule) continue;
    if (rule.starts && !rule.starts.some((t) => block.startsWith(t))) continue;
    if (rule.drop?.some((t) => block.startsWith(t))) continue;
    let text = block;
    if (section === "## Codes") text = text.split("\n").filter((l) => !DROPPED_CODES.some((c) => l.startsWith(`| ${c} |`))).join("\n");
    for (const [from, to] of WORDS) text = text.replace(from, to);
    // a section kept in part has lost its own heading block: it gets its title before its first kept block
    if (rule.title && !titled.has(rule.title)) { titled.add(rule.title); out.push(rule.title); }
    out.push(text);
  }
  return `${out.join("\n\n")}\n`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.stdout.write(semantics());
