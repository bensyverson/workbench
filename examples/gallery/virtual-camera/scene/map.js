const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const s = snapshot.state;
  const deep = 8;
  const y = (z) => deep - z;
  const half = s.across / 2 / Math.max(0.01, s.lens.focus);
  const nearY = Math.min(deep, Math.max(0, y(s.near)));
  const farY = s.far < 0 ? 0 : Math.min(deep, Math.max(0, y(s.far)));
  const parts = [`<rect x="-3" y="0" width="6" height="8" fill="#16181d"/>`];
  parts.push(`<polygon points="0,${deep} ${-half * deep},0 ${half * deep},0" fill="#ffffff" fill-opacity="0.07" stroke="#8a93a6" stroke-width="1"/>`);
  parts.push(`<rect x="-3" y="${farY}" width="6" height="${Math.max(0, nearY - farY)}" fill="#4cd97b" fill-opacity="0.18"/>`);
  for (let z = 1; z < deep; z += 1) {
    parts.push(`<line x1="-3" y1="${y(z)}" x2="3" y2="${y(z)}" stroke="#333844" stroke-width="1"/><text wb-at="-3 ${y(z)}" dx="4" dy="-3" font-size="10" fill="#8a93a6">${z} m</text>`);
  }
  if (s.lens.focus < deep) {
    parts.push(`<line x1="-3" y1="${y(s.lens.focus)}" x2="3" y2="${y(s.lens.focus)}" stroke="#ffe14d" stroke-width="2"/>`);
    parts.push(`<text wb-at="3 ${y(s.lens.focus)}" dx="-4" dy="-4" text-anchor="end" font-size="11" fill="#ffe14d">focus ${s.lens.focus.toFixed(2)} m</text>`);
  } else {
    parts.push(`<text wb-at="3 0" dx="-4" dy="14" text-anchor="end" font-size="11" fill="#ffe14d">focus ${s.lens.focus.toFixed(1)} m (off the map)</text>`);
  }
  for (const o of s.shapes) {
    const r = Math.max(0.08, o.size / 2);
    const picked = o.id === s.selected;
    parts.push(`<circle cx="${o.x}" cy="${y(o.z)}" r="${r}" fill="${esc(o.color)}" stroke="${picked ? "#ffffff" : "#000000"}" stroke-width="${picked ? 3 : 1}" ` +
      `wb-control="select" wb-drag="move" wb-value='{"id":"${esc(o.id)}"}' wb-from="${o.x} ${y(o.z)}" wb-point="to" wb-phase="phase" style="cursor:grab"/>`);
    parts.push(`<text wb-at="${o.x} ${y(o.z)}" dy="-10" text-anchor="middle" font-size="11" fill="#ffffff" pointer-events="none">${esc(o.id)}</text>`);
  }
  parts.push(`<circle wb-at="0 8" r="7" fill="#ffffff"/>`);
  return `<svg xmlns="http://www.w3.org/2000/svg">${parts.join("")}</svg>`;
}
