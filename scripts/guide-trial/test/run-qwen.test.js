// run.sh's qwen leg: the sandbox wrapping (SANDBOX, SANDBOX_PROFILE) and the ledger row. A fake `pi` that logs where it ran and
// whether it could read the main checkout, and a fake pi-ledger.py that logs its argv, stand in; the model server must be up
// (run.sh checks it), else these skip.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = realpathSync(join(dir, "../.."));
const serverUp = spawnSync("curl", ["-sf", "-m", "3", "http://127.0.0.1:8080/v1/models"]).status === 0;
const skip = process.platform !== "darwin" ? "macOS only" : serverUp ? false : "the local model server is down";

/** A leg `pendulum-qwen` under ~/wb-trials-like scratch, a fake pi and a fake ledger; returns paths and a runner. */
function world() {
  const parent = join(homedir(), "wb-trials");
  mkdirSync(parent, { recursive: true });
  const root = realpathSync(mkdtempSync(join(parent, "run-qwen-test-")));
  const leg = join(root, "leg");
  mkdirSync(join(leg, "wb"), { recursive: true });
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  // Prints a pi-like session line; records whether the main checkout's project/ was readable.
  writeFileSync(
    join(fake, "pi"),
    `#!/bin/bash\nif ls "${repoRoot}/project" > /dev/null 2>&1; then echo readable > "${leg}/saw.txt"; else echo blocked > "${leg}/saw.txt"; fi\necho '{"type":"session","id":"fake"}'\n`,
  );
  chmodSync(join(fake, "pi"), 0o755);
  const ledger = join(root, "pi-ledger.py");
  writeFileSync(ledger, `#!/usr/bin/env python3\nimport sys\nopen("${root}/ledger-args.txt", "w").write("\\n".join(sys.argv[1:]))\n`);
  const run = (extra = {}) =>
    spawnSync("bash", [join(dir, "run.sh"), "pendulum", "qwen"], {
      encoding: "utf8",
      timeout: 120000,
      env: { ...process.env, PATH: `${fake}:${process.env.PATH}`, LEG_DIR: leg, PI_LEDGER: ledger, LEG_TIMEOUT: "60", ...extra },
    });
  return { root, leg, run, runDir: `${leg}.run`, ledgerArgs: join(root, "ledger-args.txt") };
}

test("qwen runs sandboxed by default (blind-strict) and gets a pending ledger row", { skip }, () => {
  const w = world();
  try {
    const r = w.run({ LEG_KIND: "other", LEG_LEAVES: "a1,b2", LEG_TASK: "ladder rung 1" });
    assert.equal(r.status, 0, r.stderr + r.stdout);
    assert.equal(readFileSync(join(w.leg, "saw.txt"), "utf8").trim(), "blocked", "the leg's pi could not read the main checkout");
    assert.equal(readFileSync(join(w.runDir, "sandbox.txt"), "utf8").trim(), "blind-strict");
    const args = readFileSync(w.ledgerArgs, "utf8").split("\n");
    assert.equal(args[0], "add");
    assert.equal(args[1], join(w.runDir, "transcript.jsonl"));
    for (const [flag, value] of [["--project", "workbench"], ["--kind", "other"], ["--leaves", "a1,b2"], ["--task", "ladder rung 1"], ["--outcome", "pending"]]) {
      assert.equal(args[args.indexOf(flag) + 1], value, flag);
    }
  } finally {
    rmSync(w.root, { recursive: true, force: true });
  }
});

test("SANDBOX=0 runs qwen unwrapped; SANDBOX_PROFILE=light leaves the repo readable", { skip }, () => {
  const w = world();
  try {
    assert.equal(w.run({ SANDBOX: "0" }).status, 0);
    assert.equal(readFileSync(join(w.leg, "saw.txt"), "utf8").trim(), "readable");
    assert.equal(readFileSync(join(w.runDir, "sandbox.txt"), "utf8").trim(), "none");
    rmSync(w.runDir, { recursive: true, force: true });
    assert.equal(w.run({ SANDBOX_PROFILE: "light" }).status, 0);
    assert.equal(readFileSync(join(w.leg, "saw.txt"), "utf8").trim(), "readable");
    assert.equal(readFileSync(join(w.runDir, "sandbox.txt"), "utf8").trim(), "light");
  } finally {
    rmSync(w.root, { recursive: true, force: true });
  }
});

test("a missing pi-ledger.py is a warning, not a failure; the ledger's own failure too", { skip }, () => {
  const w = world();
  try {
    const r = w.run({ PI_LEDGER: join(w.root, "nope.py") });
    assert.equal(r.status, 0);
    assert.match(r.stdout, /warning: no .*nope\.py/);
    assert.ok(!existsSync(w.ledgerArgs));
  } finally {
    rmSync(w.root, { recursive: true, force: true });
  }
});
