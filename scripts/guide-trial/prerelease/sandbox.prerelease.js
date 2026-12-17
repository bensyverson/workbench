// A real `pi` smoke prompt under each blind profile: the sandbox must leave pi (its config, sessions, the model server) working.
// Skipped off macOS, without pi, or with the model server down.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const wrapper = join(dir, "sandbox/with-sandbox.sh");

function skipReason() {
  if (process.platform !== "darwin") return "macOS only";
  if (spawnSync("pi", ["--version"], { encoding: "utf8" }).error) return "no pi on PATH";
  if (spawnSync("curl", ["-sf", "-m", "3", "http://127.0.0.1:8080/v1/models"]).status !== 0) return "the local model server is down";
  return false;
}

for (const profile of ["blind-strict", "blind"]) {
  test(`pi answers a smoke prompt under ${profile}`, { skip: skipReason(), timeout: 300000 }, () => {
    const parent = join(homedir(), "wb-trials");
    mkdirSync(parent, { recursive: true });
    const leg = realpathSync(mkdtempSync(join(parent, "sandbox-pi-")));
    try {
      const r = spawnSync(
        "bash",
        [wrapper, "--profile", profile, leg, "--", "pi", "-p", "--provider", "splash", "--model", "qwen4-35b-a3b", "--no-context-files", "Reply with the word ok and nothing else."],
        { cwd: leg, encoding: "utf8", timeout: 240000 },
      );
      assert.equal(r.status, 0, r.stderr);
      assert.match(r.stdout.toLowerCase(), /ok/);
    } finally {
      rmSync(leg, { recursive: true, force: true });
    }
  });
}
