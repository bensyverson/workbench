// The one prompt the in-page agent is sent.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { buildPrompt, guideFrom, byteLength, GUIDE_SECTIONS, MAX_PROMPT_BYTES } from "../prompt.js";
import { promptPackages, requestPrompt } from "../request.js";
import { opened, toolOn } from "./fixture.js";
import { staticImports } from "../../../scripts/slice-artifact/layout.js";

const readme = () => readFile(new URL("../../workbench/README.md", import.meta.url), "utf8");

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
const instructions = () => buildPrompt({ ...given(), packages: [], guide: "" });

test("the prompt holds the instructions, guide, packages, text, diagnostics and request, in that order", () => {
  const prompt = buildPrompt(given());
  const marks = ["`eval`", "GUIDE-TEXT", "REFERENCE-ONE", "DIALECT-ONE", "GRAMMAR-ONE", "REFERENCE-TWO", "TOOL-TWO", "TEXT-IN-FORCE", "## What is listed as wrong now", "REQUEST-WORDS"];
  const at = marks.map((m) => prompt.indexOf(m));
  assert.ok(at.every((i) => i >= 0), JSON.stringify(marks.filter((_, i) => at[i] < 0)));
  assert.deepEqual(at, [...at].sort((a, b) => a - b));
  assert.ok(prompt.includes("<p1>/a.dialect.js"));
});

test("the instructions say every function wb has, and no other", async () => {
  const t = toolOn(await opened("views"));
  const names = JSON.parse(await t.run("return Object.keys(wb);"));
  assert.deepEqual(names, ["source", "report", "show", "check", "run", "text", "apply", "edit"]);
  const said = new Set([...instructions().matchAll(/\bwb\.([a-z]+)\(/g)].map((m) => m[1]));
  assert.deepEqual([...said].sort(), [...names].sort());
  assert.doesNotMatch(instructions(), /\bsend\(|apply\(\{ text \}\)/);
});

test("the instructions keep what the blind legs had to guess", () => {
  const prompt = instructions();
  assert.match(prompt, /may feed any number of inputs/);
  assert.match(prompt, /loops and `Math`/);
  assert.match(prompt, /apply the part that can be done/);
  assert.match(prompt, /view modules are not shown/);
  assert.match(prompt, /Runtime source/);
  assert.match(prompt, /A text that is taken is in force at once/);
  assert.match(prompt, /does not build, or that the running workbench cannot take \(a part cannot start by it\), changes nothing/);
  assert.match(prompt, /<builder>\("<name>"\)/);
  assert.match(prompt, /No input is played/);
});

test("the instructions say which way a frame runs, how to make edits together, and what a notice is", () => {
  const prompt = instructions();
  assert.match(prompt, /y grows downward/);
  assert.match(prompt, /negative `scale` mirrors/);
  assert.match(prompt, /wb\.edit\(\[\[<find>, <replace>\]/);
  assert.match(prompt, /all or none/);
  assert.match(prompt, /`notice: true`/);
  assert.match(prompt, /not a fault/);
});

test("each package's reference in the prompt says which way its frames run", async () => {
  const b = await opened("views");
  for (const p of promptPackages(/** @type {any} */ (b.core.loaded))) assert.match(p.reference, /y grows downward/, p.name);
});

test("a notice listed from an earlier write is not sent as a fault", async () => {
  const b = await opened("survey");
  await toolOn(b).run('await wb.edit("{ share: 3,", "{ share: 4,");');
  const prompt = requestPrompt(b.core, { readme: await readme(), request: "<the request>" });
  assert.match(prompt, /## What is listed as wrong now\n\n```+\nnotice, not a fault: LOAD /);
});

test("the instructions name no example package's vocabulary", () => {
  assert.doesNotMatch(instructions(), /\b(rover|scout|tally|ground|survey|probe|reach|speed|dots|badge|plot|poke|poked|lens|drag)\b/i);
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

test("each loaded package goes in with its reference and its sources, a tool's too", async () => {
  const b = await opened("survey");
  const packages = promptPackages(/** @type {any} */ (b.core.loaded));
  assert.deepEqual(packages.map((p) => p.name), ["site", "rover", "tally", "diagnostics"]);
  assert.match(packages[0].reference, /# site 0\.1\.0/);
  assert.deepEqual(packages[0].sources.map((s) => s.path), ["site/site.dialect.js", "site/site.grammar.js", "site/site.runtime.js", "site/site.ui.js"]);
  assert.equal(packages[0].sources[0].text, b.packages.site["site.dialect.js"] instanceof Uint8Array ? new TextDecoder().decode(b.packages.site["site.dialect.js"]) : b.packages.site["site.dialect.js"]);
  assert.deepEqual(packages[3].sources.map((s) => s.path), ["diagnostics/diagnostics.tool.js"]);
});

for (const name of /** @type {const} */ (["survey", "views"])) {
  test(`the prompt of a Core holds its text and what is listed, under the cap (${name})`, async () => {
    const b = await opened(name);
    b.core.problem("PROBLEM-IN-FORCE");
    const prompt = requestPrompt(b.core, { readme: await readme(), request: "<the request>" });
    assert.ok(prompt.includes(b.text));
    assert.ok(prompt.includes("PROBLEM-IN-FORCE"));
    assert.ok(prompt.includes("<the request>"));
    assert.ok(byteLength(prompt) < MAX_PROMPT_BYTES, String(byteLength(prompt)));
  });
}

test("a prompt over the cap is refused, with its size", async () => {
  const b = await opened("views");
  assert.throws(() => requestPrompt(b.core, { readme: "## " + GUIDE_SECTIONS.join("\n## "), request: "x".repeat(MAX_PROMPT_BYTES) }), /\d+ bytes, over the 262144/);
});
