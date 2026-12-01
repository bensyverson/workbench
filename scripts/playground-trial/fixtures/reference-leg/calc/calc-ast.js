// @ts-nocheck
// The parse tree, one line a node, indented by depth: what the grammar made of the source.
export function layout(snapshot, ui) {
  const s = snapshot.state;
  if (!s.grammarOk) return ui.col({ pad: 8 }, ui.text(`grammar: ${s.grammarMessage}`, { color: "bad", wrap: true }));
  if (!s.parsed) return ui.col({ pad: 8 }, ui.text(`error at line ${s.errorLine}, column ${s.errorColumn}: ${s.errorMessage}`, { color: "bad", wrap: true }));
  return ui.col({ pad: 8, scroll: true, height: "fill" }, ...s.ast.map((n, i) => ui.text(`${"  ".repeat(Math.min(n.depth, 40))}${n.rule}${n.text ? ` ${JSON.stringify(n.text)}` : ""}`, { key: `n${i}` })));
}

const sample = { grammarOk: true, grammarMessage: "", parsed: true, errorLine: 0, errorColumn: 0, errorMessage: "", ok: true, value: 3, evalMessage: "", source: "1+2", grammar: "", ast: [{ depth: 0, rule: "program", text: "" }, { depth: 1, rule: "number", text: "1" }] };
export const previews = { tree: { size: [300, 200], snapshot: { T: 0, state: sample, params: {}, ranges: {}, outputs: {}, reads: {}, grips: [], frame: null, status: { paused: false, live: true } } } };
