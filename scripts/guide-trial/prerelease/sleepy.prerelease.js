// check.sh's headless steps against the real `sleepy` (the fast suite stubs it: each run waits 4 s in the page, twice).
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, existsSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const hasSleepy = spawnSync("sh", ["-c", "command -v sleepy"]).status === 0;

test("check.sh loads a blank page in sleepy: console clean, shot.png written", { skip: !hasSleepy && "sleepy is not installed" }, () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-sleepy-")));
  const leg = join(root, "drums-haiku");
  mkdirSync(join(leg, "bin"), { recursive: true });
  mkdirSync(join(leg, "wb"));
  writeFileSync(join(leg, "main.bench"), "bench 1\n");
  writeFileSync(join(leg, "page.html"), "<html><body>ok</body></html>");
  writeFileSync(join(leg, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(leg, "bin/wb"), 0o755);
  const r = spawnSync("bash", [join(dir, "check.sh"), leg], { encoding: "utf8" });
  const log = readFileSync(`${leg}.run/check.txt`, "utf8");
  assert.equal(r.status, 0, log);
  assert.match(log, /PASS console: no errors or warnings/);
  assert.match(log, /PASS screenshot shot\.png/);
  assert.ok(existsSync(join(leg, "shot.png")));
});
