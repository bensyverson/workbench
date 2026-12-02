import { esc, frame, heading, dot, sends, MONO, DIM } from "./look.js";

const SELECTED = "background:rgba(255,190,0,.32)";

function row(r) {
  const pad = (r.depth - 1) * 16;
  const body = `${dot(r.ci)} <b>${esc(r.label)}</b>${r.cut ? " …" : ""} <span style="color:#2a7a3a">${esc(r.text)}</span> <span style="${DIM}">${r.id >= 0 ? `[${esc(r.s)}, ${esc(r.e)})` : ""}</span>`;
  if (r.id < 0) return `<div style="padding:1px 4px 1px ${pad}px;${DIM}">${esc(r.label)}</div>`;
  const title = r.cut ? "deeper levels are hidden: raise the depth" : "mark this node's source";
  return `<div wb-control="select" wb-value='${sends({ node: r.id })}' title="${title}" style="cursor:pointer;white-space:pre;padding:1px 4px 1px ${pad}px;${r.sel ? SELECTED : ""}">${body}</div>`;
}

export function render(snapshot) {
  const s = snapshot.state;
  const controls = `<div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap;font-size:12px">`
    + `<label>depth <input type="range" min="1" max="24" step="1" wb-control="depth" value="${esc(s.depth)}" style="width:110px;vertical-align:middle"/> ${esc(s.depth)}</label>`
    + `<label><input type="checkbox" wb-control="simplify"${s.simplify ? ' checked="checked"' : ""}/> fold chains</label></div>`;
  const body = s.parsed
    ? `<div style="${MONO};flex:1;overflow:auto">${s.rows.map(row).join("")}</div>`
    : `<div style="${DIM}">${s.grammarOk ? "No tree: the source does not parse (see Errors)." : "No tree: the grammar is not usable (see Errors)."}</div>`;
  return frame(heading("Syntax tree", s.parsed ? `${esc(s.nodeCount)} nodes` : "") + controls + body);
}
