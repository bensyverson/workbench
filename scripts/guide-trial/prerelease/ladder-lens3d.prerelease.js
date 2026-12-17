// The rung 3 smoke leg (the lens in 3D) through setup.sh, the adapter and check.sh with the real `wb` and `sleepy`: the
// hand-written solution in ladder/smoke/lens3d/ passes every step, and a lens built wrong (two glasses swapped, one glass
// wrong, a surface shifted) fails the step it should. The probe is the smoke's stand-in; wrong variants change its
// prescription, which is what the probe measures. No model runs. `wb` is $WB_BIN, else the main checkout's release build.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..");
const common = spawnSync("git", ["-C", dir, "rev-parse", "--path-format=absolute", "--git-common-dir"], { encoding: "utf8" }).stdout.trim();
const main = process.env.WB_MAIN ?? dirname(common);
const wb = process.env.WB_BIN ?? join(main, "target/release/wb");
const wasm = join(main, "target/wasm32-unknown-unknown/release/wb_wasm.wasm");
const skip = (!existsSync(wb) && `no ${wb}`) || (!existsSync(wasm) && `no ${wasm}`) || (spawnSync("sh", ["-c", "command -v sleepy"]).status !== 0 && "no sleepy");
const smoke = join(dir, "ladder", "smoke", "lens3d");

/**
 * A leg of rung 3 in a private copy of the harness without the carry marker (the carried packages are the smoke's own),
 * with the adapter's stand-in probe (a function may change its text first) collected, and check.sh run.
 * @param {(probe: string) => string} [bend]
 */
function leg(bend = (p) => p) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "guide-trial-l3d-e2e-")));
  const copy = join(root, "copy", "scripts", "guide-trial");
  mkdirSync(dirname(copy), { recursive: true });
  cpSync(dir, copy, { recursive: true });
  symlinkSync(join(dir, "..", "release-wb"), join(root, "copy", "scripts", "release-wb"));
  rmSync(join(copy, "tasks", "lens3d.carry"));
  const env = { ...process.env, WB_TRIAL_DIR: join(root, "trial"), WB_BIN: wb, WB_MAIN: main };
  const s = spawnSync("bash", [join(copy, "setup.sh"), "lens3d", "sonnet"], { env, encoding: "utf8" });
  assert.equal(s.status, 0, s.stdout + s.stderr);
  const l = join(root, "trial", "lens3d-sonnet");
  cpSync(join(smoke, "packages"), join(l, "packages"), { recursive: true });
  cpSync(join(smoke, "lenses3d.bench"), join(l, "main.bench"));
  const h = spawnSync(join(l, "bin", "wb"), ["package", "hash", join(l, "packages", "lens3d")], { encoding: "utf8" });
  assert.equal(h.status, 0, h.stdout + h.stderr);
  const b = spawnSync(join(l, "bin", "wb"), ["bundle", join(l, "main.bench"), "--out", join(l, "page.html")], { encoding: "utf8" });
  assert.equal(b.status, 0, b.stdout + b.stderr);
  writeFileSync(join(l, "REPORT.md"), "# What you read\nnothing\n\n# Difficulty\n1\n");
  const p = spawnSync("bash", [join(copy, "ladder", "adapter.sh"), "prepare", l], { env, encoding: "utf8" });
  assert.equal(p.status, 0, p.stdout + p.stderr);
  const a = `${l}.run/adapter`;
  writeFileSync(join(a, "probe.bench"), bend(readFileSync(join(smoke, "probe.bench"), "utf8")));
  const c = spawnSync("bash", [join(copy, "ladder", "adapter.sh"), "collect", l], { env, encoding: "utf8" });
  assert.equal(c.status, 0, c.stdout + c.stderr);
  const r = spawnSync("bash", [join(copy, "check.sh"), l], { env, encoding: "utf8" });
  return { r, log: readFileSync(`${l}.run/check.txt`, "utf8") };
}

test("rung 3: the hand-written solution passes every step, the adapter's probe included", { skip, timeout: 600000 }, () => {
  const { r, log } = leg();
  assert.equal(r.status, 0, log);
  for (const id of ["3.2", "3.3", "3.4", "3.1"]) assert.match(log, new RegExp(`PASS ${id.replace(".", "\\.")} `));
  assert.match(log, /NOTE 3\.6 the delivered file holds 3 Programs/);
  assert.doesNotMatch(log, /^FAIL/m);
});

/** A replacement that must find its text: a variant that changed nothing would pass for the wrong reason. @param {string} text @param {string} from @param {string} to */
function swap(text, from, to) {
  assert.ok(text.includes(from), `the probe holds ${from}`);
  return text.replace(from, to);
}

test("rung 3: two swapped glasses, a wrong glass and a shifted surface each fail", { skip, timeout: 600000 }, () => {
  const swapped = leg((p) => swap(swap(p, 'glass: "N-BAF10", t: 10.0', 'glass: "TMP", t: 10.0'), 'glass: "N-FK5", t: 6.0', 'glass: "N-BAF10", t: 6.0').replace('"TMP"', '"N-FK5"'));
  assert.match(swapped.log, /FAIL 3\.2 axial membership: sonnar /);
  const wrong = leg((p) => swap(p, 'glass: "F2", t: 3.0', 'glass: "N-BK7", t: 3.0'));
  assert.match(wrong.log, /FAIL 3\.2 axial membership: cemented-doublet /);
  const shifted = leg((p) => swap(p, ".surface(r: 146.3, t: 0.4, semi: 31.5)", ".surface(r: 146.3, t: 0.7, semi: 31.5)"));
  assert.match(shifted.log, /FAIL 3\.3 off-axis membership: sonnar /);
  assert.match(shifted.log, /PASS 3\.4 element volumes/, "a shifted surface moves elements without changing them");
});
