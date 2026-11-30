// The page with the lines set on it.
const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const { width, height, lines } = snapshot.state;
  const text = lines.map((l) => `<text wb-at="10 ${l.y}" font-size="14">${esc(l.words)}</text>`).join("");
  return `<svg><rect x="0" y="0" width="${width}" height="${height}" fill="#fff" stroke="#999" stroke-width="1"/>${text}</svg>`;
}
