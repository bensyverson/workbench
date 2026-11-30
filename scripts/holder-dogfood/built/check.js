// The built holder dogfood's checker: node check.js <leg dir> [<file>.js]
// It runs from a leg's kit snapshot (setup.js), where `given/` holds the packages the leg was handed. It judges the
// packages (scripts/pkg-trial), plays each composing file with `wb run` and prints every diagnostic the run gives.
// It does not judge what a file is meant to do: that is read by hand.

import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { checkPackageDir } from "../../pkg-trial/checker/index.js";
import { TASKS } from "./tasks.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const WB = join(HERE, "../../wb/wb.js");

const USAGE = `usage: check.sh              (everything: your packages, ${TASKS.orbits.files.join(", ")} and REPORT.md)
       check.sh <file>.js    (plays that one composing file in your folder)

Exit 0: no violations (warnings do not fail). 1: violations. 2: bad invocation. 3: the checker itself failed.`;

/** @param {string} dir @returns {string[]} every file under dir, relative, dotfiles left out */
function walk(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.name.startsWith(".") ? [] : e.isDirectory() ? walk(join(dir, e.name)).map((f) => join(e.name, f)) : [e.name])).sort();
}

/** The lines one text has and the other lacks. @param {string} was @param {string} is */
function changedLines(was, is) {
  const a = was.split("\n");
  const b = is.split("\n");
  return [...a.filter((l) => !b.includes(l)).map((l) => `- ${l}`), ...b.filter((l) => !a.includes(l)).map((l) => `+ ${l}`)];
}

/**
 * Plays one composing file with `wb run`.
 * @param {string} dir @param {string} file
 */
function play(dir, file) {
  /** @type {string} */
  let out;
  let status = 0;
  try { out = execFileSync(process.execPath, [WB, "run", file, "--json"], { cwd: dir, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }); } catch (e) {
    const err = /** @type {{ stdout?: string, stderr?: string, status?: number }} */ (e);
    out = err.stdout ?? "";
    status = err.status ?? 5;
    if (!out.trim()) return { status, rows: [`wb exited ${status}: ${err.stderr ?? ""}`], codes: ["WB"], warnings: [] };
  }
  const envelope = JSON.parse(out.trim().split("\n").pop() ?? "");
  const report = envelope.result ?? {};
  /** @type {string[]} */
  const rows = [];
  /** @type {string[]} */
  const codes = [];
  /** @type {string[]} */
  const warnings = [];
  for (const d of report.diagnostics ?? []) {
    const place = d.file ? `${d.file}${d.line ? `:${d.line}` : ""}: ` : "";
    rows.push(`  ${place}${d.severity} ${d.code}  part: ${d.part ?? "-"}  member: ${d.member === undefined ? "-" : `${d.port}.${d.member}`}${d.T === undefined || d.T === null ? "" : `  at T=${d.T}`}\n    ${d.message}`);
    if (d.fix) rows.push(`    fix: ${d.fix}`);
    // a wire's two ends are only in the printed form
    for (const l of String(d.text ?? "").split("\n")) if (/^\s+(from|to):/.test(l)) rows.push(`  ${l}`);
    (d.severity === "warning" ? warnings : codes).push(d.code);
  }
  if (!envelope.ok) {
    rows.push(`  ${envelope.error.code}: ${envelope.error.message}`);
    if (!codes.length) codes.push(envelope.error.code);
  }
  for (const p of report.parts ?? []) rows.push(`  ${p.state.padEnd(8)} ${p.name}${p.code ? `  ${p.code}` : ""}`);
  if (report.played) rows.push(`  played ${report.played.seconds ?? 0} s, seed ${report.played.seed}, no inputs`);
  if (status !== 0 && !codes.length) codes.push(`exit ${status}`);
  return { status, rows, codes, warnings };
}

/** @param {string[]} argv @returns {Promise<number>} */
async function main(argv) {
  if (argv.length < 1 || argv.length > 2 || argv.some((a) => a.startsWith("-"))) { console.log(USAGE); return argv.includes("--help") ? 0 : 2; }
  const dir = resolve(argv[0]);
  const only = argv[1];
  const name = /** @type {keyof typeof TASKS} */ (readFileSync(join(HERE, "task-name"), "utf8").trim());
  const task = TASKS[name];
  const log = process.env.HOLDER_TRIAL_LOG;
  const entry = { time: new Date().toISOString(), only: only ?? null, violations: /** @type {string[]} */ ([]), warnings: /** @type {string[]} */ ([]) };
  /** @param {string} code @param {string} message */
  const violation = (code, message) => { entry.violations.push(code); console.log(`${code}: ${message}`); };

  if (!only) {
    const givenDir = join(HERE, "given");
    for (const g of task.given) {
      if (!existsSync(join(dir, g))) { violation("G001", `the package folder ${g}/ is gone`); continue; }
      const was = walk(join(givenDir, g));
      const is = walk(join(dir, g));
      const changed = [...new Set([...was, ...is])].filter((f) => !was.includes(f) || !is.includes(f) || readFileSync(join(givenDir, g, f), "utf8") !== readFileSync(join(dir, g, f), "utf8"));
      if (!changed.length) continue;
      if (!task.extensible.includes(g)) { violation("G001", `${g}/ is a given package and was changed (${changed.join(", ")}): put it back as it was`); continue; }
      console.log(`note: you changed ${g}/, which this task allows. The lines:`);
      for (const f of changed.filter((f) => f !== "wb-package.json")) {
        const before = was.includes(f) ? readFileSync(join(givenDir, g, f), "utf8") : "";
        const after = is.includes(f) ? readFileSync(join(dir, g, f), "utf8") : "";
        console.log(`  ${g}/${f}\n${changedLines(before, after).map((l) => `    ${l}`).join("\n")}`);
      }
    }
    const packages = readdirSync(dir).filter((f) => statSync(join(dir, f)).isDirectory() && existsSync(join(dir, f, "wb-package.json"))).sort();
    const yours = packages.filter((p) => !task.given.includes(p));
    if (task.builds && !yours.length) violation("G002", "there is no package of yours: a folder beside the composing files holding a wb-package.json");
    console.log(`packages: ${packages.join(", ")}`);
    for (const p of packages) {
      const r = await checkPackageDir(join(dir, p));
      for (const d of r.diagnostics) violation(d.code, `${p}/${d.file}:${d.line}: ${d.message}\n  fix: ${d.fix}`);
      console.log(`  ${p}: ${r.diagnostics.length ? "has violations" : `loads; ${r.tests.run} tests run`}`);
    }
  }

  for (const file of only ? [relative(dir, resolve(dir, only))] : task.files) {
    console.log(`\n== wb run ${file}`);
    if (!existsSync(join(dir, file))) { violation("G003", `${file} is not in your folder`); continue; }
    const r = play(dir, file);
    for (const row of r.rows) console.log(row);
    entry.violations.push(...r.codes);
    entry.warnings.push(...r.warnings);
  }

  if (!only) {
    const report = existsSync(join(dir, "REPORT.md")) ? readFileSync(join(dir, "REPORT.md"), "utf8") : null;
    if (report === null) violation("G004", "there is no REPORT.md");
    else for (const s of task.sections) if (!report.split("\n").some((l) => /^#+\s/.test(l) && l.toLowerCase().includes(s.toLowerCase()))) violation("G004", `REPORT.md has no heading "${s}"`);
  }

  console.log(`\n${entry.violations.length} violation${entry.violations.length === 1 ? "" : "s"}, ${entry.warnings.length} warning${entry.warnings.length === 1 ? "" : "s"}`);
  if (log) appendFileSync(log, `${JSON.stringify(entry)}\n`);
  return entry.violations.length ? 1 : 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = await main(process.argv.slice(2)).catch((e) => { console.error(`the checker itself failed: ${e instanceof Error ? e.message : e}`); return 3; });
}
