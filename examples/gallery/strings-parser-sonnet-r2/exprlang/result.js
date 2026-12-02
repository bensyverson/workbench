// @ts-nocheck
// The result of the source, or why there is none.
export function layout(snapshot, ui) {
  const s = snapshot.state;
  const line = s.ok ? [`result ${s.value}`, "good"]
    : s.parsed ? [`error: ${s.message}`, "warn"]
    : [`syntax error at line ${s.errorLine}, column ${s.errorColumn}: ${s.message}`, "bad"];
  return ui.col({ pad: 8 }, ui.text(line[0], { color: line[1], bold: true, wrap: true }));
}

const sample = { source: "1+2", parsed: true, ok: true, value: 3, errorLine: 0, errorColumn: 0, message: "" };
export const previews = { result: { size: [300, 60], snapshot: { T: 0, state: sample, params: {}, ranges: {}, outputs: {}, reads: {}, grips: [], frame: null, status: { paused: false, live: true } } } };
