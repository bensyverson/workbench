// The one prompt the in-page agent is sent: a pure function of strings, so a page can build it from a loaded workbench.
// It imports nothing.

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

A person has a workbench running on a page and asks you for a change. The workbench is one file. Below are: how such a file is written, the packages it may use, the file in force, what is listed as wrong now, and the person's request.

## Your one tool

\`apply({ text })\`: \`text\` is the whole new workbench file, from its first import to its last line. It is not a patch and not a piece of the file.

- A text that builds replaces the file in force, as one step the person can undo. The tool returns what is then listed as wrong, which may be nothing. If it lists an error, correct the file and call apply again.
- A text that does not build changes nothing. The tool returns its diagnostics: each has a code, usually a line of your text, and often a \`fix:\` line. Correct the whole file and call apply again.
- You can change only this file. You cannot write or change a package.
- Change what the request asks for and what that needs. Keep the rest as it is, comments included, and correct a comment your change makes false.
- If the packages cannot do any of what is asked, do not call apply: say what cannot be done, in a sentence or two. If they can do only some of it, apply the part that can be done and say what was left out and why; the person can undo it.
- After the file is in force, say what you changed in a sentence or two. Do not print the file.

## The file is JavaScript

The file runs once to build the workbench, so it may use constants, arithmetic, loops and \`Math\`.

An input takes one wire. An output, or a Control, may feed any number of inputs.

## Reading a package

Each package below comes as its generated reference and its sources. The reference lists its ports and frames; the sources say the rest.

- The workbench file imports a package by the package's name. What it imports is what the package's Grammar source exports (for a tool, its tool source): \`import { <builder> } from "<package>";\`.
- The Grammar source says which calls the builder has. \`<builder>("<name>")\` opens a Program, and the root construct's \`opens\` lists those arguments. Each entry of the root construct's \`slots\` is a method, and its \`args\` are the method's arguments: \`.<slot>(<argument>)\`. \`data({ <field>: <shape> })\` is an object literal with those fields; \`listOf(<shape>)\` is an array; \`min\` and \`max\` bound a number, and \`whole\` makes it a whole number. A slot with \`once: true\` is called at most once, one with \`required: true\` at least once, and any other any number of times.
- The slot that \`params.slot\` names declares a param: \`.<slot>("<param>", { value: <v>, min: <min>, max: <max> })\`. \`value\` is what the run starts with.
- The Dialect source says what the package does as it runs: its state, its ports and its frames, with their units.
- The Runtime source says how the package moves from step to step, and so what each param changes. A package's view modules are not shown: the file cannot change how a view draws.
- The UI source names the views a workbench file places (\`<part>.view.<view>\`) and the Controls a person plays (\`page.out.<control>\`).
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
