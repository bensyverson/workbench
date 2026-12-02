import { esc, frame, heading, MONO, DIM } from "./look.js";

const cell = (text, align = "right") => `<td style="padding:0 8px 0 0;text-align:${align}">${esc(text)}</td>`;

export function render(snapshot) {
  const s = snapshot.state;
  if (!s.grammarOk) return frame(heading("Rules and parse statistics") + `<div style="${DIM}">The grammar is not usable, so nothing ran.</div>`);
  const max = Math.max(1, ...s.ruleStats.map((r) => r.calls));
  const rows = s.ruleStats.map((r) =>
    `<tr>${cell(r.rule, "left")}${cell(r.line)}${cell(r.calls)}${cell(r.hits)}${cell(r.matches)}`
    + `<td style="width:80px"><div style="height:7px;background:#2d6cdf;opacity:.6;width:${Math.round((r.calls / max) * 100)}%"></div></td></tr>`).join("");
  const unused = s.ruleStats.filter((r) => r.calls === 0).length;
  const summary = `${s.steps.toLocaleString("en-US")} of ${s.budget.toLocaleString("en-US")} steps; ${s.memoHits} answers came from the memo`;
  return frame(
    heading("Rules and parse statistics", esc(summary))
    + `<div style="${DIM};font-size:12px">calls: how often a rule was tried. hits: answered from the memo (a packrat parser works out each rule at each place once). matches: tries that succeeded. ${unused} of ${s.ruleStats.length} rules were never tried.</div>`
    + `<div style="flex:1;overflow:auto"><table style="${MONO};border-collapse:collapse"><tr style="${DIM}"><td>rule</td><td style="padding-right:8px;text-align:right">line</td><td style="padding-right:8px;text-align:right">calls</td><td style="padding-right:8px;text-align:right">hits</td><td style="padding-right:8px;text-align:right">matches</td><td></td></tr>${rows}</table></div>`,
  );
}
