import { esc, frame, heading, textarea, GOOD, BAD, WARN, MONO } from "./look.js";

export function render(snapshot) {
  const s = snapshot.state;
  const errors = s.problems.filter((p) => p.severity === "error");
  const warnings = s.problems.length - errors.length;
  const status = !s.grammarOk
    ? `<span style="color:${BAD}">${errors.length} problem${errors.length === 1 ? "" : "s"}</span>`
    : warnings > 0 ? `<span style="color:${WARN}">usable, ${warnings} warning${warnings === 1 ? "" : "s"}</span>` : `<span style="color:${GOOD}">usable</span>`;
  const first = s.problems.length > 0
    ? `<div style="${MONO};color:${s.grammarOk ? WARN : BAD}">line ${esc(s.problems[0].line)}: ${esc(s.problems[0].message)}</div>`
    : "";
  return frame(heading("Grammar", status) + textarea("grammar", 4096, s.grammar) + first);
}
