// The words on a clear ground; with a source, they are a link to it.
const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const { words, source } = snapshot.state;
  const text = `<text text-anchor="middle" dy="5" font-size="14">${esc(words)}</text>`;
  const marked = source ? `<a href="${esc(source)}" wb-at="120 16">${text}</a>` : `<g wb-at="120 16">${text}</g>`;
  return `<svg>${marked}</svg>`;
}
