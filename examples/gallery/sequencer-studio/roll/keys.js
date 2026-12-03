const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const W = 1200, H = 370, KEYS = 60;
const esc = (t) => String(t).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
const n = (v) => v.toFixed(1);

function mark(kind, x, y, h, fill, opacity) {
  const common = `fill="${fill}" fill-opacity="${opacity}"`;
  const r = Math.max(4, h * 0.65);
  if (kind === "square") return `<rect x="${n(x - r)}" y="${n(y - r)}" width="${n(2 * r)}" height="${n(2 * r)}" ${common}/>`;
  if (kind === "triangle") return `<polygon points="${n(x)},${n(y - r * 1.2)} ${n(x + r)},${n(y + r * 0.8)} ${n(x - r)},${n(y + r * 0.8)}" ${common}/>`;
  return `<circle cx="${n(x)}" cy="${n(y)}" r="${n(r)}" ${common}/>`;
}

export function render(snapshot) {
  const s = snapshot.state;
  const seconds = snapshot.params.seconds;
  const end = s.frozen ?? s.now;
  const rows = s.high - s.low + 1;
  const rowH = H / rows;
  const yOf = (p) => (s.high - p) * rowH;
  const xOf = (T) => W - ((end - T) / seconds) * (W - KEYS);
  // the keyboard's backing is light, so a black key's row shows white beside it and a C's label, taller than its key, is dark on light
  const out = [`<rect x="0" y="0" width="${W}" height="${H}" fill="#10121a"/>`, `<rect x="0" y="0" width="${KEYS}" height="${H}" fill="#bbb"/>`];
  const lit = new Map();
  for (const t of s.tracks) if (end - t.lastAt < 0.25 && !t.muted) lit.set(t.last, t.hue);
  for (let p = s.low; p <= s.high; p++) {
    const black = NAMES[p % 12].length > 1;
    if (black) out.push(`<rect x="${KEYS}" y="${n(yOf(p))}" width="${W - KEYS}" height="${n(rowH)}" fill="#0b0c12"/>`);
    const fill = lit.has(p) ? `hsl(${lit.get(p)} 85% 60%)` : black ? "#333" : "#ddd";
    out.push(`<rect x="0" y="${n(yOf(p))}" width="${black ? KEYS * 0.65 : KEYS}" height="${n(rowH - 0.5)}" fill="${fill}"/>`);
    if (p % 12 === 0) {
      out.push(`<line x1="${KEYS}" x2="${W}" y1="${n(yOf(p) + rowH)}" y2="${n(yOf(p) + rowH)}" stroke="#334"/>`);
      out.push(`<text x="${KEYS - 3}" y="${n(yOf(p) + rowH - 1)}" font-size="10" text-anchor="end" fill="#333">C${p / 12 - 1}</text>`);
    }
  }
  for (let k = Math.ceil(end - seconds); k <= end; k++) {
    if (xOf(k) >= KEYS) out.push(`<line x1="${n(xOf(k))}" x2="${n(xOf(k))}" y1="0" y2="${H}" stroke="#262a3a"/>`);
  }
  for (const note of s.notes) {
    const t = s.tracks[note.track];
    if (t == null || t.muted) continue;
    const x = xOf(note.T);
    if (x < KEYS + 6 || x > W + 1) continue;
    out.push(mark(note.kind, x, yOf(note.pitch) + rowH / 2, rowH, `hsl(${t.hue} 85% 62%)`, (0.35 + 0.65 * note.level).toFixed(2)));
  }
  s.tracks.forEach((t, i) => {
    out.push(`<text x="${KEYS + 10 + i * 300}" y="18" font-size="14" fill="hsl(${t.hue} 85% 70%)">${esc(t.label)}: ${t.heard}${t.heard ? " · " + NAMES[t.last % 12] + (Math.floor(t.last / 12) - 1) : ""}${t.muted ? " (muted)" : ""}</text>`);
  });
  out.push(`<text x="${W - 8}" y="18" font-size="13" text-anchor="end" fill="#99a">${s.scale}${s.frozen != null ? " · FROZEN" : ""} · no audio</text>`);
  // the ground behind the drawing too, so no light paper shows where the box is not the drawing's shape
  return `<svg viewBox="0 0 ${W} ${H}" width="100%" height="100%" style="display:block;background:#10121a">${out.join("")}</svg>`;
}
