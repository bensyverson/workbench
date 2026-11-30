// The face's letters and what it measures. No frame: the view is laid out by its own CSS.
const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const { family, measures } = snapshot.state;
  return `<div style="padding: 12px; font-family: serif">
    <p style="font-size: 28px; margin: 0">ABCDEFG abcdefg 0123</p>
    <p>${esc(family)}: ascent ${measures.ascent}, x-height ${measures.xHeight}</p>
  </div>`;
}
