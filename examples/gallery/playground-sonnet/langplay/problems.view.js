export function layout(snapshot, ui) {
  const s = snapshot.state;
  const nodes = [ui.text("Errors", { bold: true })];
  if (!s.grammarOk) {
    nodes.push(ui.text("The grammar is not a usable grammar:", { color: "bad" }));
    for (const l of s.grammarMessage.split("\n")) nodes.push(ui.text(l, { wrap: true }));
  } else if (!s.parsed) {
    nodes.push(ui.text("Parse error at line " + s.errorLine + ", column " + s.errorColumn, { color: "bad", bold: true }));
    nodes.push(ui.text(s.errorMessage, { wrap: true }));
    if (s.errorLineText !== "") nodes.push(ui.text(s.errorLineText, { maxLines: 1 }));
    nodes.push(ui.text(s.errorCaret, { maxLines: 1, color: "bad" }));
  } else {
    nodes.push(ui.text("The grammar is usable and the source parses.", { color: "good" }));
  }
  return ui.col({ gap: 3, pad: 6, scroll: true, height: "fill" }, ...nodes);
}
