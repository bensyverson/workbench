export function layout(snapshot, ui) {
  const lines = snapshot.state.treeLines;
  return ui.col(
    { gap: 2, pad: 6, scroll: true, height: "fill" },
    ui.text("Syntax tree", { bold: true }),
    lines.length === 0 ? ui.text("(no tree: the source did not parse, or the grammar is not usable)", { color: "dim" }) : null,
    ...lines.map((l) => ui.text(l, { maxLines: 1 })),
  );
}
