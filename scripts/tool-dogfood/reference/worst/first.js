// An error outranks a warning; among equals the first listed wins. Only that one is shown in full, over the counts.

export function layout({ diagnostics }, ui) {
  const errors = diagnostics.filter((d) => d.severity === "error").length;
  const warnings = diagnostics.length - errors;
  const top = diagnostics.find((d) => d.severity === "error") ?? diagnostics[0];
  const counts = ui.row({ gap: 12, pad: [4, 8], line: "bottom" },
    ui.text(`errors ${errors}`, { bold: errors > 0, color: errors ? "bad" : "dim" }),
    ui.text(`warnings ${warnings}`, { bold: warnings > 0, color: warnings ? "warn" : "dim" }));
  if (!top) return ui.col({ height: "fill" }, counts, ui.piece.empty("Nothing is wrong"));
  const wrapped = (text, props) => ui.text(text, { wrap: true, width: "fill", ...props });
  const pressable = top.file !== undefined && top.line !== undefined;
  const place = top.file === undefined ? null : top.line === undefined ? top.file : `${top.file}:${top.line}`;
  return ui.col({ height: "fill", scroll: true }, counts,
    ui.col({ gap: 6, pad: 8 },
      ui.text(`${top.severity} ${top.code}`, { bold: true, color: top.severity === "error" ? "bad" : "warn" }),
      wrapped(top.message, { bold: true }),
      top.fix === undefined ? null : wrapped(`fix: ${top.fix}`, { color: "dim" }),
      place === null ? null : wrapped(place, { color: "dim" }),
      pressable ? ui.button("Show the line", { send: { act: "reveal", with: { file: top.file, line: top.line } } }) : null));
}

const warning = { source: "composition", code: "S120", severity: "warning", message: "part 'a' has a Control that nothing wires", fix: "wire it", file: "workbench.js", line: 3, text: "S120" };
const error = { source: "run", code: "N008", severity: "error", message: "a value is out of range", text: "N008" };

export const previews = {
  none: { size: [220, 200], snapshot: { diagnostics: [] } },
  warning: { size: [220, 260], snapshot: { diagnostics: [warning] } },
  mixed: { size: [220, 260], snapshot: { diagnostics: [warning, error] } },
};
