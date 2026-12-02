import { esc, frame, heading, chip, GOOD, BAD, WARN, MONO, DIM } from "./look.js";

export function render(snapshot) {
  const s = snapshot.state;
  const parts = [];
  for (const p of s.problems) {
    const color = p.severity === "error" ? BAD : WARN;
    parts.push(`<div style="color:${color}"><b>${p.severity === "error" ? "grammar, line" : "warning, line"} ${esc(p.line)}:</b> ${esc(p.message)}</div>`);
  }
  if (s.grammarOk) {
    if (s.gaveUp !== "") parts.push(`<div style="color:${BAD}"><b>The parse stopped:</b> ${esc(s.gaveUp)}</div>`);
    else if (!s.parsed) {
      parts.push(`<div style="color:${BAD}"><b>Parse error at line ${esc(s.errorLine)}, column ${esc(s.errorColumn)}</b> (character ${esc(s.errorIndex)})</div>`);
      parts.push(`<div>found ${esc(s.errorFound)}; this could have come next:</div>`);
      parts.push(`<div>${s.expected.length ? s.expected.map((e) => chip(e, BAD)).join("") : `<span style="${DIM}">nothing: no rule got this far</span>`}</div>`);
      parts.push(`<pre style="${MONO};margin:2px 0;color:${BAD}">${esc(s.errorLineText)}\n${esc(s.errorCaret)}</pre>`);
    } else parts.push(`<div style="color:${GOOD}">The grammar is usable and the source parses.</div>`);
  } else if (s.problems.length === 0) parts.push(`<div style="${DIM}">The grammar has no rules.</div>`);
  return frame(heading("Errors", s.problems.length ? `${s.problems.length} grammar note${s.problems.length === 1 ? "" : "s"}` : "") + `<div style="flex:1;overflow:auto">${parts.join("")}</div>`);
}
