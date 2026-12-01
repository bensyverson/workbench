import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { buildPrompt, guideFrom, byteLength, GUIDE_SECTIONS, MAX_PROMPT_BYTES } from "../prompt.js";
import { staticImports } from "../../slice-probe/layout.js";

const readme = () => readFile(new URL("../../../kit/workbench/README.md", import.meta.url), "utf8");

const given = () => ({
  guide: "GUIDE-TEXT",
  packages: [
    { name: "<p1>", reference: "# <p1> 0.0.1\n\nREFERENCE-ONE\n", sources: [{ path: "<p1>/a.dialect.js", text: "DIALECT-ONE\n" }, { path: "<p1>/a.grammar.js", text: "GRAMMAR-ONE\n" }] },
    { name: "<p2>", reference: "REFERENCE-TWO", sources: [{ path: "<p2>/b.tool.js", text: "TOOL-TWO" }] },
  ],
  text: "TEXT-IN-FORCE\n",
  diagnostics: /** @type {string[]} */ ([]),
  request: "REQUEST-WORDS",
});

test("the prompt holds the instructions, guide, packages, text, diagnostics and request, in that order", () => {
  const prompt = buildPrompt(given());
  const marks = ["apply({ text })", "GUIDE-TEXT", "REFERENCE-ONE", "DIALECT-ONE", "GRAMMAR-ONE", "REFERENCE-TWO", "TOOL-TWO", "TEXT-IN-FORCE", "## What is listed as wrong now", "REQUEST-WORDS"];
  const at = marks.map((m) => prompt.indexOf(m));
  assert.ok(at.every((i) => i >= 0), JSON.stringify(marks.filter((_, i) => at[i] < 0)));
  assert.deepEqual(at, [...at].sort((a, b) => a - b));
  assert.ok(prompt.includes("<p1>/a.dialect.js"));
});

test("the instructions say what apply does, in placeholders and no package's names", () => {
  const prompt = buildPrompt({ ...given(), packages: [] });
  assert.match(prompt, /the whole new workbench file/);
  assert.match(prompt, /does not build changes nothing/);
  assert.match(prompt, /<builder>\("<name>"\)/);
  assert.doesNotMatch(prompt, /\b(rover|scout|tally|ground|sample|reach|speed)\b/);
});

test("the instructions say what the blind legs had to guess", () => {
  const prompt = buildPrompt({ ...given(), packages: [] });
  assert.match(prompt, /may feed any number of inputs/);
  assert.match(prompt, /loops and `Math`/);
  assert.match(prompt, /apply the part that can be done/);
  assert.match(prompt, /view modules are not shown/);
  assert.match(prompt, /Runtime source/);
});

test("the diagnostics in force are listed, or said to be none", () => {
  assert.match(buildPrompt(given()), /## What is listed as wrong now\n\nNothing\./);
  const listed = buildPrompt({ ...given(), diagnostics: ["S111 no such control\n  fix: <x>", "LOAD two"] });
  assert.ok(listed.includes("S111 no such control\n  fix: <x>\nLOAD two"));
});

test("a source holding a code fence does not end its block early", () => {
  const prompt = buildPrompt({ ...given(), text: "// ```\nconst a = 1;\n" });
  assert.ok(prompt.includes("````js\n// ```\nconst a = 1;\n````"));
});

test("an empty request is refused", () => {
  assert.throws(() => buildPrompt({ ...given(), request: "  " }), /request/);
});

test("guideFrom takes the composer's sections of the workbench README and drops its links", async () => {
  const guide = guideFrom(await readme());
  for (const title of GUIDE_SECTIONS) assert.ok(guide.includes(`## ${title}\n`), title);
  assert.match(guide, /\.wire\(<part1>\.out\.<output>/);
  assert.match(guide, /Words in angle brackets are yours to choose/);
  assert.match(guide, /### A stacked view and the pointer/);
  assert.doesNotMatch(guide, /## Building one, for a host|## How the check is built|## Codes|## Traps/);
  assert.doesNotMatch(guide, /\]\([^)]*\.(md|js)\)/);
});

test("guideFrom keeps a heading-like line inside a code block, and names a section that is gone", () => {
  const text = `intro\n\nWords in angle brackets are yours to choose.\n\n${GUIDE_SECTIONS.map((t) => `## ${t}\n\n\`\`\`js\n## not a heading\n[a](b.js)\n\`\`\`\nbody of ${t}\n`).join("\n")}\n## Other\n\nno\n`;
  const guide = guideFrom(text);
  assert.equal(guide.split("## not a heading").length - 1, GUIDE_SECTIONS.length);
  assert.ok(guide.includes(`body of ${GUIDE_SECTIONS.at(-1)}`));
  assert.ok(!guide.includes("## Other"));
  assert.throws(() => guideFrom(text.replace(`## ${GUIDE_SECTIONS[2]}`, "## Renamed")), new RegExp(GUIDE_SECTIONS[2]));
});

test("byteLength counts UTF-8 bytes, against the sample limit", () => {
  assert.equal(byteLength("a·"), 3);
  assert.equal(MAX_PROMPT_BYTES, 262144);
});

test("the builder imports nothing, so a page can load it", async () => {
  const text = await readFile(new URL("../prompt.js", import.meta.url), "utf8");
  assert.deepEqual(staticImports("prompt.js", text), []);
});
