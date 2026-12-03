const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

const slider = (control, label, min, max, step, value, shown) =>
  `<label style="display:flex;gap:8px;align-items:center"><span style="width:110px">${label}</span>` +
  `<input type="range" style="flex:1" min="${min}" max="${max}" step="${step}" wb-control="${control}" value="${value}"/>` +
  `<span style="width:44px;text-align:right">${shown}</span></label>`;

const button = (control, value, label, on) =>
  `<button wb-control="${control}" wb-value="${esc(JSON.stringify(value))}" style="padding:4px 10px;border:1px solid #888;border-radius:4px;cursor:pointer;background:${on ? "#222" : "#fff"};color:${on ? "#fff" : "#222"}">${esc(label)}</button>`;

export function render(snapshot) {
  const s = snapshot.state;
  const m = s.metrics;
  const glyphs = m.advance.map((w, i) => {
    const code = 32 + i;
    const ch = code === 32 ? "sp" : String.fromCharCode(code);
    const on = code === s.selected;
    const touched = s.nudges.some((n) => n.face === s.face && n.code === code);
    return `<div wb-control="glyph" wb-value="${esc(JSON.stringify({ code }))}" style="cursor:pointer;border:1px solid ${on ? "#c40" : "#ddd"};background:${on ? "#fff1e8" : "#fff"};text-align:center;padding:2px 0">` +
      `<div style="font-family:${esc(m.family)};font-size:18px;line-height:22px">${esc(ch)}</div>` +
      `<div style="height:3px;margin:0 auto;width:${Math.min(100, w / 12).toFixed(1)}%;background:${touched ? "#c40" : "#999"}"></div>` +
      `<div style="font-size:9px;color:#777">${Math.round(w)}</div></div>`;
  }).join("");
  const selected = s.selected === 32 ? "space" : String.fromCharCode(s.selected);
  return `<div style="font:12px system-ui,sans-serif;color:#222;background:#fafaf7;padding:10px;display:flex;flex-direction:column;gap:8px">` +
    `<div style="display:flex;gap:6px;flex-wrap:wrap">${s.faces.map((f) => button("choose", { face: f }, f, f === s.face)).join("")}</div>` +
    `<div style="font-family:${esc(m.family)};font-size:26px">Hamburgefonstiv 0123</div>` +
    slider("widen", "Width", 0.5, 1.8, 0.01, s.widen, s.widen.toFixed(2)) +
    slider("tracking", "Tracking", -60, 200, 1, s.tracking, Math.round(s.tracking)) +
    slider("leading", "Line spacing", 0.8, 2.2, 0.01, s.leading, s.leading.toFixed(2)) +
    slider("wordspace", "Word space", 0.4, 3, 0.05, s.wordspace, s.wordspace.toFixed(2)) +
    slider("nudge", `Width of ${esc(selected)}`, -300, 600, 5, s.nudge, Math.round(s.nudge)) +
    `<div style="display:flex;gap:6px">${button("reset", { all: false }, "Reset this character", false)}${button("reset", { all: true }, "Reset all", false)}</div>` +
    `<div style="color:#777">Click a character, then change its width. Numbers are advance widths in thousandths of an em.</div>` +
    `<div style="display:grid;grid-template-columns:repeat(auto-fill,minmax(34px,1fr));gap:2px">${glyphs}</div></div>`;
}
