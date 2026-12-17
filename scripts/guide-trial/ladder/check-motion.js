// The rung A (motion) checks of design section 3: the page draws something (A.1, with check.sh's own steps), the
// adapter's probe against the time law (A.2), and three findings a person reads: what the leg did with the package it
// was handed (A.3, carry-diff.js), how time enters the source (A.4) and whether the scene exports to a macOS window
// (A.5, `wb export c --platform macos`). Prints PASS / FAIL / NOTE lines for check.sh.
// Usage: node check-motion.js <leg> <wb> <entry> <run dir>      (a probe's output is <run dir>/adapter/probe.out when the adapter ran)
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { classify, filesUnder, k006 } from "./carry-diff.js";
import { isMain, programsOf, reporter, shotInk } from "./common.js";
import { compareMotion, parseMotion } from "./motion-spec.js";

/** At most this many Programs are exported for A.5 (a leg's file may hold many). */
const EXPORT_MAX = 6;

/**
 * A.4: how time enters the leg's source, as a person reads it: what a heuristic scan of its `.bench` files finds. A clock
 * (`.frame` or `.tick`) means a clocked Program; a `t` or `time` field of a builder means a value input.
 * @param {string} leg @returns {string[]} one phrase per finding, each with its file and line
 */
export function timeEntries(leg) {
  /** @type {string[]} */
  const out = [];
  const files = filesUnder(leg).filter((f) => f.endsWith(".bench") && !/^(wb|bin|\.wb-bin|\.claude)\//.test(f));
  for (const f of files) {
    const text = readFileSync(join(leg, f), "utf8");
    const at = (/** @type {number} */ i) => `${f}:${text.slice(0, i).split("\n").length}`;
    for (const m of text.matchAll(/fn\s+clock\s*\([^)]*\)\s*->\s*Clock\s*\{\s*return\s+(\.\w+)/g)) {
      if (m[1] !== ".demand") out.push(`a clocked Program (${m[1]}) in ${at(m.index ?? 0)}`);
    }
    // a builder's field is an input from outside; a `t` in a record the Program keeps (its State) is the clock's own
    for (const b of text.matchAll(/\bbuilder\s+\w+\s*\{([^}]*)\}/g)) {
      const fields = b[1].matchAll(/^\s*(t|time)\s*:\s*f64\b/gm);
      for (const m of fields) out.push(`a value input \`${m[1]}\` in ${at((b.index ?? 0) + b[0].indexOf(b[1]) + (m.index ?? 0))}`);
    }
  }
  return out;
}

const [leg, wb, entry, runDir] = process.argv.slice(2);
if (isMain(import.meta.url)) main();

function main() {
  const r = reporter();
  const shot = shotInk(leg);
  if (shot === null) r.note("no shot.png to look at (sleepy did not make one)");
  else r.say(shot.ok, shot.ok ? `A.1 shot.png shows something (${shot.colors} colors; judge it by eye)` : `A.1 shot.png is blank (${shot.colors} color(s)): the page draws nothing`);

  const probePath = join(runDir, "adapter", "probe.out");
  if (!existsSync(probePath)) {
    r.note(`A.2 pending: no ${probePath} (the adapter has not run: ladder/adapter.sh)`);
  } else {
    const c = compareMotion(parseMotion(readFileSync(probePath, "utf8")));
    if (c.status === "missing") r.say(false, "A.2 membership: the adapter could not ask the package for a part at a time (it printed `missing motion`; its PROBE-REPORT.md says why)");
    else if (c.status === "ok") r.say(true, "A.2 membership: at t = 0, 0.5, 1 and 2 s every point agrees with the oracle (the block's faces within 0.05 mm, the ball on its circle within 1 mm)");
    else r.say(false, `A.2 membership: ${c.failures.join("; ")}${c.status === "bad" ? "" : " (the probe's own output, not the package)"}`);
    if (c.wrapped) r.note("A.2: at t = 2 s the scene had already started over (a loop wraps at the end of its pass): accepted");
  }

  if (!existsSync(join(`${leg}.run`, "carried.json"))) r.note("A.3: no carried.json in the run folder (setup.sh writes it from tasks/motion.carry)");
  else {
    for (const row of classify(leg)) r.note(`A.3 carried package: ${row.cls} ${row.name}: ${row.note}`);
    const k = k006(leg);
    if (k > 0) r.note(`A.3: ${k} K006 finding(s) (a stale package hash) in the transcript`);
  }

  const entries = timeEntries(leg);
  r.note(`A.4 how time enters: ${entries.length > 0 ? `${entries.join("; ")} (a scan of the source: read it)` : "no clock and no `t` field found: read the source"}`);

  const programs = programsOf(wb, entry, leg);
  if (programs.length === 0) r.note("A.5 export c --platform macos: no Program to export (wb bench play lists none)");
  for (const p of programs.slice(0, EXPORT_MAX)) {
    const out = mkdtempSync(join(tmpdir(), "motion-export-"));
    const e = spawnSync(wb, ["export", "c", entry, "--platform", "macos", "--program", p, "--out", out], { cwd: leg, encoding: "utf8", timeout: 300000 });
    rmSync(out, { recursive: true, force: true });
    const said = `${e.stdout}\n${e.stderr}`.split("\n").map((l) => l.trim()).filter((l) => l !== "");
    if (e.status === 0) r.note(`A.5 export c --platform macos --program ${p}: ${(said.find((l) => /^wrote /.test(l)) ?? "exported").replace(/ to \S+$/, "")}`);
    else r.note(`A.5 export c --platform macos --program ${p}: refused: ${said[0] ?? `exit ${e.status}`}`);
  }
  if (programs.length > EXPORT_MAX) r.note(`A.5: ${programs.length - EXPORT_MAX} more Program(s) not exported`);
  process.exit(r.failed > 0 ? 1 : 0);
}
