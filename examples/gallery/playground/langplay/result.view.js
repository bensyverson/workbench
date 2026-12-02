import { esc, frame, heading, GOOD, BAD, WARN, MONO, DIM } from "./look.js";

const STYLE = {
  head: `margin-top:6px;${DIM};font-size:11px;text-transform:uppercase;letter-spacing:.05em`,
  value: `font-weight:600;color:${GOOD};font-size:14px`,
  text: "",
  dim: DIM,
  warn: `color:${WARN}`,
  bad: `color:${BAD}`,
  code: `${MONO};white-space:pre`,
};

const lineHtml = (l) => `<div style="${STYLE[l.kind] ?? ""}">${esc(l.text === "" ? " " : l.text)}</div>`;

export function render(snapshot) {
  const s = snapshot.state;
  let head = "";
  if (s.evalState === "error") head = `<div style="color:${BAD};font-weight:600">cannot evaluate: ${esc(s.evalMessage)}</div>`;
  else if (s.evalState === "none") head = `<div style="${DIM}">${esc(s.evalMessage)}</div>`;
  else if (!s.parsed) head = `<div style="${DIM}">No result: ${s.grammarOk ? "the source does not parse" : "the grammar is not usable"}.</div>`;
  const state = s.evalState === "ok" ? "ok" : s.evalState === "error" ? "stopped" : "";
  return frame(heading("Result", state) + `<div style="flex:1;overflow:auto">${head}${s.resultLines.map(lineHtml).join("")}</div>`);
}
