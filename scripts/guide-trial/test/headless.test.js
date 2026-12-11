// A headless task (tasks/<task>.headless): no page is delivered, so the prompt, the mechanical checks
// and the arms differ. A fake `claude` stands in for the real one.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const dir = join(here, "..");

function world() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-headless-")));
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

for (const task of ["lens-sweep", "fm-render"]) {
  test(`${task} is headless: setup records it and the prompt asks for no page`, () => {
    const w = world();
    const s = sh("setup.sh", [task, "haiku"], w.env);
    assert.equal(s.status, 0, s.stdout + s.stderr);
    const run = join(w.trial, `${task}-haiku.run`);
    assert.equal(readFileSync(`${run}/deliverable.txt`, "utf8").trim(), "headless");
    const r = sh("run.sh", [task, "haiku"], w.env);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    const prompt = readFileSync(`${run}/prompt.txt`, "utf8");
    assert.match(prompt, /run\.sh/);
    assert.doesNotMatch(prompt, /--engine|WB_C_CACHE/);
    assert.match(prompt, /Deliver no page/);
    assert.doesNotMatch(prompt, /page\.html/);
  });
}

test("a task with a page records no deliverable", () => {
  const w = world();
  assert.equal(sh("setup.sh", ["drums", "haiku"], w.env).status, 0);
  assert.throws(() => readFileSync(join(w.trial, "drums-haiku.run/deliverable.txt")));
});

test("a headless task is refused under arms b and e, and a marker file is not a task", () => {
  const w = world();
  for (const arm of ["b", "e"]) {
    const r = sh("setup.sh", ["fm-render", "haiku"], w.env, { ARM: arm });
    assert.equal(r.status, 2, r.stdout);
    assert.match(r.stdout, /headless task: arm a only/);
  }
  const bad = sh("setup.sh", ["nonesuch", "haiku"], w.env);
  assert.equal(bad.status, 2);
  assert.doesNotMatch(bad.stdout, /headless/);
});

/** A headless leg with the given files and a `wb` stub that succeeds. */
function leg(/** @type {string} */ trial, /** @type {Record<string, string>} */ files) {
  const l = join(trial, "fm-render-haiku");
  mkdirSync(join(l, "bin"), { recursive: true });
  mkdirSync(join(l, "wb"), { recursive: true });
  mkdirSync(`${l}.run`, { recursive: true });
  writeFileSync(`${l}.run/deliverable.txt`, "headless\n");
  writeFileSync(join(l, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(l, "bin/wb"), 0o755);
  for (const [name, text] of Object.entries(files)) writeFileSync(join(l, name), text);
  return l;
}

test("check.sh on a headless leg checks the sources, run.sh and REPORT.md, and asks for no page", () => {
  const w = world();
  const l = leg(w.trial, { "main.bench": "bench 1\n", "run.sh": "true\n", "REPORT.md": "# r\n" });
  const r = sh("check.sh", [l], w.env);
  const log = readFileSync(`${l}.run/check.txt`, "utf8");
  assert.equal(r.status, 0, log);
  assert.match(log, /PASS bench check main\.bench/);
  assert.match(log, /PASS run\.sh exists/);
  assert.match(log, /PASS REPORT\.md exists/);
  assert.doesNotMatch(log, /page|screenshot|console/);
  assert.match(log, /RESULT: 3\/3/);
});

test("check.sh on a headless leg fails without run.sh or REPORT.md, and never runs run.sh", () => {
  const w = world();
  const l = leg(w.trial, { "main.bench": "bench 1\n" });
  const r = sh("check.sh", [l], w.env);
  assert.equal(r.status, 1);
  const log = readFileSync(`${l}.run/check.txt`, "utf8");
  assert.match(log, /FAIL run\.sh missing/);
  assert.match(log, /FAIL REPORT\.md missing/);
  const l2 = leg(join(w.root, "t2"), { "main.bench": "bench 1\n", "run.sh": `touch ${w.root}/ran\n`, "REPORT.md": "x" });
  sh("check.sh", [l2], w.env);
  assert.throws(() => readFileSync(join(w.root, "ran")), "an untrusted script is read by hand, not run");
});
