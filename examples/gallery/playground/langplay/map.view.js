import { esc, frame, heading, chip, ruleColor, sends, MONO, DIM, BAD } from "./look.js";

const SEL = "background:rgba(255,190,0,.42);outline:1px solid rgba(190,130,0,.9)";
const ERR = `background:rgba(220,0,0,.28);border-bottom:2px solid ${BAD}`;

function piece(seg) {
  const pick = seg.node > 0 ? ` wb-control="select" wb-value='${sends({ node: seg.node })}'` : "";
  const style = [`color:${ruleColor(seg.ci)}`, seg.sel ? SEL : "", seg.err ? ERR : ""].filter(Boolean).join(";");
  if (seg.err && seg.text === "") return `<span style="${ERR}" title="the parse stopped at the end of the input">▮</span>`;
  const lead = seg.err && seg.text.startsWith("\n") ? `<span style="${ERR}" title="the parse stopped at this line end">↵</span>` : "";
  return `${lead}<span${pick} style="${style}" title="${esc(seg.rule)}">${esc(seg.text)}</span>`;
}

export function render(snapshot) {
  const s = snapshot.state;
  const gutter = Array.from({ length: s.lineCount }, (_, i) => i + 1).join("\n");
  const code = s.segments.map(piece).join("");
  const legend = s.legend.map((l) => chip(l.rule, ruleColor(l.ci))).join("");
  const selected = s.selInfo !== ""
    ? `<div style="font-size:12px"><b>${esc(s.selInfo)}</b> <button wb-control="select" wb-value='${sends({ node: -1 })}' style="cursor:pointer">clear</button><div style="${MONO}">${esc(s.selText)}</div></div>`
    : `<div style="${DIM};font-size:12px">${s.parsed ? "Click a node in the syntax tree, or a colored piece of the source here, to mark what it covers." : "Colors and the marked span appear once the source parses."}</div>`;
  const hint = s.parsed ? "colored by the innermost rule" : s.grammarOk ? "error place marked" : "";
  return frame(
    heading("Source map", hint)
    + `<div style="flex:1;overflow:auto;border:1px solid #9994;border-radius:4px;padding:4px;display:flex;gap:8px;min-height:40px">`
    + `<pre style="${MONO};margin:0;text-align:right;${DIM};user-select:none">${esc(gutter)}</pre>`
    + `<pre style="${MONO};margin:0">${code}</pre></div>`
    + `<div>${legend}</div>${selected}`,
  );
}
