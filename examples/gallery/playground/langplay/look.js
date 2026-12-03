// What the views share: escaping, fonts, the rule palette and a few small pieces of markup.
// Views only draw the state; none of them parses, evaluates or decides.

export const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export const MONO = "font:12px/1.5 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace";
export const SANS = "font:13px/1.45 system-ui,-apple-system,Segoe UI,sans-serif";

export const GOOD = "#1a7f37";
export const BAD = "#c62828";
export const WARN = "#b26a00";
export const DIM = "opacity:.62";

const HUES = [210, 0, 130, 280, 30, 175, 330, 60, 245, 95, 195, 355];
// A rule's color index (0 to 11) becomes a color dark enough to read as text on the view's light paper; -1 is no color.
export const ruleColor = (ci) => (ci < 0 ? "inherit" : `hsl(${HUES[ci % HUES.length]} 68% 30%)`);

// The attribute value of a click that sends a record Control.
export const sends = (record) => esc(JSON.stringify(record));

export const frame = (inner, extra = "") =>
  `<div style="${SANS};box-sizing:border-box;height:100cqh;overflow:hidden;padding:8px;display:flex;flex-direction:column;gap:6px;${extra}">${inner}</div>`;

export const heading = (text, right = "") =>
  `<div style="display:flex;justify-content:space-between;align-items:baseline;gap:8px"><b>${esc(text)}</b><span style="${DIM};font-size:12px">${right}</span></div>`;

export const chip = (text, color) =>
  `<span style="display:inline-block;padding:0 6px;margin:1px 2px 1px 0;border:1px solid ${color};color:${color};border-radius:9px;${MONO}">${esc(text)}</span>`;

export const dot = (ci) => (ci < 0 ? `<span style="${DIM}">○</span>` : `<span style="color:${ruleColor(ci)}">●</span>`);

export const textarea = (control, max, value) =>
  `<textarea wb-control="${control}" maxlength="${max}" spellcheck="false" wrap="off" style="${MONO};flex:1;min-height:60px;width:100%;box-sizing:border-box;resize:none;tab-size:4" value="${esc(value)}"></textarea>`;
