const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const n = (v) => Number(v.toFixed(2));
const SHOWN = 40;

export function render(snapshot) {
  const { state: s, params } = snapshot;
  const { measure, height, margin, size } = params;
  const w = measure + 2 * margin;
  const h = height + 2 * margin;
  const byPage = new Map();
  for (const word of s.words) {
    if (!byPage.has(word.page)) byPage.set(word.page, []);
    byPage.get(word.page).push(word);
  }
  const sheets = [];
  for (let page = 0; page < Math.min(s.pages, SHOWN); page++) {
    const words = (byPage.get(page) ?? []).map((word) => word.w <= 0 ? "" :
      `<text x="${n(margin + word.x)}" y="${n(margin + word.y + s.ascentPt)}" textLength="${n(word.w)}" lengthAdjust="spacingAndGlyphs">${esc(word.t)}</text>`).join("");
    sheets.push(`<figure style="margin:0;text-align:center">` +
      `<svg width="${n(w)}" height="${n(h)}" viewBox="0 0 ${n(w)} ${n(h)}" style="background:#fffdf8;box-shadow:0 1px 6px rgba(0,0,0,.25);max-width:100%;height:auto">` +
      `<rect x="${margin}" y="${margin}" width="${measure}" height="${height}" fill="none" stroke="#e3d8c4" stroke-dasharray="3 3"/>` +
      `<g style="font-family:${esc(s.family)};font-size:${size}px;fill:#1c1a17">${words}</g></svg>` +
      `<figcaption style="color:#777;padding-top:4px">${page + 1}</figcaption></figure>`);
  }
  const facts = `${s.pages} page${s.pages === 1 ? "" : "s"} · ${s.lines} lines · ${s.perPage} lines per page · ` +
    (params.align === "justify" ? `loosest space ×${s.loosest.toFixed(2)}` : `average leftover ${s.ragged.toFixed(1)} pt`) +
    (s.broken > 0 ? ` · ${s.broken} long word${s.broken === 1 ? "" : "s"} broken` : "") +
    (s.pages > SHOWN ? ` · first ${SHOWN} pages shown` : "");
  return `<div style="font:12px system-ui,sans-serif;color:#222;background:#d9d5cc;padding:12px;min-height:100%">` +
    `<div style="padding-bottom:10px">${esc(facts)}</div>` +
    `<div style="display:flex;flex-wrap:wrap;gap:14px;align-items:flex-start">${sheets.join("")}</div></div>`;
}
