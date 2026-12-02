// The Algorithm view: operators as boxes, modulation cables as arrows (width follows the
// amount), carriers marked with an output bar, feedback as a loop. Drawn from the state.
import { order } from "./graph.js";
import { OP_COLORS } from "./colors.js";

const BW = 104, BH = 50, GX = 28, GY = 54;
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");

// Depth of each operator: modulators above what they feed, outputs on the bottom row.
export function layers(ops, mods) {
  const names = ops.map((o) => o.name);
  const ord = order(names, mods.map((m) => [m.from, m.to])) ?? names;
  const depth = {};
  for (const n of ord) depth[n] = mods.filter((m) => m.to === n && depth[m.from] !== undefined).reduce((a, m) => Math.max(a, depth[m.from] + 1), 0);
  const bottom = Math.max(0, ...names.map((n) => depth[n]));
  for (const n of names) if (!mods.some((m) => m.from === n)) depth[n] = bottom;
  return { depth, bottom };
}

export function render(snapshot) {
  const { state } = snapshot;
  if (!state || state.ops.length === 0) return `<div style="padding:12px;color:#9ab">no patch</div>`;
  const { ops, mods } = state;
  const { depth, bottom } = layers(ops, mods);
  const rows = [];
  for (let d = 0; d <= bottom; d++) rows.push(ops.filter((o) => depth[o.name] === d));
  const widest = Math.max(...rows.map((r) => r.length));
  const W = Math.max(320, widest * (BW + GX) + GX + 50), H = (bottom + 1) * (BH + GY) + 30;
  const pos = {};
  rows.forEach((row, d) => row.forEach((o, i) => {
    pos[o.name] = { x: (W - 40 - row.length * (BW + GX) + GX) / 2 + i * (BW + GX) + 20, y: 14 + d * (BH + GY) };
  }));
  let cables = "", boxes = "";
  mods.forEach((m) => {
    const a = pos[m.from], b = pos[m.to];
    const x1 = a.x + BW / 2, y1 = a.y + BH, x2 = b.x + BW / 2, y2 = b.y;
    const mid = (y1 + y2) / 2;
    const on = m.amount > 0;
    cables += `<path d="M${x1} ${y1}C${x1} ${mid} ${x2} ${mid} ${x2} ${y2 - 5}" fill="none" stroke="${on ? "#6fe3c1" : "#4a5668"}" stroke-width="${on ? 1 + Math.min(5, m.amount) : 1.5}"${on ? "" : ' stroke-dasharray="4 3"'}/>`;
    cables += `<path d="M${x2 - 5} ${y2 - 8}L${x2} ${y2 - 1}L${x2 + 5} ${y2 - 8}z" fill="${on ? "#6fe3c1" : "#4a5668"}"/>`;
    cables += `<text x="${(x1 + x2) / 2 + 6}" y="${mid + 3}" fill="${on ? "#e8c36a" : "#6b7a8f"}" font-size="10">${m.amount}</text>`;
  });
  ops.forEach((o, i) => {
    const p = pos[o.name];
    const color = OP_COLORS[i % OP_COLORS.length];
    boxes += `<rect x="${p.x}" y="${p.y}" width="${BW}" height="${BH}" rx="6" fill="#0b0e13" stroke="${color}" stroke-width="2"/>`;
    boxes += `<text x="${p.x + 8}" y="${p.y + 17}" fill="${color}" font-size="13" font-weight="bold">${esc(o.name)}</text>`;
    boxes += `<text x="${p.x + 8}" y="${p.y + 31}" fill="#9ab" font-size="10">${o.fixed > 0 ? `${o.fixed} Hz` : `x${o.ratio}`}  lvl ${o.level}</text>`;
    boxes += `<text x="${p.x + 8}" y="${p.y + 44}" fill="#6b7a8f" font-size="9">env ${esc(o.env)}${o.vel > 0 ? ` vel ${o.vel}` : ""}</text>`;
    if (o.feedback > 0) {
      boxes += `<path d="M${p.x + BW} ${p.y + 12}c26 -12 26 34 0 26" fill="none" stroke="#e8836a" stroke-width="${1 + Math.min(3, o.feedback)}"/>`;
      boxes += `<text x="${p.x + BW + 14}" y="${p.y + 6}" fill="#e8836a" font-size="9">fb ${o.feedback}</text>`;
    }
    if (o.heard) {
      boxes += `<line x1="${p.x + BW / 2}" x2="${p.x + BW / 2}" y1="${p.y + BH}" y2="${p.y + BH + 16}" stroke="#e8c36a" stroke-width="3"/>`;
      boxes += `<text x="${p.x + BW / 2 + 6}" y="${p.y + BH + 15}" fill="#e8c36a" font-size="9">out</text>`;
    }
  });
  return `<svg width="100%" viewBox="0 0 ${W} ${H}" font-family="monospace" style="background:#14181f;border-radius:8px">${cables}${boxes}</svg>`;
}
