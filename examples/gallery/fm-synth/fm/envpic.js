// The Envelopes view: each operator's envelope (times as the renderer uses them) over one
// held note and its release, scaled by the operator's level so a modulator's brightness shows.
import { shape } from "./env.js";
import { OP_COLORS } from "./colors.js";

const W = 640, H = 300, X0 = 40, PW = 580, Y0 = 20, PH = 230, POINTS = 240;
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");

export function render(snapshot) {
  const { state } = snapshot;
  if (!state || state.ops.length === 0) return `<div style="padding:12px;color:#9ab">no patch</div>`;
  const envOf = (o) => state.envs.find((e) => e.name === o.env);
  const hold = Math.min(4, Math.max(0.5, ...state.ops.map((o) => 1.3 * (envOf(o).attack + envOf(o).decay))));
  const tail = Math.min(6, Math.max(0.2, ...state.ops.map((o) => 1.1 * envOf(o).release)));
  const span = hold + tail;
  const top = Math.max(1, ...state.ops.map((o) => o.level));
  const x = (t) => X0 + (t / span) * PW;
  const y = (v) => Y0 + PH - (v / top) * PH;
  let svg = `<rect x="${X0}" y="${Y0}" width="${PW}" height="${PH}" fill="#0b0e13" stroke="#2b3442"/>`;
  svg += `<line x1="${x(hold)}" x2="${x(hold)}" y1="${Y0}" y2="${Y0 + PH}" stroke="#4a5668" stroke-dasharray="4 3"/><text x="${x(hold) + 4}" y="${Y0 + 12}" fill="#6b7a8f" font-size="10">key off</text>`;
  for (let v = 0; v <= top + 1e-9; v += top > 4 ? 2 : 1) svg += `<text x="${X0 - 4}" y="${y(v) + 3}" fill="#6b7a8f" font-size="9" text-anchor="end">${v}</text>`;
  for (let t = 0; t <= span; t += span > 4 ? 1 : 0.5) svg += `<text x="${x(t)}" y="${Y0 + PH + 12}" fill="#6b7a8f" font-size="9" text-anchor="middle">${t}s</text>`;
  state.ops.forEach((o, i) => {
    const pts = shape(envOf(o), hold, tail, POINTS);
    const d = pts.map((v, k) => `${k === 0 ? "M" : "L"}${x((k / POINTS) * span).toFixed(1)} ${y(v * o.level).toFixed(1)}`).join("");
    svg += `<path d="${d}" fill="none" stroke="${OP_COLORS[i % OP_COLORS.length]}" stroke-width="2"${o.heard ? "" : ' stroke-dasharray="6 3"'}/>`;
    svg += `<text x="${X0 + 8 + i * 84}" y="${H - 18}" fill="${OP_COLORS[i % OP_COLORS.length]}" font-size="10">${esc(o.name)}${o.heard ? "" : " (mod)"}: ${esc(o.env)}</text>`;
  });
  return `<svg width="100%" viewBox="0 0 ${W} ${H}" font-family="monospace" style="background:#14181f;border-radius:8px">${svg}</svg>`;
}
