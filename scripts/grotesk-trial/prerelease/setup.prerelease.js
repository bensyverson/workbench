import test from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { cp, mkdtemp, readdir, readFile, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, dirname, normalize } from "node:path";
import { promisify } from "node:util";
import { REPO, setupLeg } from "../setup.js";
import { REFERENCE } from "../leg-fixture.js";

const run = promisify(execFile);
const RUN_SH = join(REPO, "scripts", "grotesk-trial", "run.sh");

/** Every file under a folder, relative. @param {string} dir @returns {Promise<string[]>} */
async function files(dir) {
  const out = [];
  for (const e of await readdir(dir, { withFileTypes: true, recursive: true })) if (e.isFile()) out.push(join(e.parentPath, e.name).slice(dir.length + 1));
  return out.sort();
}

async function fresh() {
  const base = await mkdtemp(join(tmpdir(), "grotesk-setup-"));
  const dir = join(base, "leg");
  await setupLeg(dir);
  return { base, dir };
}

test("a leg's folder holds the task, the rules, the tools and the kit's documents, and no other leg's work", async () => {
  const { base, dir } = await fresh();
  try {
    const f = await files(dir);
    for (const need of ["task.md", "rules.md", "check.sh", "hash.sh", "docs/kit/START.md", "docs/kit/API.md", "docs/kit/workbench/README.md", "docs/kit/view/README.md", "docs/kit/docs/record.md"]) assert.ok(f.includes(need), need);
    assert.ok(!f.includes("workbench.js") && !f.includes("REPORT.md") && !f.some((x) => x.includes("fixtures")));
    const task = await readFile(join(dir, "task.md"), "utf8");
    assert.ok(!task.includes("<KIT>") && !task.includes("<DIR>"));
    assert.ok(task.includes(REPO));
  } finally { await rm(base, { recursive: true, force: true }); }
});

test("every page START.md and API.md link is in the folder", async () => {
  const { base, dir } = await fresh();
  try {
    for (const page of ["docs/kit/START.md", "docs/kit/API.md"]) {
      const text = await readFile(join(dir, page), "utf8");
      for (const m of text.matchAll(/\]\(([^)#\s]+)(?:#[^)]*)?\)/g)) {
        const target = m[1];
        if (/^[a-z]+:/.test(target) || target.includes("<")) continue;
        const path = normalize(join(dirname(join(dir, page)), target));
        await stat(path).catch(() => assert.fail(`${page} links ${target}, which a leg does not have`));
      }
    }
  } finally { await rm(base, { recursive: true, force: true }); }
});

test("blindness: no worked glyph, plist or view in a leg's documents; the task and rules hold no kit code", async () => {
  const { base, dir } = await fresh();
  try {
    const docs = (await files(dir)).filter((f) => f.startsWith("docs/"));
    for (const f of docs) {
      const text = await readFile(join(dir, f), "utf8");
      assert.ok(!/glyphname|OFFCURVE|layerId|\.glyphs\b/.test(text), `${f} holds a glyph or plist`);
      if (!f.endsWith("view-contract-draft.md")) assert.ok(!/grotesk|typeface/i.test(text), `${f} names the thing built`);
    }
    for (const f of ["task.md", "rules.md"]) {
      const text = await readFile(join(dir, f), "utf8");
      assert.ok(!text.includes("```"), `${f} has a code fence`);
      assert.ok(!/defineDialect|defineGrammar|defineUI|defineRuntime|export default|wb-grip=|wb-at=/.test(text), `${f} holds kit code`);
    }
    // no line of the reference leg that is about its subject (40 characters or more) is in any document: the kit's own
    // boilerplate lines (a Dialect's targets, say) are rightly in both
    const ref = [];
    for (const f of await files(REFERENCE)) if (/\.(js|json)$/.test(f)) for (const l of (await readFile(join(REFERENCE, f), "utf8")).split("\n")) if (l.trim().length >= 40 && !l.includes("sha256-") && /glyph|stem|bowl|arch|roundness|contrast|xHeight|capHeight|specimen|advance|grotesk/i.test(l)) ref.push(l.trim());
    assert.ok(ref.length > 20, "the reference has subject lines to look for");
    for (const f of [...docs, "task.md", "rules.md"]) {
      const text = await readFile(join(dir, f), "utf8");
      for (const l of ref) assert.ok(!text.includes(l), `${f} holds a line of the reference leg: ${l}`);
    }
  } finally { await rm(base, { recursive: true, force: true }); }
});

test("the task does not give a Control set, a frame or a glyph set as a floor", async () => {
  const task = await readFile(join(REPO, "scripts/grotesk-trial/docs/task.md"), "utf8");
  const rules = await readFile(join(REPO, "scripts/grotesk-trial/docs/rules.md"), "utf8");
  for (const text of [task.replace(/^>.*$/gm, ""), rules]) {
    assert.ok(!/at least (one|two|three) (Control|frame)/i.test(text));
    assert.ok(!/\b(DMG|fields|Lens Bench|d-pad|hud)\b/i.test(text));
  }
});

test("check.sh in a leg's folder runs the checker on the hand-in (the reference, copied in as a leg would hand it in)", async () => {
  const { base, dir } = await fresh();
  try {
    await cp(REFERENCE, dir, { recursive: true });
    const r = await run(join(dir, "check.sh"));
    assert.match(r.stdout, /checked .*: 0 violations, 0 kit gaps/);
    const log = (await readFile(join(dir, "log.jsonl"), "utf8")).trim().split("\n").map((l) => JSON.parse(l));
    assert.equal(log.length, 1);
    assert.equal(log[0].ok, true);
  } finally { await rm(base, { recursive: true, force: true }); }
});

test("run.sh with GROTESK_SETUP_ONLY lays the folder out and starts no agent; it refuses a relative or an inside path", async () => {
  const base = await mkdtemp(join(tmpdir(), "grotesk-runsh-"));
  try {
    const dir = join(base, "leg");
    const r = await run("sh", [RUN_SH, dir, "sonnet"], { env: { ...process.env, GROTESK_SETUP_ONLY: "1" } });
    assert.equal(r.stdout.trim().endsWith("/leg"), true);
    assert.ok((await files(dir)).includes("task.md"));
    await assert.rejects(run("sh", [RUN_SH, dir, "sonnet"], { env: { ...process.env, GROTESK_SETUP_ONLY: "1" } }), /exists/);
    await assert.rejects(run("sh", [RUN_SH, "relative", "sonnet"], { env: { ...process.env, GROTESK_SETUP_ONLY: "1" } }), /relative/);
    await assert.rejects(run("sh", [RUN_SH, join(REPO, "scripts", "grotesk-trial", "nope"), "sonnet"], { env: { ...process.env, GROTESK_SETUP_ONLY: "1" } }), /outside the repository/);
  } finally { await rm(base, { recursive: true, force: true }); }
});
