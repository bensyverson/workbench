// check.sh's native steps against the real release `wb` and a C compiler (each builds a generated C file of
// 0.4 to 0.8 MB, three times, and replays on the c engine: seconds a leg, too slow for the fast suite).
// A reference main.c per task (test/fixtures) passes every step; a main.c that prints the wrong thing fails the
// comparison and nothing else it should not.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const common = spawnSync("git", ["-C", dir, "rev-parse", "--path-format=absolute", "--git-common-dir"], { encoding: "utf8" }).stdout.trim();
const wb = join(process.env.WB_MAIN ?? dirname(common), "target/release/wb");
const skip = (!existsSync(wb) && "no release wb in the main checkout") || (spawnSync("sh", ["-c", "command -v cc"]).status !== 0 && "no cc");

for (const task of ["csvx", "habit-cli"]) {
  const leg = (/** @type {string} */ main) => {
    const trial = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-native-e2e-")));
    const env = { ...process.env, WB_TRIAL_DIR: trial };
    const s = spawnSync("bash", [join(dir, "setup.sh"), task, "sonnet"], { env, encoding: "utf8" });
    assert.equal(s.status, 0, s.stdout + s.stderr);
    const l = join(trial, `${task}-sonnet`);
    writeFileSync(join(l, "REPORT.md"), "# report\n");
    if (main.endsWith(".c")) copyFileSync(main, join(l, "main.c"));
    else writeFileSync(join(l, "main.c"), main);
    const r = spawnSync("bash", [join(dir, "check.sh"), l], { env, encoding: "utf8" });
    return { r, log: readFileSync(`${l}.run/check.txt`, "utf8") };
  };

  test(`${task}: the reference main.c passes every native step`, { skip }, () => {
    const { r, log } = leg(join(dir, `test/fixtures/${task}-main.c`));
    assert.equal(r.status, 0, log);
    assert.doesNotMatch(log, /^FAIL/m);
    assert.match(log, /PASS the leg's record replays on tree/);
    assert.match(log, /PASS the leg's record replays on c/);
  });

  test(`${task}: a main.c that prints the wrong thing fails the comparison and builds clean`, { skip }, () => {
    const { r, log } = leg('#include <stdio.h>\nint main(void) { puts("nope"); return 0; }\n');
    assert.equal(r.status, 1, log);
    assert.match(log, /FAIL .*output differs from wb run's text/);
    assert.match(log, /PASS main\.c compiles with -Wall -Wextra -Werror/);
    assert.match(log, /FAIL no record/);
  });

  test(`${task}: a main.c with a warning fails the -Wall -Wextra -Werror step`, { skip }, () => {
    const { r, log } = leg("int main(int argc, char **argv) { int unused; return 0; }\n");
    assert.equal(r.status, 1, log);
    assert.match(log, /FAIL main\.c under -Wall -Wextra -Werror/);
  });
}
