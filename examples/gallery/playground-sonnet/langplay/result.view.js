export function layout(snapshot, ui) {
  const s = snapshot.state;
  let body;
  if (!s.grammarOk) body = ui.text("no result: the grammar is not usable", { color: "dim" });
  else if (!s.parsed) body = ui.text("no result: the source does not parse", { color: "dim" });
  else if (s.ok) body = ui.text("value = " + s.value, { bold: true, color: "good" });
  else body = ui.text("cannot be evaluated: " + s.evalMessage, { color: "bad", wrap: true });
  return ui.col({ gap: 4, pad: 6, scroll: true, height: "fill" }, ui.text("Result", { bold: true }), body);
}
