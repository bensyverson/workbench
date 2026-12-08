// setup.sh and run.sh: a leg is guide-trial's leg plus the workbench, the draft, the rules and the checker,
// and the prompt is this folder's task and note. A fake main checkout and a fake `claude` stand in.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dir = join(here, "..");

function world() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "book-trial-")));
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  mkdirSync(join(main, "target/wasm32-unknown-unknown/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), "#!/bin/sh\necho wb\n");
  chmodSync(join(main, "target/release/wb"), 0o755);
  writeFileSync(join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm");
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "claude"), `#!/bin/bash\nprintf '%s\\n' "$@" > "${root}/claude-args.txt"\n`);
  chmodSync(join(fake, "claude"), 0o755);
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}` };
  delete env.ARM;
  return { root, env, trial: join(root, "trial") };
}

const sh = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {Record<string, string | undefined>} */ env) =>
  spawnSync("bash", [join(dir, script), ...args], { env, encoding: "utf8" });

test("setup makes a leg with the workbench, the draft, the rules, the checker and the sandbox settings", () => {
  const w = world();
  const env = { ...w.env, WB_TRIAL_DIR: w.trial };
  const r = sh("setup.sh", ["synth-qs", "haiku"], env);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const leg = join(w.trial, "synth-qs-haiku");
  for (const f of ["fm-synth.bench", "packages/fm/fm.bench", "BOOK-DRAFT.md", "rules.md", "check-book.sh", "book-check.mjs", "links.mjs", "resolve.mjs", "sources.mjs", "wb/SKILL.md", "bin/wb"]) {
    assert.ok(existsSync(join(leg, f)), f);
  }
  assert.ok(!existsSync(join(leg, "golden.json")) && !existsSync(join(leg, "README.md")), "sources only");
  assert.ok(!existsSync(join(leg, ".book-full")));
  assert.ok(!existsSync(join(leg, "settings.json")), "settings stay in the run folder");
  assert.equal(JSON.parse(readFileSync(`${leg}.run/settings.json`, "utf8")).sandbox.enabled, true);
  assert.equal(readFileSync(`${leg}.run/task.txt`, "utf8").trim(), "synth-qs");
  assert.equal(r.stdout.trim().split("\n").pop(), leg);
  assert.equal(sh("setup.sh", ["synth-qs", "haiku"], env).status, 2, "a leg folder is never reused");
});

test("setup: the default folder is <date>-book, lens-book asks for the whole book, model-qs brings its own workbench", () => {
  const w = world();
  const date = spawnSync("date", ["+%F"], { encoding: "utf8" }).stdout.trim();
  const a = sh("setup.sh", ["lens-book", "sonnet"], w.env);
  assert.equal(a.status, 0, a.stderr);
  const leg = join(w.root, "wb-trials", `${date}-book`, "lens-book-sonnet");
  assert.equal(a.stdout.trim().split("\n").pop(), leg);
  assert.ok(existsSync(join(leg, ".book-full")));
  assert.ok(existsSync(join(leg, "lens-bench.bench")) && existsSync(join(leg, "packages/lensbench/ui.bench")));
  const b = sh("setup.sh", ["model-qs", "deepseek"], { ...w.env, WB_TRIAL_DIR: w.trial });
  assert.equal(b.status, 0, b.stderr);
  const m = join(w.trial, "model-qs-deepseek");
  assert.ok(existsSync(join(m, "program.bench")) && existsSync(join(m, "packages/sir/sir.bench")));
  assert.ok(!existsSync(join(m, "scratch.bench")));
  assert.ok(existsSync(join(m, "opencode.json")));
  for (const t of ["peg-qs"]) assert.equal(sh("setup.sh", [t, "haiku"], { ...w.env, WB_TRIAL_DIR: w.trial }).status, 0, t);
});

test("setup refuses an unknown task and Opus", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["drums", "haiku"], w.env).status, 2);
  assert.equal(sh("setup.sh", ["synth-qs", "opus"], w.env).status, 2);
});

test("run sends this folder's request and note, and keeps the run files beside the leg", () => {
  const w = world();
  const env = { ...w.env, WB_TRIAL_DIR: w.trial };
  assert.equal(sh("setup.sh", ["synth-qs", "sonnet"], env).status, 0);
  const r = sh("run.sh", ["synth-qs", "sonnet"], env);
  assert.equal(r.status, 0, r.stderr + r.stdout);
  const run = join(w.trial, "synth-qs-sonnet.run");
  const prompt = readFileSync(`${run}/prompt.txt`, "utf8");
  assert.ok(prompt.startsWith(readFileSync(join(dir, "tasks/synth-qs.md"), "utf8").trim()));
  assert.ok(prompt.includes(readFileSync(join(dir, "LEG-NOTE-book.md"), "utf8").trim()));
  assert.ok(!/Make a /.test(prompt), "not a guide-trial task");
  assert.ok(existsSync(`${run}/transcript.jsonl`) && existsSync(`${run}/wall.txt`));
  assert.ok(readdirSync(join(w.trial, "synth-qs-sonnet")).every((f) => !f.startsWith("prompt")), "no prompt file in the leg");
  assert.equal(sh("run.sh", ["synth-qs", "sonnet"], env).status, 2, "a leg runs once");
});
