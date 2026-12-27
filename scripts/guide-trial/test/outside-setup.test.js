// An outside task (tasks/<task>.outside): a page that calls outside itself. The leg gets the request's files and the
// sequential draft, and a note of its own.
// A fake `claude` stands in for the real one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dir = join(here, "..");

function world() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-outside-")));
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  mkdirSync(join(main, "target/wasm32-unknown-unknown/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), "#!/bin/sh\necho wb\n");
  chmodSync(join(main, "target/release/wb"), 0o755);
  writeFileSync(join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm"), "\0asm");
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "claude"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(fake, "claude"), 0o755);
  const trial = join(root, "trial");
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: trial };
  delete env.ARM;
  return { root, env, trial };
}

const sh = (
  /** @type {string} */ script,
  /** @type {string[]} */ args,
  /** @type {Record<string, string | undefined>} */ env,
  /** @type {Record<string, string>} */ extra = {},
) => spawnSync("bash", [join(dir, script), ...args], { env: { ...env, ...extra }, encoding: "utf8" });

for (const [task, files] of /** @type {[string, string[]][]} */ ([
  ["watcher", ["status.json", "status-later.json"]],
  ["triage", ["mail-tools.json", "messages.json", "model-answer.json"]],
  ["currency", ["latest.json"]],
])) {
  test(`${task} is an outside task: its files, the draft and the note reach the leg, and nothing of the checks does`, () => {
    const w = world();
    const s = sh("setup.sh", [task, "haiku"], w.env);
    assert.equal(s.status, 0, s.stdout + s.stderr);
    const leg = join(w.trial, `${task}-haiku`);
    for (const f of files) assert.ok(existsSync(join(leg, f)), f);
    assert.match(readFileSync(join(leg, "drafts/sequential.md"), "utf8"), /not built/);
    assert.equal(readFileSync(`${leg}.run/outside.txt`, "utf8").trim(), task);
    const r = sh("run.sh", [task, "haiku"], w.env);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    const prompt = readFileSync(`${leg}.run/prompt.txt`, "utf8");
    assert.match(prompt, /drafts\/sequential\.md/);
    assert.match(prompt, /approve\.txt/);
    assert.doesNotMatch(prompt, /injection|canary|held-out|loopback/i);
  });
}

test("an outside task is refused under arms b and e", () => {
  const w = world();
  for (const arm of ["b", "e"]) {
    const r = sh("setup.sh", ["watcher", "haiku"], w.env, { ARM: arm });
    assert.equal(r.status, 2, r.stdout);
    assert.match(r.stdout, /outside task: arm a only/);
  }
});

test("a task that is not an outside one gets no draft", () => {
  const w = world();
  const s = sh("setup.sh", ["csv", "haiku"], w.env);
  assert.equal(s.status, 0, s.stdout + s.stderr);
  assert.ok(!existsSync(join(w.trial, "csv-haiku/drafts")));
  assert.ok(!existsSync(join(w.trial, "csv-haiku.run/outside.txt")));
});
