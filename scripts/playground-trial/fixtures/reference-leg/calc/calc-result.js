// @ts-nocheck
// The result of the source, or why there is none.
export function layout(snapshot, ui) {
  const s = snapshot.state;
  const line = !s.grammarOk ? [`grammar: ${s.grammarMessage}`, "bad"]
    : !s.parsed ? [`parse error at line ${s.errorLine}, column ${s.errorColumn}: ${s.errorMessage}`, "bad"]
    : !s.ok ? [`parsed, but ${s.evalMessage}`, "warn"]
    : [`result ${s.value}`, "good"];
  return ui.col({ pad: 8 }, ui.text(line[0], { color: line[1], bold: true, wrap: true }));
}

const sample = { grammarOk: true, grammarMessage: "", parsed: true, errorLine: 0, errorColumn: 0, errorMessage: "", ok: true, value: 3, evalMessage: "", source: "1+2", grammar: "", ast: [] };
export const previews = { result: { size: [300, 60], snapshot: { T: 0, state: sample, params: {}, ranges: {}, outputs: {}, reads: {}, grips: [], frame: null, status: { paused: false, live: true } } } };
