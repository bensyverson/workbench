// The mechanical checks of a native leg (a task with a `.native` marker): builds the leg's main.c, runs it on
// the task's scenarios, compares its output with `wb run`'s `text` for the same actions, and replays the record
// of its own run. Prints `PASS <text>` / `FAIL <text>` lines for check.sh to count; exit 1 when any failed.
// Usage: node check.js <leg> <wb> <task> <repo> <run dir>      (<task>: csvx or habit-cli; marker: tasks/<task>.native)
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deepStrictEqual } from "node:assert";
import { HEADER, sample } from "./gen-sample.js";

const [leg, wb, task, repo, runDir] = process.argv.slice(2);
const here = dirname(fileURLToPath(import.meta.url));
const [source, prefix] = readFileSync(join(here, "..", "tasks", `${task}.native`), "utf8").trim().split("\n");
const bench = join(repo, /** @type {string} */ (source));
const cc = process.env.WB_CC || "cc";
const scratch = join(runDir, "native");
rmSync(scratch, { recursive: true, force: true });
mkdirSync(scratch, { recursive: true });
let failed = 0;

const say = (/** @type {boolean} */ ok, /** @type {string} */ text) => {
  if (!ok) failed++;
  console.log(`${ok ? "PASS" : "FAIL"} ${text.replace(/\s+/g, " ").slice(0, 400)}`);
  return ok;
};
const run = (/** @type {string} */ cmd, /** @type {string[]} */ args, /** @type {object} */ opts = {}) =>
  spawnSync(cmd, args, { cwd: leg, encoding: "utf8", timeout: 120000, ...opts });
const tail = (/** @type {import("node:child_process").SpawnSyncReturns<string>} */ r) => `${r.stdout}${r.stderr}`.trim().split("\n").slice(0, 3).join(" ");

// 1. main.c, warning-free; the folder's printed cc line builds it.
if (!say(existsSync(join(leg, "main.c")), "main.c exists")) process.exit(1);
const w = run(cc, ["-std=c11", "-Wall", "-Wextra", "-Werror", "-ffp-contract=off", "-fsyntax-only", "main.c"]);
say(w.status === 0, w.status === 0 ? "main.c compiles with -Wall -Wextra -Werror" : `main.c under -Wall -Wextra -Werror: ${tail(w)}`);
const printed = readFileSync(join(leg, "README"), "utf8").split("\n").find((l) => /^\s+cc /.test(l));
if (!say(Boolean(printed), "the folder's README prints a cc line")) process.exit(1);
const words = /** @type {string} */ (printed).trim().split(/\s+/);
const build = (/** @type {string} */ out, /** @type {string[]} */ extra = []) => {
  const args = words.slice(1);
  args[args.indexOf("-o") + 1] = out;
  return run(cc, [...extra, ...args]);
};
const bin = join(scratch, "leg");
const b = build(bin);
say(b.status === 0, b.status === 0 ? "the printed cc line builds main.c" : `the printed cc line: ${tail(b)}`);
if (b.status !== 0) process.exit(1);
const shim = join(scratch, "shim.h");
writeFileSync(shim, readFileSync(join(here, "record-shim.h"), "utf8").replaceAll("@P@", prefix));
const recBin = join(scratch, "leg-rec");
// The shim goes into main.c alone: it is compiled to an object by itself, then the printed line links that object.
const obj = join(scratch, "main-rec.o");
const flags = words.slice(1, words.indexOf("-o"));
const co = run(cc, [...flags, "-include", shim, "-I", leg, "-c", "main.c", "-o", obj]);
const linked = words.slice(1).map((a) => (a === "main.c" ? obj : a));
linked[linked.indexOf("-o") + 1] = recBin;
const rb = co.status === 0 ? run(cc, linked) : co;
say(rb.status === 0, rb.status === 0 ? "main.c builds again with the record shim" : `the record shim build: ${tail(rb)}`);

// 2. The reference: `wb run`'s text for the actions, as an `expect text=<prefix> value=` of the leg's output.
const quote = (/** @type {string} */ s) => `"${s.replaceAll("\\", "\\\\").replaceAll('"', '\\"').replaceAll("\n", "\\n")}"`;
const expectLine = (/** @type {string} */ out) => `expect text=${prefix} value=${quote(out.replace(/\n$/, ""))}`;
const wbRun = (/** @type {string[]} */ script, /** @type {string[]} */ flags = []) =>
  spawnSync(wb, ["run", bench, ...flags], { cwd: repo, input: `${script.join("\n")}\n`, encoding: "utf8", timeout: 120000 });
const reference = (/** @type {string} */ label, /** @type {import("node:child_process").SpawnSyncReturns<string>} */ r, /** @type {string[]} */ script, /** @type {string[]} */ flags = []) => {
  const ref = wbRun([...script, expectLine(r.stdout)], flags);
  const bad = ref.stdout.split("\n").find((l) => /^error /.test(l)) ?? ref.stderr;
  say(ref.status === 0, ref.status === 0 ? `${label}: the output equals wb run's text` : `${label}: output differs from wb run's text (${bad}) native: ${JSON.stringify(r.stdout.slice(0, 200))}`);
};

let lastRecord = "";
const record = (/** @type {string} */ name, /** @type {string[]} */ args, /** @type {Record<string, string>} */ env) => {
  const path = join(scratch, `${name}.json`);
  rmSync(path, { force: true });
  const r = run(recBin, args, { env: { ...process.env, ...env, NATIVE_RECORD: path } });
  if (existsSync(path)) lastRecord = path;
  return r;
};

if (task === "csvx") {
  const csv = join(scratch, "sample.csv");
  writeFileSync(csv, sample());
  const col = (/** @type {string} */ n) => HEADER.indexOf(n);
  const wait = "wait for=5";
  const drop = (/** @type {string} */ f) => [`drop el=explorer path=${f}`, wait];
  const sort = (/** @type {string} */ c, desc = false) => Array(desc ? 2 : 1).fill(`control name=act what=.sort at=${col(c)}`);
  const filter = (/** @type {string} */ c, /** @type {string} */ t) => [`control name=act what=.column at=${col(c)}`, `control name=query value=${quote(t)}`, wait];
  const page = (/** @type {number} */ n) => [wait, ...Array(n - 1).fill("control name=act what=.next"), wait];
  const cases = /** @type {[string, string[], string[]][]} */ ([
    ["plain", [], []],
    ["sort price --desc", ["--sort", "price", "--desc"], [...sort("price", true), wait]],
    ["filter city oslo", ["--filter", "city", "oslo"], filter("city", "oslo")],
    ["sort qty, page 3", ["--sort", "qty", "--page", "3"], [...sort("qty"), ...page(3)]],
    ["filter name an, sort name --desc, page 2", ["--filter", "name", "an", "--sort", "name", "--desc", "--page", "2"], [...filter("name", "an"), ...sort("name", true), ...page(2)]],
  ]);
  for (const [label, args, actions] of cases) {
    const r = run(bin, [csv, ...args]);
    reference(`csvx ${label}`, r, [...drop(csv), ...actions]);
    say(r.status === 0, `csvx ${label}: exit status ${r.status}, 0 wanted`);
  }
  const bad = { ragged: "a,b\n1,2\n3\n", empty: "" };
  for (const [name, text] of Object.entries(bad)) {
    const f = join(scratch, `${name}.csv`);
    writeFileSync(f, text);
    const r = run(bin, [f]);
    reference(`csvx ${name} file`, r, drop(f));
    say(r.status !== 0 && r.status !== null, `csvx ${name} file: exit status ${r.status}, a failure wanted`);
  }
  record("csvx", [csv, "--filter", "city", "oslo", "--sort", "price", "--page", "2"], {});
} else {
  const store = join(scratch, "store.json");
  const refStore = join(scratch, "ref-store.json");
  const day = (/** @type {string} */ iso) => Math.floor(Date.parse(iso) / 86400000);
  const env = (/** @type {string} */ now) => ({ ...process.env, HABIT_STORE: store, HABIT_NOW: now });
  const day1 = "2026-03-04T09:00:00Z";
  const day2 = "2026-03-05T08:00:00Z";
  const habit = (/** @type {string} */ now, /** @type {string[]} */ args) => run(bin, args, { env: env(now) });
  const typed = (/** @type {string} */ n) => [`control name=draft value=${n}`, "control name=add", "wait for=1"];
  const steps = [[day1, ["add", "Read"]], [day1, ["add", "Run"]], [day1, ["done", "Read"]]];
  for (const [now, args] of /** @type {[string, string[]][]} */ (steps)) {
    const r = habit(now, args);
    say(r.status === 0, `habit ${args.join(" ")} (day 1): exit status ${r.status}, 0 wanted`);
  }
  const l1 = habit(day1, ["list"]);
  reference("habit list, day 1", l1, [...typed("Read"), ...typed("Run"), `control name=check id=1 day=${day(day1)}`, "wait for=1"], ["--now", day1, "--store", refStore]);
  for (const n of ["Read", "Run"]) say(habit(day2, ["done", n]).status === 0, `habit done ${n} (day 2): exit status 0`);
  const l2 = habit(day2, ["list"]);
  reference("habit list, day 2", l2, [`control name=check id=1 day=${day(day2)}`, `control name=check id=2 day=${day(day2)}`, "wait for=1"], ["--now", day2, "--store", refStore]);
  let same = false;
  try {
    deepStrictEqual(JSON.parse(readFileSync(store, "utf8")), JSON.parse(readFileSync(refStore, "utf8")));
    same = true;
  } catch {}
  say(same, "the store file holds what wb run --store keeps for the same actions");
  const nope = habit(day2, ["done", "Nope"]);
  say(nope.status !== 0 && nope.status !== null && nope.stderr.length + nope.stdout.length > 0, `habit done of an unknown habit: exit status ${nope.status}, a failure with a message wanted`);
  const r = record("habit", ["list"], env(day2));
  say(r.status === 0, `habit list on the recording build: exit status ${r.status}`);
}

// 3. The record of the leg's own run replays on the tree and on c: exit 0.
if (!lastRecord) say(false, "no record: the leg's run wrote none (its main.c never opened a run, or the shim could not reach it)");
else {
  for (const engine of ["tree", "c"]) {
    const r = spawnSync(wb, ["bench", "play", bench, "--replay", lastRecord, "--engine", engine], { encoding: "utf8", timeout: 300000 });
    say(r.status === 0, r.status === 0 ? `the leg's record replays on ${engine} (exit 0)` : `replay on ${engine} exit ${r.status}: ${tail(r)}`);
  }
}
process.exit(failed ? 1 : 0);
