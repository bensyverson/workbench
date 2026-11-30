// Render view for a reading list. The records its gestures send are described in controls.md.

const COLUMNS = [
  { id: "toread", title: "To read" },
  { id: "reading", title: "Reading" },
  { id: "read", title: "Read" },
];
const MAX_CARDS = 100;

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
const json = (value) => esc(JSON.stringify(value));

// The landing mark is paint only (box-shadow): a preview must not add, remove or move
// elements, or the targets shift under the pointer and the keyless patch hands the
// dragged element's node to another card.
const MARK = "box-shadow:inset 0 3px 0 #1565c0;";

function card(c, drag) {
  const dragged = drag !== null && drag.id === c.id;
  const landing = drag !== null && !dragged && drag.column === c.column && drag.before === c.id;
  // The li is both the card's own drop target (so hovering the dragged card means "stay")
  // and the click target; the drag handle is the child that fills it.
  return `<li wb-over="${json({ column: c.column, before: c.id })}" wb-control="favorite" wb-value="${json({ value: c.id })}" style="padding:3px 0;${landing ? MARK : ""}">`
    + `<div wb-drag="move" wb-phase="phase" wb-value="${json({ id: c.id })}" style="padding:8px;border:1px solid #999;border-radius:4px;cursor:grab;user-select:none;touch-action:none;opacity:${dragged ? "0.4" : "1"};">`
    + `<span>${c.favorite ? "&#9733;" : "&#9734;"}</span> <span>${esc(c.title)}</span>`
    + `</div></li>`;
}

function column(col, cards, drag) {
  const own = cards.filter((c) => c.column === col.id).sort((a, b) => a.order - b.order);
  const first = own.length > 0 ? own[0].id : "";
  const atEnd = drag !== null && drag.column === col.id && drag.before === "";
  return `<section wb-over="${json({ column: col.id, before: "" })}" style="flex:1;min-width:0;display:flex;flex-direction:column;background:#f2f2f2;padding:8px;">`
    + `<h2 wb-over="${json({ column: col.id, before: first })}" style="margin:0;padding:0 0 8px;font-size:15px;">${esc(col.title)} (${own.length})</h2>`
    + `<ul style="list-style:none;margin:0;padding:0;">`
    + own.map((c) => card(c, drag)).join("")
    + `<li wb-over="${json({ column: col.id, before: "" })}" style="height:32px;${atEnd ? MARK : ""}"></li>`
    + `</ul></section>`;
}

export function render(snapshot) {
  const cards = snapshot.state.cards;
  const drag = snapshot.state.drag ?? null;
  const full = cards.length >= MAX_CARDS;
  // The outer wb-over says "nowhere", so that leaving the columns changes the record
  // and the mark is cleared.
  return `<div wb-over="${json({ column: "none", before: "" })}" style="font-family:sans-serif;padding:8px;min-height:100%;">`
    + `<button type="button" wb-control="add" wb-value="${json({ add: true })}"${full ? ' disabled="disabled"' : ""}>Add card</button>`
    + `<div style="display:flex;gap:8px;margin-top:8px;align-items:stretch;">`
    + COLUMNS.map((col) => column(col, cards, drag)).join("")
    + `</div></div>`;
}
