// Three shelves, each a column and a drop target. A book is a handle: a click stars it and a drag carries it, on one
// element, both reading its wb-value.

export function render(snapshot) {
  const { books, carried, mark } = snapshot.state;
  const book = (b) => `<div id="book-${b.id}" wb-control="move" wb-drag="move" wb-value='{"id":${b.id}}' wb-phase="phase" style="margin:4px;padding:8px;border:1px solid #8a6d1c;color:#1a1a1a;background:${b.id === carried ? "#eee" : "#fffbe6"}">book ${b.id}${b.starred ? " *" : ""}</div>`;
  const column = (at) => `<div id="shelf-${at}" wb-over='{"shelf":${at}}' style="flex:1;min-height:160px;padding:4px;border:2px dashed ${mark === at ? "#2563eb" : "#ccc"}">
    <p>shelf ${at}</p>${books.filter((b) => b.shelf === at).map(book).join("")}
  </div>`;
  return `<div style="display:flex;gap:8px;font:14px system-ui, sans-serif">${[0, 1, 2].map(column).join("")}</div>`;
}
