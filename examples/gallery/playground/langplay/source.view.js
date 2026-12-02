import { esc, frame, heading, textarea, GOOD, BAD, MONO } from "./look.js";

export function render(snapshot) {
  const s = snapshot.state;
  let status = "";
  let detail = "";
  if (!s.grammarOk) status = `<span style="opacity:.62">the grammar is not usable</span>`;
  else if (s.gaveUp !== "") { status = `<span style="color:${BAD}">stopped</span>`; detail = `<div style="color:${BAD}">${esc(s.gaveUp)}</div>`; }
  else if (s.parsed) status = `<span style="color:${GOOD}">parses, ${esc(s.nodeCount)} nodes</span>`;
  else {
    status = `<span style="color:${BAD}">error at ${esc(s.errorLine)}:${esc(s.errorColumn)}</span>`;
    detail = `<div style="${MONO};color:${BAD}">${esc(s.errorMessage)}</div>`;
  }
  return frame(heading("Source", status) + textarea("source", 2048, s.source) + detail);
}
