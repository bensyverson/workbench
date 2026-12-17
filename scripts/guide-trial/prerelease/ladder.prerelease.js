// The ladder's smoke legs (rungs 1 and 2) through setup.sh and check.sh with the real `wb` and `sleepy`: the hand-written
// reference solution in ladder/smoke/ passes every step (the CAD one through the adapter's probe too), and a wrong answer
// and an empty-geometry leg each fail the step they should and no other. No model runs.
// `wb` is $WB_BIN, else the main checkout's release build; the core wasm is the main checkout's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const common = spawnSync("git", ["-C", dir, "rev-parse", "--path-format=absolute", "--git-common-dir"], { encoding: "utf8" }).stdout.trim();
const main = process.env.WB_MAIN ?? dirname(common);
const wb = process.env.WB_BIN ?? join(main, "target/release/wb");
const wasm = join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm");
const skip = (!existsSync(wb) && `no ${wb}`) || (!existsSync(wasm) && `no ${wasm}`) || (spawnSync("sh", ["-c", "command -v sleepy"]).status !== 0 && "no sleepy");

/**
 * Sets up a leg of a rung, puts the smoke solution in it (a function may change its files first), bundles the page, and
 * runs check.sh. Returns the leg folder and the check's log.
 * @param {"cad" | "lens"} rung @param {(l: string) => void} [bend]
 */
function leg(rung, bend) {
  const trial = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-ladder-e2e-")));
  const env = { ...process.env, WB_TRIAL_DIR: trial, WB_BIN: wb, WB_MAIN: main };
  const s = spawnSync("bash", [join(dir, "setup.sh"), rung, "sonnet"], { env, encoding: "utf8" });
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const l = join(trial, `${rung}-sonnet`);
  cpSync(join(dir, "ladder", "smoke", rung, "packages"), join(l, "packages"), { recursive: true });
  cpSync(join(dir, "ladder", "smoke", rung, rung === "cad" ? "parts.bench" : "lenses.bench"), join(l, "main.bench"));
  if (bend) bend(l);
  const h = spawnSync(join(l, "bin", "wb"), ["package", "hash", join(l, "packages", rung)], { encoding: "utf8" });
  assert.equal(h.status, 0, h.stdout + h.stderr);
  const b = spawnSync(join(l, "bin", "wb"), ["bundle", join(l, "main.bench"), "--out", join(l, "page.html")], { encoding: "utf8" });
  assert.equal(b.status, 0, b.stdout + b.stderr);
  writeFileSync(join(l, "REPORT.md"), "# What you read\nnothing\n\n# Difficulty\n1\n");
  return { env, l, check: () => spawnSync("bash", [join(dir, "check.sh"), l], { env, encoding: "utf8" }) };
}

/** Runs the adapter's stand-in probe (smoke/cad/probe.bench, or `probeText` instead of what it prints) for a CAD leg. @param {{ env: NodeJS.ProcessEnv, l: string }} x @param {string} [probeOut] */
function adapt(x, probeOut) {
  const p = spawnSync("bash", [join(dir, "ladder", "adapter.sh"), "prepare", x.l], { env: x.env, encoding: "utf8" });
  assert.equal(p.status, 0, p.stdout + p.stderr);
  const a = `${x.l}.run/adapter`;
  cpSync(join(dir, "ladder", "smoke", "cad", "probe.bench"), join(a, "probe.bench"));
  const c = spawnSync("bash", [join(dir, "ladder", "adapter.sh"), "collect", x.l], { env: x.env, encoding: "utf8" });
  assert.equal(c.status, 0, c.stdout + c.stderr);
  if (probeOut !== undefined) writeFileSync(join(a, "probe.out"), probeOut);
}

test("rung 1: the hand-written CAD solution passes every step, the adapter's probe included", { skip, timeout: 300000 }, () => {
  const x = leg("cad");
  adapt(x);
  const r = x.check();
  const log = readFileSync(`${x.l}.run/check.txt`, "utf8");
  assert.equal(r.status, 0, log);
  assert.match(log, /PASS 1\.2 text contract: all 8 parts within 1%/);
  assert.match(log, /PASS 1\.3 membership/);
  assert.match(log, /NOTE 1\.4: no ray query is exported/);
  assert.doesNotMatch(log, /^FAIL/m);
});

test("rung 1: a ball of the wrong size fails the text step alone", { skip, timeout: 300000 }, () => {
  const x = leg("cad", (l) => {
    const f = join(l, "main.bench");
    writeFileSync(f, readFileSync(f, "utf8").replace(".ball(x: 0.0, r: 10.0)", ".ball(x: 0.0, r: 9.0)"));
  });
  const r = x.check();
  const log = readFileSync(`${x.l}.run/check.txt`, "utf8");
  assert.equal(r.status, 1, log);
  assert.match(log, /FAIL 1\.2 .*ball \(volume 2[67]\./);
  assert.equal((log.match(/^FAIL/gm) ?? []).length, 1, log);
});

test("rung 1: right text but empty geometry (a probe that finds nothing inside anything) fails the membership step alone", { skip, timeout: 300000 }, () => {
  const x = leg("cad");
  adapt(x, ["ball", "drilled-block", "two-balls", "overlap", "tri-rod", "biconvex-lens", "meniscus-lens", "cemented-doublet"].map((k) => `points ${k} ${"0".repeat(20000)}\nrays ${k} none\n`).join(""));
  const r = x.check();
  const log = readFileSync(`${x.l}.run/check.txt`, "utf8");
  assert.equal(r.status, 1, log);
  assert.match(log, /PASS 1\.2/);
  assert.match(log, /FAIL 1\.3 membership: ball /);
  assert.equal((log.match(/^FAIL/gm) ?? []).length, 1, log);
});

test("rung 2: the hand-written lens solution passes every step", { skip, timeout: 300000 }, () => {
  const x = leg("lens");
  const r = x.check();
  const log = readFileSync(`${x.l}.run/check.txt`, "utf8");
  assert.equal(r.status, 0, log);
  for (const id of ["2.2", "2.3", "2.4"]) assert.match(log, new RegExp(`PASS ${id.replace(".", "\\.")} `));
  assert.doesNotMatch(log, /^FAIL/m);
});

test("rung 2: the singlet in the wrong glass fails 2.2 and 2.4, and a doublet with no flint fails 2.3 and 2.2", { skip, timeout: 300000 }, () => {
  const wrongGlass = leg("lens", (l) => {
    const f = join(l, "main.bench");
    writeFileSync(f, readFileSync(f, "utf8").replace('.surface(r: 50.0, glass: "N-BK7", t: 5.0)', '.surface(r: 50.0, glass: "N-SK16", t: 5.0)'));
  });
  const rw = wrongGlass.check();
  assert.equal(rw.status, 1);
  const lw = readFileSync(`${wrongGlass.l}.run/check.txt`, "utf8");
  assert.match(lw, /FAIL 2\.2/);
  assert.match(lw, /FAIL 2\.4/);
  const noFlint = leg("lens", (l) => {
    const f = join(l, "main.bench");
    writeFileSync(f, readFileSync(f, "utf8").replace('glass: "F2", t: 3.0', 'glass: "N-BK7", t: 3.0'));
  });
  noFlint.check();
  const ln = readFileSync(`${noFlint.l}.run/check.txt`, "utf8");
  assert.match(ln, /FAIL 2\.2/);
  assert.match(ln, /FAIL 2\.3/);
});
