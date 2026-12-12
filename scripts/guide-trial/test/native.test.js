// A native task (tasks/<task>.native, stage 4 of the C export): the leg folder is what `wb export c` wrote, with the
// Program's source hidden; no wb/, no bin/, no page. A fake `claude` and a stub `wb` that can export stand in.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { sample, HEADER } from "../native/gen-sample.js";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");

// The stub's `export c <src> --out <dir>` writes a README with a cc line and a header; STUB_LEAK=1 also copies the source.
const STUB = `#!/bin/sh
if [ "$1" = export ]; then
  mkdir -p "$5"
  printf 'build:\\n\\n  cc -std=c11 -O1 -o csv main.c csv.c -lm\\n' > "$5/README"
  printf '/* csv.h */\\n' > "$5/csv.h"
  [ -n "$STUB_LEAK" ] && cp "$3" "$5/leak.bench"
  exit 0
fi
echo wb
`;

function world() {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-native-")));
  const main = join(root, "main");
  mkdirSync(join(main, "target/release"), { recursive: true });
  writeFileSync(join(main, "target/release/wb"), STUB);
  chmodSync(join(main, "target/release/wb"), 0o755);
  const fake = join(root, "fakebin");
  mkdirSync(fake);
  writeFileSync(join(fake, "claude"), "#!/bin/sh\nexit 0\n");
  chmodSync(join(fake, "claude"), 0o755);
  const trial = join(root, "trial");
  /** @type {Record<string, string | undefined>} */
  const env = { ...process.env, WB_MAIN: main, HOME: root, PATH: `${fake}:${process.env.PATH}`, WB_TRIAL_DIR: trial };
  delete env.ARM;
  return { env, trial };
}

const sh = (/** @type {string} */ script, /** @type {string[]} */ args, /** @type {Record<string, string | undefined>} */ env, extra = {}) =>
  spawnSync("bash", [join(dir, script), ...args], { env: { ...env, ...extra }, encoding: "utf8" });

for (const task of ["csvx", "habit-cli"]) {
  test(`${task}: setup writes the export folder alone, run.sh asks for main.c and teaches no flag`, () => {
    const w = world();
    const s = sh("setup.sh", [task, "sonnet"], w.env);
    assert.equal(s.status, 0, s.stdout + s.stderr);
    const leg = join(w.trial, `${task}-sonnet`);
    assert.ok(existsSync(join(leg, "README")) && existsSync(join(leg, "csv.h")));
    for (const absent of ["wb", "bin"]) assert.ok(!existsSync(join(leg, absent)), `${absent}/ must not be in a native leg`);
    assert.equal(existsSync(join(leg, "sample.csv")), task === "csvx");
    const run = `${leg}.run`;
    assert.equal(readFileSync(`${run}/deliverable.txt`, "utf8").trim(), "native");
    assert.equal(readFileSync(`${run}/native.txt`, "utf8").trim(), task);
    assert.equal(sh("run.sh", [task, "sonnet"], w.env).status, 0);
    const prompt = readFileSync(`${run}/prompt.txt`, "utf8");
    assert.match(prompt, /Write `main\.c`/);
    assert.doesNotMatch(prompt, /page\.html|\.\/wb|wb_cli|--now|--store|record|bench/i);
  });
}

test("a Program's source in the exported folder stops the setup and removes the leg", () => {
  const w = world();
  const s = sh("setup.sh", ["csvx", "haiku"], w.env, { STUB_LEAK: "1" });
  assert.equal(s.status, 2, s.stdout + s.stderr);
  assert.match(s.stdout, /holds the Program's source/);
  assert.ok(!existsSync(join(w.trial, "csvx-haiku")));
});

test("a native task runs under arm a only", () => {
  const w = world();
  const s = sh("setup.sh", ["csvx", "haiku"], w.env, { ARM: "b" });
  assert.equal(s.status, 2);
  assert.match(s.stdout, /native task: arm a only/);
});

test("hidden.js refuses a leaked source line and a .bench file, and accepts a clean folder", () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-hidden-")));
  const src = join(root, "src");
  const leg = join(root, "leg");
  mkdirSync(src);
  mkdirSync(leg);
  const line = "let answer = compute(first, second) + a_long_name";
  writeFileSync(join(src, "p.bench"), `// a comment line that is long enough to count but is skipped\n${line}\n`);
  const hide = () => spawnSync("node", [join(dir, "native/hidden.js"), leg, src], { encoding: "utf8" });
  writeFileSync(join(leg, "p.c"), "/* a comment line that is long enough to count but is skipped */\n");
  assert.equal(hide().status, 0, hide().stdout);
  writeFileSync(join(leg, "p.c"), `x = 1;\n  ${line}\n`);
  assert.equal(hide().status, 1);
  assert.match(hide().stdout, /1 of 1 source lines/);
  writeFileSync(join(leg, "p.c"), "x\n");
  writeFileSync(join(leg, "q.bench"), "bench 1\n");
  assert.match(hide().stdout, /holds Bench files/);
});

test("the sample CSV is 3,000 rows of the same bytes every time, with quoted and empty cells", () => {
  const text = sample();
  assert.equal(text, sample());
  const lines = text.trimEnd().split("\n");
  assert.equal(lines.length, 3001);
  assert.equal(lines[0], HEADER.join(","));
  assert.ok(text.includes('"red, large"'), "a quoted cell with a comma");
  assert.ok(/,\d+,,/.test(text), "an empty price");
});
