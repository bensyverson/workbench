export function render(snapshot) {
  const d = snapshot.state.data;
  const r = Math.min(80, 80 * (1.2 / d.aperture) ** 0.75);
  const blades = [];
  for (let i = 0; i < 7; i++) {
    const a = (i / 7) * Math.PI * 2 + d.aperture * 0.15;
    blades.push(`${(100 + r * Math.cos(a)).toFixed(1)},${(100 + r * Math.sin(a)).toFixed(1)}`);
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 220" style="width:100%;height:100%">` +
    `<circle cx="100" cy="100" r="90" fill="#222"/><polygon points="${blades.join(" ")}" fill="#bfe3ff"/>` +
    `<text x="100" y="210" text-anchor="middle" font-size="16" fill="#888">f/${d.aperture.toFixed(1)} at ${d.focal.toFixed(0)} mm</text></svg>`;
}
