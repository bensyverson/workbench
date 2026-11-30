const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const dials = snapshot.state.dials.map((d) => `<circle cx="${d.x}" cy="60" r="40" fill="${d.value > d.limit ? "#d1701d" : "#eee"}"/><text wb-at="${d.x} 60" text-anchor="middle">${esc(d.name)} ${d.value}</text>`).join("");
  return `<svg>${dials}</svg>`;
}
