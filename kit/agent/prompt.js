// The one prompt the in-page agent is sent: a pure function of strings. It imports nothing, and names no package's
// vocabulary: angle brackets stand for whatever the workbench declares.

/** `sample`'s cap on the text of one call. */
export const MAX_PROMPT_BYTES = 256 * 1024;

/** The `##` sections of kit/workbench/README.md that someone writing a workbench file needs. */
export const GUIDE_SECTIONS = Object.freeze(["A workbench is one file", "The calls", "Wires", "Edges", "The clock", "The page", "The page tree"]);
const GUIDE_OPENING = "Words in angle brackets are yours to choose.";

/**
 * The composer's part of the workbench README: those sections, with each link left as its words, since the reader has
 * no files. A section that is gone is an error, so a renamed heading cannot quietly leave the prompt.
 * @param {string} readme
 */
export function guideFrom(readme) {
  /** @type {Map<string, string[]>} */
  const sections = new Map();
  /** @type {string[] | null} */
  let current = null;
  let fenced = false;
  for (const line of readme.split("\n")) {
    if (line.startsWith("```")) fenced = !fenced;
    const heading = fenced ? null : /^## (.+)$/.exec(line);
    if (heading) {
      current = [];
      sections.set(heading[1], current);
    }
    current?.push(fenced || line.startsWith("```") ? line : line.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1"));
  }
  const chosen = GUIDE_SECTIONS.map((title) => {
    const lines = sections.get(title);
    if (!lines) throw new Error(`kit/workbench/README.md has no section "## ${title}"`);
    return lines.join("\n").trimEnd();
  });
  return [GUIDE_OPENING, ...chosen].join("\n\n");
}

const INSTRUCTIONS = `# Your task

A person has a workbench running on a page and asks you for a change. The workbench is one file. Below are: your tool, how such a file is written, the packages it may use, the file in force, what is listed as wrong now, and the person's request.

## Your one tool

\`eval\` takes \`{ code }\` and runs it in the page as the body of an async function, with \`wb\` and \`console\` in scope. Use \`await\`, and \`return\` what you want to see; the answer is that value and what you logged. A thrown error comes back with its line in your code. A long answer is cut, so return the fields you need, not everything. Each call is a function of its own: no variable lives on into the next.

### Reading

- \`wb.source()\`: the text of the file in force, a string.
- \`wb.report()\`: what the person's page has now: \`{ file, status, diagnostics, run }\`. \`status\` is "running", "unbuilt" (the text has errors) or "unrunnable"; \`run\` is null when nothing runs, else \`{ seconds, paused, halted, parts: [{ name, state, code? }] }\`. The list may still hold problems from earlier actions.
- \`await wb.show()\`: what the file in force is made of: \`{ built, parts: [{ name, package, ports: [{ address, side, seam }], params: [{ address, value, min, max }], views: [{ address }] }], wires, controls, edges, stacks, tools, diagnostics }\`.
- \`await wb.check()\`: a whole check of the file in force and its packages: \`{ diagnostics, plays, packages }\`.
- \`await wb.run({ seconds, state, taps, at, text })\`: plays a fresh copy headless and says what happened. The person's run is not touched, and what the person has done in it is not in the copy. All options may be left out. \`seconds\`: how long to play, in the workbench's time (4 by default; a workbench whose clock is "none" has only the instant at 0, so leave it out). \`state\`: true for every part, or one part's name. \`taps\`: a list of "<part>.out.<output>". \`at\`: the instant to read \`state\` and \`taps\` at, in seconds (the end by default). \`text\`: a whole file to play instead of the one in force, without applying it. The result is \`{ played, diagnostics, parts: [{ name, state, at, code? }], views, read }\`; \`played\` is null when the text did not build, and \`read\`, there when you asked for \`state\` or \`taps\`, is \`{ at, state: [{ part, state, text, stopped }], taps: [{ address, kind, records | value }] }\`. No input is played: what a part does when the person presses, drags or types cannot be seen this way. A view that only a browser can draw is listed as not run; that is not a fault.
- \`wb.text(<result>)\`: a result of \`wb.report\`, \`show\`, \`check\`, \`run\`, \`apply\` or \`edit\` as short rows of text. Prefer it when you do not need the fields.

### Changing

- \`await wb.edit(<find>, <replace>)\`: replaces one piece of the file. \`<find>\` must occur exactly once, spaces and line breaks included; it is replaced by \`<replace>\` as written. Prefer this.
- \`await wb.edit([[<find>, <replace>], [<find>, <replace>]])\`: the same for several pieces, as one write and one change to the file. The pairs are applied in order, each \`<find>\` occurring exactly once in the text the pairs before it left. It is all or none: when a pair fails, the error names it and nothing changes. Use this for changes that belong together.
- \`await wb.apply(<text>)\`: \`<text>\` is the whole new file, from its first line to its last.

All answer \`{ ok, diagnostics }\`. Each diagnostic has \`code\`, \`message\`, often \`fix\` and \`line\`, and \`text\`, which is all of it on one row or two.

- A text that is taken is in force at once: \`ok\` is true, and \`diagnostics\` is what the page then lists, which may be nothing. If it lists an error your change made, correct it.
- A diagnostic with \`notice: true\` is not a fault: it says what the page did, as when your change could not be made to the running workbench and a new run was started on it. Leave it be. It stays listed.
- A text that does not build, or that the running workbench cannot take (a part cannot start by it), changes nothing: \`ok\` is false and \`diagnostics\` says why. Correct it and try again.
- Always \`await\` them and look at \`ok\`. Edits that only build together must be one write: one list for \`edit\`, or one \`apply\`.

## How to work

1. Look first, as far as you need to. The file and the packages are below, so you may not need to.
2. Make the change.
3. Check that it does what was asked: \`wb.run\` shows what the parts do. Building is not the same as working.
4. Answer the person in a sentence or two: what you changed, and anything you could not do or check. Do not print the file.

The person sees each step, and can undo your whole request.

- Change what the request asks for and what that needs. Keep the rest as it is, comments included, and correct a comment your change makes false.
- You can change only this file. You cannot write or change a package.
- If the packages cannot do any of what is asked, change nothing: say what cannot be done, in a sentence or two. If they can do only some of it, apply the part that can be done and say what was left out and why.

## The file is JavaScript

The file runs once to build the workbench, so it may use constants, arithmetic, loops and \`Math\`. It is not the code you give \`eval\`: \`wb\` is not in it.

An input takes one wire. An output, or a Control, may feed any number of inputs.

## Reading a package

Each package below comes as its generated reference and its sources. The reference lists its ports and frames; the sources say the rest.

- Which way a frame runs: a view drawn in a frame has the extent's smallest x and y at its top left, so on screen x grows to the right and y grows downward ("higher" is a smaller y). The reference says this under each 2-D frame, or says that nothing fixes it. A stack is drawn in its bottom view's frame; an \`.edge\` with a negative \`scale\` mirrors, on that axis, the view it places.

- The workbench file imports a package by the package's name. What it imports is what the package's Grammar source exports (for a tool, its tool source): \`import { <builder> } from "<package>";\`.
- The Grammar source says which calls the builder has. \`<builder>("<name>")\` opens a Program, and the root construct's \`opens\` lists those arguments. Each entry of the root construct's \`slots\` is a method, and its \`args\` are the method's arguments: \`.<slot>(<argument>)\`. \`data({ <field>: <shape> })\` is an object literal with those fields; \`listOf(<shape>)\` is an array; \`min\` and \`max\` bound a number, and \`whole\` makes it a whole number. A slot with \`once: true\` is called at most once, one with \`required: true\` at least once, and any other any number of times.
- The slot that \`params.slot\` names declares a param: \`.<slot>("<param>", { value: <v>, min: <min>, max: <max> })\`. \`value\` is what the run starts with.
- The Dialect source says what the package does as it runs: its state, its ports and its frames, with their units.
- The Runtime source says how the package moves from step to step, and so what each param changes. A package's view modules are not shown: the file cannot change how a view draws.
- The UI source names the views a workbench file places (\`<part>.view.<view>\`) and the Controls a person plays, each by the Event input of its name. A workbench file writes no wire for a Control: one is written only to share it between parts (\`page.out.<control>\` into each), and \`.hide(<part>.in.<control>)\` takes it away.
- A tool is no part. Its views are placed as \`<tool>.view.<view>\`, \`<tool>\` being the imported name.`;

/** A block fenced with more backticks than its text holds. @param {string} text @param {string} [kind] */
function fenced(text, kind = "") {
  const longest = Math.max(2, ...(text.match(/`+/g) ?? []).map((run) => run.length));
  const fence = "`".repeat(longest + 1);
  return `${fence}${kind}\n${text.replace(/\n+$/, "")}\n${fence}`;
}

/**
 * One package as the prompt holds it.
 * @typedef {{ name: string, reference: string, sources: Array<{ path: string, text: string }> }} PromptPackage  `reference` is kit/package's packageReference
 */

/**
 * @param {object} given
 * @param {string} given.guide  guideFrom's
 * @param {PromptPackage[]} given.packages
 * @param {string} given.text  the workbench file in force
 * @param {string[]} given.diagnostics  each diagnostic in force, as the page prints it
 * @param {string} given.request  the person's words
 */
export function buildPrompt({ guide, packages, text, diagnostics, request }) {
  if (!request.trim()) throw new Error("the request is empty");
  return [
    INSTRUCTIONS,
    "# The workbench file",
    guide,
    "# The packages",
    ...packages.flatMap((p) => [
      `## Package ${p.name}`,
      // its own title names the package, under this heading
      p.reference.trim().replace(/^(#+ )/gm, "##$1"),
      ...p.sources.map((s) => `Source \`${s.path}\`:\n\n${fenced(s.text, "js")}`),
    ]),
    "# Now",
    "## The file in force",
    fenced(text, "js"),
    "## What is listed as wrong now",
    diagnostics.length ? fenced(diagnostics.join("\n")) : "Nothing.",
    "## The person's request",
    request.trim(),
  ].join("\n\n") + "\n";
}

/** @param {string} text */
export const byteLength = (text) => new TextEncoder().encode(text).length;
