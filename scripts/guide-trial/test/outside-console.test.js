// What a headless load of an outside page may print without failing the leg (outside/console.js), and check.sh's use
// of it and of the task's checker. A stub `wb` and a stub `sleepy`: no built wb and no browser.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { unreachable } from "../outside/console.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");

const own = "error     Failed to load resource: A server with the specified hostname could not be found. https://status.example.net/api/status.json";

test("the browser's own failure to load from a task's origin is not the leg's fault; anything else is", () => {
  assert.equal(unreachable("watcher", own), true);
  assert.equal(unreachable("watcher", "error     Fetch API cannot load https://hooks.example.org/notify due to access control checks."), true);
  assert.equal(unreachable("currency", "error     Failed to load resource: the network is down https://rates.example.net/v1/latest?base=EUR"), true);
  assert.equal(unreachable("currency", own), false);
  assert.equal(unreachable("watcher", "error     Failed to load resource: not found https://fonts.example.com/a.woff"), false);
  assert.equal(unreachable("watcher", "error     TypeError: undefined is not a function at https://status.example.net"), false);
  assert.equal(unreachable("watcher", "error     Failed to load resource: x https://status.example.net.evil.example/"), false);
  assert.equal(unreachable("triage", own), false);
});

const noModel = "warn      main.bench 1:1 WB009 warning: this place does not offer everything the Program uses: host.model is not offered here: an ask is refused `.notOffered`; host.tool is not offered here: a tool call is refused `.notOffered`";

test("an artifact page opened from a file says it has no model or connector: not the leg's fault", () => {
  assert.equal(unreachable("triage", noModel), true);
  assert.equal(unreachable("watcher", noModel), false);
  assert.equal(unreachable("triage", `${noModel}; host.net.call is not offered here: a fetch is refused`), false);
  assert.equal(unreachable("triage", "warn      main.bench 3:1 W007 an attribute on the wrong tag"), false);
});

/** A checked outside leg whose console prints `lines`. @param {string} task @param {string[]} lines */
function checked(task, lines) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "outside-check-")));
  const leg = join(root, `${task}-haiku`);
  for (const d of [join(leg, "bin"), join(leg, "wb"), join(root, "fake"), `${leg}.run`]) mkdirSync(d, { recursive: true });
  writeFileSync(join(leg, "bin/wb"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(leg, "bin/wb"), 0o755);
  writeFileSync(join(leg, "main.bench"), "pub let a = A()\n");
  writeFileSync(join(leg, "page.html"), "<!DOCTYPE html>");
  writeFileSync(join(root, "console.txt"), lines.map((l) => `${l}\n`).join(""));
  writeFileSync(join(root, "fake/sleepy"), `#!/bin/sh\nif [ "$1" = console ]; then cat ${join(root, "console.txt")}; else while [ $# -gt 1 ]; do [ "$1" = --out ] && : > "$2"; shift; done; fi\n`);
  chmodSync(join(root, "fake/sleepy"), 0o755);
  writeFileSync(`${leg}.run/outside.txt`, `${task}\n`);
  spawnSync("bash", [join(dir, "check.sh"), leg], { env: { ...process.env, PATH: `${join(root, "fake")}:${process.env.PATH}` }, encoding: "utf8" });
  return readFileSync(`${leg}.run/check.txt`, "utf8");
}

test("check.sh passes an outside page's console over its own origins, and runs the task's checker", () => {
  const log = checked("watcher", [own]);
  assert.match(log, /^PASS console/m);
  // the stub wb says nothing, so the checker says it could not run: one FAIL, never silence
  assert.match(log, /^FAIL the Program does not open/m);
  assert.match(log, /^RESULT: \d+\/\d+/m);
});

test("check.sh still fails an outside page for any other console error", () => {
  assert.match(checked("watcher", [own, "error     TypeError: boom"]), /^FAIL console: error +TypeError: boom/m);
});
