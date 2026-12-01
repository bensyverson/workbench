// The one most serious problem, and how many errors and warnings there are.
export function layout({ diagnostics }, ui) {
  const errors = diagnostics.filter((d) => d.severity === "error");
  const warnings = diagnostics.length - errors.length;
  // The first error the kit lists; with no error, the first warning.
  const worst = errors.length > 0 ? errors[0] : diagnostics[0];
  const count = (n, word) => n + " " + word + (n === 1 ? "" : "s");

  return ui.col({ pad: 8, gap: 8, scroll: true, height: "fill" },
    ui.row({ gap: 12 },
      ui.text(count(errors.length, "error"), { bold: true, color: errors.length > 0 ? "bad" : "dim" }),
      ui.text(count(warnings, "warning"), { bold: true, color: warnings > 0 ? "warn" : "dim" })),
    worst ? card(worst, ui) : ui.text("Nothing is wrong.", { color: "good", wrap: true }));
}

function card(d, ui) {
  const isError = d.severity === "error";
  const known = Boolean(d.file) && typeof d.line === "number";
  const send = known ? { act: "reveal", with: { file: d.file, line: d.line } } : null;
  const place = d.file ? d.file + (typeof d.line === "number" ? ":" + d.line : "") : null;
  // A box takes `send` only when there is a line to show.
  const box = { pad: 8, gap: 6, background: "shade", line: true };

  return ui.col(send ? { ...box, send } : box,
    ui.text(isError ? "Most serious: error" : "Most serious: warning", { bold: true, color: isError ? "bad" : "warn", wrap: true }),
    ui.text(d.code + " · " + d.source, { color: "dim", wrap: true }),
    ui.text(d.message, { wrap: true }),
    d.fix ? ui.text("Fix: " + d.fix, { wrap: true }) : null,
    place ? ui.text(place, { color: "dim", wrap: true }) : null,
    send ? ui.button("Show line " + d.line, { send, tone: "accent" }) : null);
}

const warning = {
  source: "workbench",
  code: "S126",
  severity: "warning",
  message: "orbits.out.sends.lead.note is sent by 'orbits' and neither delivered nor left: no .wire starts from it, no .wireEach covers it and no .leave names it, so nothing is delivered from it",
  fix: "write .wire(orbits.out.sends.lead.note, lead.in.note), or .wireEach(orbits.out.sends) for every member, or .leave(orbits.out.sends.lead.note)",
  file: "workbench.js",
  line: 18,
  text: "S126 orbits.out.sends.lead.note is neither delivered nor left",
};
const error = {
  source: "lead",
  code: "B003",
  severity: "error",
  message: "no wave is named 'sawtooth'",
  fix: "write \"saw\"",
  file: "workbench.js",
  line: 8,
  text: "B003 no wave is named 'sawtooth'",
};
const placeless = {
  source: "studio",
  code: "H015",
  severity: "error",
  message: "the view threw while drawing",
  text: "H015 the view threw while drawing",
};

export const previews = {
  warnings: { size: [240, 600], snapshot: { diagnostics: [warning, { ...warning, line: 19 }] } },
  errorAfterWarning: { size: [240, 600], snapshot: { diagnostics: [warning, error, placeless] } },
  noLine: { size: [240, 600], snapshot: { diagnostics: [placeless] } },
  fileOnly: { size: [240, 600], snapshot: { diagnostics: [{ ...placeless, file: "workbench.js" }] } },
  clean: { size: [240, 600], snapshot: { diagnostics: [] } },
  narrowAndShort: { size: [160, 200], snapshot: { diagnostics: [warning] } },
};
