export function render(snapshot) {
  const s = snapshot.state;
  const cells = [];
  s.rows.forEach((row, j) => {
    let start = 0;
    for (let i = 1; i <= 64; i++) {
      const color = row.slice(start * 6, start * 6 + 6);
      if (i < 64 && row.slice(i * 6, i * 6 + 6) === color) continue;
      cells.push(`<rect x="${start}" y="${j}" width="${i - start + 0.04}" height="1.04" fill="#${color}"/>`);
      start = i;
    }
  });
  const targets = [];
  for (let y = 0; y < 48; y += 4) {
    for (let x = 0; x < 64; x += 4) {
      targets.push(`<rect x="${x}" y="${y}" width="4" height="4" fill="transparent" wb-control="tap" wb-value='{"x":${x + 2},"y":${y + 2}}'/>`);
    }
  }
  const mark = s.mark ? `<rect x="${s.mark.x - 3}" y="${s.mark.y - 3}" width="6" height="6" fill="none" stroke="#ffe14d" stroke-width="2"/>` : "";
  const caption = `${s.lens.focal.toFixed(0)} mm  f/${s.lens.aperture.toFixed(1)}  focus ${s.lens.focus.toFixed(2)} m`;
  return `<svg xmlns="http://www.w3.org/2000/svg"><g shape-rendering="crispEdges">${cells.join("")}</g>${mark}${targets.join("")}` +
    `<text wb-at="0 48" dx="6" dy="-6" font-size="12" fill="#ffffff" pointer-events="none">${caption}</text></svg>`;
}
