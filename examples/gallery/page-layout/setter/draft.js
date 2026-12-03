const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;").replace(/\n/g, "&#10;");

const NUMBERS = [["measure", "Measure (pt)"], ["height", "Page height (pt)"], ["size", "Type size (pt)"], ["margin", "Margin (pt)"], ["indent", "Indent (pt)"], ["gap", "Paragraph gap (lines)"]];
const LABELS = { left: "Ragged right", justify: "Justified", center: "Centered", right: "Ragged left", firstfit: "First fit", balanced: "Balanced" };

export function render(snapshot) {
  const { state, params, ranges } = snapshot;
  const number = ([key, label]) => {
    const r = ranges[key];
    return `<label style="display:flex;gap:8px;align-items:center"><span style="width:130px">${label}</span>` +
      `<input type="range" style="flex:1" min="${r.min}" max="${r.max}" step="${key === "gap" ? 0.1 : 1}" wb-param="${key}" value="${params[key]}"/>` +
      `<span style="width:36px;text-align:right">${Number(params[key]).toFixed(key === "gap" ? 1 : 0)}</span></label>`;
  };
  const choice = (key, label, options) =>
    `<label style="display:flex;gap:6px;align-items:center">${label}<select wb-param="${key}" value="${params[key]}">` +
    options.map((o) => `<option value="${o}"${o === params[key] ? ' selected="selected"' : ""}>${LABELS[o]}</option>`).join("") +
    `</select></label>`;
  return `<div style="font:12px system-ui,sans-serif;color:#222;background:#fafaf7;padding:10px;display:flex;flex-direction:column;gap:8px">` +
    `<textarea wb-control="write" maxlength="3000" rows="10" style="font:13px/1.5 system-ui,sans-serif;padding:8px;width:100%;box-sizing:border-box" value="${esc(state.text)}">${esc(state.text)}</textarea>` +
    NUMBERS.map(number).join("") +
    `<div style="display:flex;gap:14px;flex-wrap:wrap">${choice("align", "Align", ["left", "justify", "center", "right"])}${choice("breaks", "Breaking", ["firstfit", "balanced"])}` +
    `<label style="display:flex;gap:4px;align-items:center"><input type="checkbox" wb-param="keep"${params.keep ? ' checked="checked"' : ""}/>No lone lines at page turns</label></div></div>`;
}
