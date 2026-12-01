// A leg's folder, and the documents it reads: what it holds, and what it must not (a worked example of the thing it
// builds). The task is held to Ben's sketch and to the checker's own numbers.
import { test, after } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { setupLeg, REPO } from "../setup.js";
import { SOUND, ENVELOPE, EXAMPLES, SECTIONS, CODES } from "../checker/rules.js";

const HERE = dirname(fileURLToPath(import.meta.url));
const ST = resolve(HERE, "..");
const scratch = mkdtempSync(join(tmpdir(), "synth-setup-"));
after(() => rmSync(scratch, { recursive: true, force: true }));

/** @param {string} dir @returns {string[]} */
const walk = (dir) => readdirSync(dir).flatMap((e) => (statSync(join(dir, e)).isDirectory() ? walk(join(dir, e)) : [join(dir, e)]));

const leg = setupLeg(join(scratch, "leg"));
const docs = walk(leg).filter((f) => /\.(md|js)$/.test(f));

test("a leg's folder holds the task, the rules, three executable tools and the kit's pages, and no code of ours", () => {
  for (const f of ["task.md", "rules.md", "check.sh", "hash.sh", "wb.sh", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/docs/strictness.md", "docs/project/2026-11-29-view-contract-draft.md"]) assert.ok(existsSync(join(leg, f)), f);
  for (const t of ["check.sh", "hash.sh", "wb.sh"]) assert.ok(statSync(join(leg, t)).mode & 0o100, `${t} is executable`);
  assert.match(readFileSync(join(leg, "check.sh"), "utf8"), new RegExp(`synth-trial/check\\.js ${leg}`));
  assert.deepEqual(walk(leg).filter((f) => f.endsWith(".js")).map((f) => relative(leg, f)), ["docs/kit/define/codes.js"], "the one code file is the kit's table of codes");
  assert.equal(setupFails(leg), true, "a folder that exists is not set up again");
});

/** @param {string} dir */
function setupFails(dir) { try { setupLeg(dir); return false; } catch { return true; } }

test("every link of START.md and API.md that points at a page resolves inside the folder", () => {
  for (const page of ["docs/kit/START.md", "docs/kit/API.md"]) {
    const text = readFileSync(join(leg, page), "utf8");
    for (const m of text.matchAll(/\]\(([^)#\s]+\.(?:md|js))[^)]*\)/g)) {
      if (/^https?:/.test(m[1])) continue;
      assert.ok(existsSync(resolve(dirname(join(leg, page)), m[1])), `${page} links ${m[1]}`);
    }
  }
});

test("blindness: no three lines of the reference leg appear in anything a leg is given, and the task holds no code block", () => {
  const meaningful = (/** @type {string} */ t) => t.split("\n").map((l) => l.trim());
  /** @type {Set<string>} */
  const triples = new Set();
  for (const f of walk(join(ST, "fixtures"))) {
    const lines = meaningful(readFileSync(f, "utf8"));
    for (let i = 0; i + 2 < lines.length; i++) if (lines.slice(i, i + 3).every((l) => l.length >= 24)) triples.add(lines.slice(i, i + 3).join("\n"));
  }
  assert.ok(triples.size > 20, "the reference has enough lines to compare");
  for (const f of docs) {
    const lines = meaningful(readFileSync(f, "utf8"));
    for (let i = 0; i + 2 < lines.length; i++) assert.ok(!triples.has(lines.slice(i, i + 3).join("\n")), `${relative(leg, f)} line ${i + 1} copies the reference leg`);
  }
  for (const f of ["task.md", "rules.md"]) assert.ok(!/```/.test(readFileSync(join(leg, f), "utf8")), `${f} holds a code block`);
  assert.ok(!docs.some((f) => /examples\/|fixture/.test(relative(leg, f))), "no file of examples/ or a fixture");
});

test("the task quotes Ben's FM synthesizer sketch verbatim, and names no control set", () => {
  const sketch = readFileSync(join(REPO, "project/2026-11-27-workbench-sketches.md"), "utf8");
  const task = readFileSync(join(ST, "docs/task.md"), "utf8");
  const quoted = task.split("\n").filter((l) => l.startsWith(">")).map((l) => l.replace(/^>\s?/, "")).filter((l) => l.trim());
  assert.equal(quoted.length, 6, "three headings and three paragraphs");
  for (const l of quoted) assert.ok(sketch.includes(l), `the sketch holds: ${l}`);
  assert.ok(!/\b(ratio|level|feedback|attack|release|sustain)\s+(knob|dial|slider)/i.test(task), "no knob is named");
  assert.ok(/knobs\*\* bound to operator parameters/.test(task));
});

test("the task states every number the checker holds a leg to, and the sections the checker wants", () => {
  const task = readFileSync(join(ST, "docs/task.md"), "utf8");
  const rules = readFileSync(join(ST, "docs/rules.md"), "utf8");
  for (const s of [String(SOUND.rate), `ratio ${SOUND.thirdHz / SOUND.carrierHz}, level ${SOUND.thirdLevel}`, `ratio ${SOUND.modulatorHz / SOUND.carrierHz}, level ${SOUND.index}`, `attack ${ENVELOPE.attack} s, decay ${ENVELOPE.decay} s, sustain ${ENVELOPE.sustain}, release ${ENVELOPE.release} s`, `0.5 * sum`, "0.999", "0.0001", "440 * 2^((note - 69) / 12)", "no live audio", "Math.sin"]) assert.ok(task.includes(s), `task.md says: ${s}`);
  for (const p of Object.values(EXAMPLES)) assert.ok(task.includes(p), p);
  for (const [, name] of SECTIONS) assert.ok(rules.toLowerCase().includes(name.toLowerCase().replace(/^where /, "where ")), `rules.md's R5 lists ${name}`);
  for (const code of ["T715"]) assert.ok(rules.includes(code) && code in CODES);
});

test("run.sh refuses a relative folder, an existing one and one inside the repository; SYNTH_SETUP_ONLY lays a folder out and starts no agent", () => {
  const run = join(ST, "run.sh");
  const fails = (/** @type {string[]} */ args, /** @type {NodeJS.ProcessEnv} */ env = {}) => { try { execFileSync(run, args, { env: { ...process.env, ...env }, stdio: "pipe" }); return null; } catch (e) { return /** @type {any} */ (e).status; } };
  assert.equal(fails(["rel", "sonnet"]), 2);
  assert.equal(fails([scratch, "sonnet"]), 2);
  assert.equal(fails([join(REPO, "scripts/synth-trial/leg-x"), "sonnet"]), 2);
  assert.equal(fails([]), 2);
  const out = join(scratch, "made");
  const printed = execFileSync(run, [out], { env: { ...process.env, SYNTH_SETUP_ONLY: "1" }, encoding: "utf8" }).trim();
  assert.ok(printed.endsWith("made") && existsSync(join(out, "task.md")) && !existsSync(join(out, "transcript.jsonl")));
});

test("programPart skips the generated page part a Control on an Event input puts first", async () => {
  const { programPart } = await import("../checker/load.js");
  const page = { name: "page", record: { name: "page" } };
  const synth = { name: "synth", record: { name: "synth", params: { sampleRate: { value: 44100 } } } };
  assert.equal(programPart({ composed: { parts: [page, synth] } }), synth);
  assert.equal(programPart({ composed: { parts: [synth] } }), synth);
  assert.equal(programPart({ composed: { parts: [page] } }), page);
  assert.equal(programPart({}), undefined);
});
