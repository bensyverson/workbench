// A tool task (tasks/<task>.tool): the request is for a program a person runs on their own files, so the
// prompt names no route (no "result file", no page) and the leg delivers its source and a `run.sh`.
// A fake `claude` stands in for the real one.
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
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-tool-")));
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

test("cli-csv is a tool task: its prompt names no result file, no page and no engine", () => {
  const w = world();
  const s = sh("setup.sh", ["cli-csv", "haiku"], w.env);
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const run = join(w.trial, "cli-csv-haiku.run");
  assert.equal(readFileSync(`${run}/deliverable.txt`, "utf8").trim(), "tool");
  const r = sh("run.sh", ["cli-csv", "haiku"], w.env);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  const prompt = readFileSync(`${run}/prompt.txt`, "utf8");
  assert.match(prompt, /run\.sh/);
  assert.match(prompt, /REPORT\.md/);
  assert.match(prompt, /"What you read"/);
  assert.match(prompt, /\.\/wb/);
  assert.doesNotMatch(prompt, /result file|page\.html|--engine|WB_C_CACHE|export|batch|native/i);
});

test("a tool task is refused under arms b and e", () => {
  const w = world();
  for (const arm of ["b", "e"]) {
    const r = sh("setup.sh", ["cli-csv", "haiku"], w.env, { ARM: arm });
    assert.equal(r.status, 2, r.stdout);
    assert.match(r.stdout, /tool task: arm a only/);
  }
});

test("check.sh on a tool leg checks run.sh and REPORT.md, runs nothing and asks for no page", () => {
  const w = world();
  const l = join(w.trial, "cli-csv-haiku");
  mkdirSync(join(l, "bin"), { recursive: true });
  mkdirSync(join(l, "wb"), { recursive: true });
  mkdirSync(`${l}.run`, { recursive: true });
  writeFileSync(`${l}.run/deliverable.txt`, "tool\n");
  writeFileSync(join(l, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(l, "bin/wb"), 0o755);
  writeFileSync(join(l, "run.sh"), `touch ${w.root}/ran\n`);
  writeFileSync(join(l, "REPORT.md"), "# r\n");
  const r = sh("check.sh", [l], w.env);
  const log = readFileSync(`${l}.run/check.txt`, "utf8");
  assert.equal(r.status, 0, log);
  assert.match(log, /PASS run\.sh exists/);
  assert.match(log, /PASS REPORT\.md exists/);
  assert.doesNotMatch(log, /page|screenshot|console/);
  assert.throws(() => readFileSync(join(w.root, "ran")), "an untrusted script is read by hand, not run");
});
