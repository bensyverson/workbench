#!/usr/bin/env node
// Sorts `wb bench check <file> --json` findings of a page-dogfood leg's file for check.sh, and looks for what the
// task asks (the shape of each entry, read from the text: the drafts do not parse, so nothing runs).
//   EXPECTED          a finding that is exactly one of the drafts' unbuilt names (the `action` entry; `Gives`, `Step`,
//                     `edit` of the `view` package; `Mono`, `Stereo`, `Edit` as types; `.audio` as a `Clock` case)
//   PROBABLE FALLOUT  any other finding on a line that uses one of those names (a type the checker does not know
//                     makes the next use of it fail too)
//   REAL              everything else: the leg's to fix
// Usage: classify.mjs <task: lens | peg | fm> <leg folder> <file's JSON path>      Exit 1 on a REAL finding or a missing demand.
import { readFileSync } from "node:fs";

const [task, leg, jsonPath] = process.argv.slice(2);
const file = `${task}.bench`;
const text = readFileSync(`${leg}/${file}`, "utf8");
const lines = text.split("\n");
const doc = JSON.parse(readFileSync(jsonPath, "utf8"));

const EXPECTED = [
  { code: "A084", message: /^`action` is no entry/ },
  { code: "A005", message: /^`view` has no `(Gives|Step|edit|Edit)`/ },
  { code: "A002", message: /^There is no type `(Mono|Stereo|Gives|Step|Edit)`/ },
  { code: "A033", message: /^`Clock` has no case `audio`/ },
];
const UNBUILT = /\b(Gives|Step|Edit|edit\s*\(|Mono|Stereo)\b|\.audio\b|\.(left|right|samples)\s*[\[.]|\.(more|finished|edits|nothing|bytes)\s*\(|\.text\(\s*name/;

const sorted = { expected: [], fallout: [], real: [] };
for (const d of doc.diagnostics ?? []) {
  const line = d.loc?.start?.line ?? 0;
  const where = `${d.file}:${line}:${(d.loc?.start?.column ?? 0)}`;
  const row = { where, code: d.code, message: d.message, tip: d.tip, source: (lines[line - 1] ?? "").trim() };
  if (d.severity === "warning") continue;
  if (d.file === file && EXPECTED.some((e) => e.code === d.code && e.message.test(d.message))) sorted.expected.push(row);
  else if (d.file === file && UNBUILT.test(lines[line - 1] ?? "")) sorted.fallout.push(row);
  else sorted.real.push(row);
}

const show = (r) => `  ${r.where} ${r.code} ${r.message}` + (r.tip ? `\n    tip: ${r.tip}` : "");
console.log(`   EXPECTED (${sorted.expected.length}): the drafts' unbuilt entries and names, not yours to fix`);
for (const r of sorted.expected) console.log(`  ${r.where} ${r.code} ${r.message}`);
console.log(`   PROBABLE FALLOUT (${sorted.fallout.length}): a line that uses an unbuilt name; say in your report which you took for fallout`);
for (const r of sorted.fallout) console.log(show(r) + `\n    line: ${r.source}`);
console.log(`   REAL (${sorted.real.length}): yours to fix`);
for (const r of sorted.real) console.log(show(r));

// What the task asks, read from the text with comments dropped.
const code = lines.map((l) => l.replace(/\/\/.*$/, "")).join("\n");
const count = (re) => (code.match(re) ?? []).length;
const missing = [];
const want = (ok, what) => { if (!ok) missing.push(what); };
const actions = count(/^\s*action\s+\w+\s*\(/gm);
if (task === "lens") {
  want(/\bpub\s+ui\s+\w+/.test(code), "a `pub ui <builder> { … }` block");
  want(actions >= 2, `at least two \`action\` entries (found ${actions})`);
  want(/\.text\s*\(/.test(code), "an action that gives text (`.text(…)`)");
  want(/\.edits\s*\(/.test(code), "an action that gives edits (`.edits(…)`)");
} else if (task === "peg") {
  want(/\bpub\s+ui\s+\w+/.test(code), "a `pub ui <builder> { … }` block");
  want(actions >= 2, `at least two \`action\` entries (found ${actions})`);
  want(/^\s*action\s+\w+\s*\([^)]*\binout\b/m.test(code), "an action with a work record (`w: inout <Work>`)");
  want(/\.more\s*\(/.test(code) && /\.finished\s*\(/.test(code), "a sliced action's `.more(…)` and `.finished(…)`");
  want(/\.text\s*\(/.test(code), "an action that gives text (`.text(…)`)");
} else if (task === "fm") {
  want(/\.audio\s*\(/.test(code), "the audio clock (`.audio(rate: …, block: …)` in a `clock` hook)");
  want(/\binout\s+(Mono|Stereo)\b/.test(code), "an audio output parameter of `step` (`inout Mono` or `inout Stereo`)");
  want(/\.(samples|left|right)\s*\[[^\]]*\]\s*=[^=]/.test(code), "a write into the output's samples by index");
  want(/\[\s*\w+\s+(max|last)\s+\d+\s*\]/.test(code), "a key input of `step` (`[<Rec> max <n>]`)");
  want(/\bpub\s+language\s+\w+/.test(code), "a `pub language <B>` block");
}
if (missing.length) {
  console.log(`   FINDING: ${file} lacks what the task asks:`);
  for (const m of missing) console.log(`     - ${m}`);
}
process.exit(sorted.real.length || missing.length ? 1 : 0);
