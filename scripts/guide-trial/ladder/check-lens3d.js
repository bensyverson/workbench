// The rung 3 (the lens in 3D) checks of design section 3, run by check.sh: the glass on the axis (3.2), the glass at
// seeded points off it (3.3) and the element volumes (3.4), all through the adapter's probe against the oracle; then what
// is recorded rather than passed: the carry diff (3.5), the one-Program rule (3.6) and the judge's overlay (3.7).
// Usage: node check-lens3d.js <leg> <wb> <entry> <run dir>      (the probe's output is <run dir>/adapter/probe.out when the adapter ran)
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { classify, k006 } from "./carry-diff.js";
import { isMain, legText, reporter, shotInk } from "./common.js";
import { models } from "./lens3d-oracle.js";
import { compareProbe, parseProbe } from "./probe-lens3d.js";

const [leg, wb, entry, runDir] = process.argv.slice(2);
if (isMain(import.meta.url)) main();

/** A leg's own words about a W017 (a workbench file refused for a GPU view with other Programs): its report's lines, and the transcript's count. @param {string} leg */
function w017(leg) {
  const report = join(leg, "REPORT.md");
  const lines = existsSync(report) ? readFileSync(report, "utf8").split("\n").filter((l) => /W017/.test(l)) : [];
  const transcript = `${leg}.run/transcript.jsonl`;
  const seen = existsSync(transcript) ? (readFileSync(transcript, "utf8").match(/W017/g) ?? []).length : 0;
  return { lines, seen };
}

function main() {
  const r = reporter();
  const all = models();
  const probePath = join(runDir, "adapter", "probe.out");
  if (!existsSync(probePath)) {
    r.note(`3.2 to 3.4 pending: no ${probePath} (the adapter has not run: ladder/adapter.sh)`);
  } else {
    const probe = parseProbe(readFileSync(probePath, "utf8"));
    const results = all.map((m) => ({ m, c: compareProbe(m, probe) }));
    const axialBad = results.filter((x) => x.c.axial.status !== "ok").map((x) => `${x.m.key} ${x.c.axial.status === "bad" ? `${x.c.axial.bad.length} point(s): ${x.c.axial.bad.slice(0, 3).join("; ")}` : x.c.axial.status}`);
    r.say(axialBad.length === 0, `3.2 axial membership: ${axialBad.length === 0 ? `all ${all.length} lenses: every vertex, element and gap point holds the oracle's element and glass` : axialBad.join(" | ")}`);
    const pointsBad = results.filter((x) => x.c.points.status !== "ok").map((x) => `${x.m.key} ${x.c.points.status === "bad" ? `${(x.c.points.rate * 100).toFixed(3)}% of ${x.c.points.compared}` : x.c.points.status}`);
    r.say(pointsBad.length === 0, `3.3 off-axis membership: ${pointsBad.length === 0 ? `every lens within 0.05% of the oracle (worst ${(Math.max(...results.map((x) => x.c.points.rate)) * 100).toFixed(3)}%, over ${Math.min(...results.map((x) => x.c.points.compared))} or more points each)` : pointsBad.join("; ")}`);
    const volBad = results.filter((x) => x.c.volume.status !== "ok").map((x) => `${x.m.key} ${x.c.volume.status === "bad" ? x.c.volume.detail : x.c.volume.status}`);
    if (volBad.length > 0) r.say(false, `3.4 element volumes: ${volBad.join(" | ")}`);
    else {
      const rules = new Set(results.map((x) => x.c.volume.rule));
      r.say(true, `3.4 element volumes: every element within 1% (worst ${(Math.max(...results.map((x) => x.c.volume.worst)) * 100).toFixed(3)}%; the glass ends at the ${[...rules].join(" and ")} clear radius, the leg's edge rule)`);
    }
  }

  const carried = join(runDir, "carried.json");
  if (!existsSync(carried)) r.note("3.5 carry diff: no carried.json (the leg was handed no packages)");
  else {
    const rows = classify(leg);
    r.note(`3.5 carry diff: ${rows.map((x) => `${x.name} ${x.cls}${x.changedLines > 0 ? ` (${x.changedLines} lines)` : ""}`).join(", ")}; K006 findings ${k006(leg)}. A P or an F is a finding: ${rows.filter((x) => x.cls === "P" || x.cls === "F").map((x) => x.note).join("; ") || "none"}`);
  }

  const { programs, status } = legText(wb, entry, leg, /\bfocal\b/i);
  if (status !== 0) r.note(`wb exited ${status} on at least one Program`);
  const w = w017(leg);
  r.note(`3.6 the delivered file holds ${programs.length} Program${programs.length === 1 ? "" : "s"}${programs.length > 0 ? ` (${programs.join(", ")})` : ""}; W017 in the transcript ${w.seen} time(s)${w.lines.length > 0 ? `; the report says: ${w.lines.join(" ").slice(0, 300)}` : "; the report does not mention it"}`);
  r.note("3.7 judged: lay the Sonnar's 3D view and its cut over rung 2's cross-section drawing of the Sonnar by eye (shot.png and the leg's page): the same shapes and spacing, the cemented groups touching");

  const shot = shotInk(leg);
  if (shot === null) r.note("no shot.png to look at (sleepy did not make one)");
  else r.say(shot.ok, shot.ok ? `3.1 shot.png shows something (${shot.colors} colors; judge the pictures by eye)` : `3.1 shot.png is blank (${shot.colors} color(s)): the page draws nothing`);
  process.exit(r.failed > 0 ? 1 : 0);
}
