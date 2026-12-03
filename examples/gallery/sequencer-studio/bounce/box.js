const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const pitchName = (p) => NAMES[p % 12] + (Math.floor(p / 12) - 1);
const hue = (p) => (p % 12) * 30;
const n = (v) => v.toFixed(2);

function body(b) {
  const [x, y] = b.pos;
  const fill = `hsl(${hue(b.pitch)} 75% ${55 + Math.round(b.flash * 30)}%)`;
  const common = `fill="${fill}" stroke="#fff" stroke-width="${b.flash > 0.5 ? 3 : 1}" vector-effect="non-scaling-stroke"`;
  const click = `wb-control="pop" wb-value='{"id": ${b.id}}'`;
  if (b.kind === "square") return `<rect ${click} x="${n(x - b.r)}" y="${n(y - b.r)}" width="${b.r * 2}" height="${b.r * 2}" ${common}/>`;
  if (b.kind === "triangle") return `<polygon ${click} points="${n(x)},${n(y - b.r * 1.15)} ${n(x + b.r)},${n(y + b.r * 0.75)} ${n(x - b.r)},${n(y + b.r * 0.75)}" ${common}/>`;
  return `<circle ${click} cx="${n(x)}" cy="${n(y)}" r="${b.r}" ${common}/>`;
}

export function render(snapshot) {
  const s = snapshot.state;
  const parts = ['<rect x="0" y="0" width="100" height="100" fill="#14161f" wb-drag="fling" wb-point="to" wb-phase="phase"/>'];
  for (const p of s.pegs) {
    parts.push(`<circle cx="${p.x}" cy="${p.y}" r="${p.r}" fill="hsl(${hue(p.pitch)} 60% ${28 + Math.round(p.flash * 45)}%)" stroke="#aab" stroke-width="1" vector-effect="non-scaling-stroke"/>`);
    parts.push(`<text wb-at="${p.x} ${p.y}" dy="22" text-anchor="middle" font-size="10" fill="#99a" pointer-events="none">${pitchName(p.pitch)}</text>`);
  }
  for (const b of s.balls) parts.push(body(b));
  const aim = s.aim;
  if (aim != null) {
    parts.push(`<line x1="${n(aim.a[0])}" y1="${n(aim.a[1])}" x2="${n(aim.b[0])}" y2="${n(aim.b[1])}" stroke="#fff" stroke-dasharray="4 4" stroke-width="2" vector-effect="non-scaling-stroke" pointer-events="none"/>`);
    parts.push(`<circle cx="${n(aim.a[0])}" cy="${n(aim.a[1])}" r="4" fill="none" stroke="#fff" vector-effect="non-scaling-stroke" pointer-events="none"/>`);
  }
  parts.push(`<text wb-at="2 2" dy="12" font-size="11" fill="#889" pointer-events="none">${s.balls.length} shapes · ${s.hits} hits · drag: launch · click: remove</text>`);
  for (const g of snapshot.grips) {
    parts.push(`<circle wb-grip="${g.id}" wb-index="${g.index}" wb-at="${g.at[0]} ${g.at[1]}" r="6" fill="#fff" fill-opacity="0.8" stroke="#000"/>`);
  }
  return `<svg style="display:block;background:#14161f">${parts.join("")}</svg>`;
}
