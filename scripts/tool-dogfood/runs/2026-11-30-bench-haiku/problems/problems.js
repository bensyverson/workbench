// The worst problem: the first error the kit lists, else the first warning. Pure, and imports nothing.

function worstOf(all) {
  return all.find((d) => d.severity === "error") ?? all.find((d) => d.severity === "warning") ?? all[0];
}

function plural(n, one, many) {
  return `${n} ${n === 1 ? one : many}`;
}

export function layout(snapshot, ui) {
  const all = snapshot.diagnostics;
  if (all.length === 0) {
    return ui.col({ pad: 8 }, ui.text("Nothing is wrong.", { color: "good", bold: true }));
  }
  const errors = all.filter((d) => d.severity === "error").length;
  const warnings = all.filter((d) => d.severity === "warning").length;
  const worst = worstOf(all);
  const hasLine = typeof worst.file === "string" && typeof worst.line === "number";
  const where = hasLine
    ? ui.button(`${worst.file}:${worst.line}`, { send: { act: "reveal", with: { file: worst.file, line: worst.line } } })
    : typeof worst.file === "string" ? ui.text(worst.file, { color: "dim" }) : null;
  return ui.col({ gap: 8, pad: 8, scroll: true, height: "fill" },
    ui.text(`${plural(errors, "error", "errors")}, ${plural(warnings, "warning", "warnings")}`, { bold: true }),
    ui.col({ gap: 4, pad: 8, background: "shade" },
      ui.text(`${worst.severity} ${worst.code} · ${worst.source}`, { color: worst.severity === "error" ? "bad" : "warn", bold: true }),
      ui.text(worst.message, { wrap: true }),
      worst.fix ? ui.text(`fix: ${worst.fix}`, { color: "dim", wrap: true }) : null,
      where,
    ),
  );
}

const warningOne = {
  code: "S120", severity: "warning", source: "composition",
  message: "part 'head' (transport) declares the Control 'tempo', and nothing wires head.in.tempo, so the person cannot play it in this workbench",
  fix: "wire it: .wire(page.out.tempo, head.in.tempo), or wire that input from another part",
  file: "workbench.js", line: 19, text: "",
};

const errorNoLine = {
  code: "B003", severity: "error", source: "builder",
  message: "orbits has no port 'out.missing'",
  fix: "use one of the ports orbits declares",
  text: "",
};

const warningLong = {
  code: "S126", severity: "warning", source: "composition",
  message: "orbits.out.sends.lead.note is sent by 'orbits' and neither delivered nor left: no .wire starts from it, no .wireEach covers it and no .leave names it, so nothing is delivered from it, and the whole of this sentence must wrap onto more lines rather than be cut off anywhere in the view",
  fix: "write .wire(orbits.out.sends.lead.note, lead.in.note), or .wireEach(orbits.out.sends) for every member, or .leave(orbits.out.sends.lead.note)",
  file: "workbench.js", line: 19, text: "",
};

export const previews = {
  nothing: { size: [320, 160], snapshot: { diagnostics: [] } },
  warnings: { size: [320, 220], snapshot: { diagnostics: [warningOne] } },
  errorWins: { size: [320, 220], snapshot: { diagnostics: [warningOne, errorNoLine] } },
  long: { size: [320, 260], snapshot: { diagnostics: [warningLong] } },
  fileNoLine: { size: [320, 160], snapshot: { diagnostics: [{ code: "S120", severity: "warning", source: "composition", message: "a problem in a file, at no line", fix: "", file: "workbench.js", text: "" }] } },
};
