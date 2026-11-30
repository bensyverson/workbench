// `wb help <topic or CODE>`: a code's meaning, from the table of the module that says it, and the topics.

import { DEFINE_CODES, HANDLE_CODES, UI_CODES, BUILD_CODES, UI_VIEW_CODES } from "../define/codes.js";
import { WORKBENCH_CODES } from "../workbench/index.js";
import { PACKAGE_CODES } from "../package/codes.js";
import { LOWER_CODES } from "../lower/codes.js";
import { PAGE_CODES, PAGE_VIEW_CODES } from "../page/codes.js";
import { VIEW_CODES } from "../view/codes.js";
import { PANEL_CODES } from "../panel/codes.js";
import { RUN_CODES } from "../run/codes.js";
import { PARSE_CODES } from "../parse/codes.js";

/** @type {ReadonlyArray<readonly [string, Record<string, string>]>} */
const TABLES = [
  ["kit/define", DEFINE_CODES], ["kit/define (a handle)", HANDLE_CODES], ["kit/define (a UI)", UI_CODES], ["kit/define (a Program's builder)", BUILD_CODES], ["kit/define (a UI's views)", UI_VIEW_CODES],
  ["kit/parse (a lambda's syntax)", PARSE_CODES], ["kit/lower (a lambda)", LOWER_CODES], ["kit/workbench", WORKBENCH_CODES], ["kit/package", PACKAGE_CODES],
  ["kit/page", PAGE_CODES], ["kit/page (a view)", PAGE_VIEW_CODES], ["kit/view (the view check)", VIEW_CODES], ["kit/panel", PANEL_CODES], ["kit/run", RUN_CODES],
];

export const TOPICS = Object.freeze({
  targets: `A target is what a verb reads:
  <workbench>.js            a workbench file, with each package it imports in a folder beside it
  <package>                 a package folder (it holds wb-package.json)
  <package>/<example file>  one of the examples the package's manifest lists
check and show take any of the three; run takes a <workbench>.js.
`,
  "exit-codes": `0  no error (a warning alone exits 0)
1  an error was found
2  bad invocation, or a part or output there is not
3  the wall guard fired: what there is so far
4  the target cannot be read; for run and show, one that does not build (check answers 1)
5  wb itself failed
`,
  workbench: `A workbench file puts packages together: parts, wires between their ports, edges between their frames, and what the
page shows. Read its reference before writing one, where <kit> is the kit's folder:
  <kit>/kit/workbench/README.md   every call (.part, .edge, .wire, .wireEach, .leave, .clock, .show) and its refusals
  <kit>/kit/API.md                what a package declares for a workbench file to wire
\`wb show <workbench>.js\` prints each address, frame, edge and where each stacked view lands.
`,
  codes: `A diagnostic's code is a letter and three digits. help <CODE> says what one means; the diagnostic's own message and
fix say what to do here.
  D, B, U   a definition, a Program's builder, a UI       L, P   a lambda
  S         a composing file, or a lambda's syntax        K      a package
  N         a run                                         H, W   the page, and its views          G      a panel's boxes
A code of any other letter is a Grammar's own check, described in that package.
`,
});

/**
 * The text for a topic or a code, in any letter case; null when there is none.
 * @param {string} what @returns {string | null}
 */
export function helpFor(what) {
  const topic = what.toLowerCase();
  if (Object.hasOwn(TOPICS, topic)) return TOPICS[/** @type {keyof typeof TOPICS} */ (topic)];
  const code = what.toUpperCase();
  const said = TABLES.filter(([, table]) => Object.hasOwn(table, code)).map(([who, table]) => `${code}  ${table[code]}\n  said by ${who}\n`);
  return said.length ? said.join("") : null;
}
