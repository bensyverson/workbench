// A reading list in three columns. A view with no frame: plain HTML.
// The landing mark takes no space, so a preview never moves a target out from under the pointer.

const COLUMNS = [["toread", "To read"], ["reading", "Reading"], ["read", "Read"]];

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
const json = (value) => esc(JSON.stringify(value));

const CSS = `
.board{font:14px system-ui,sans-serif;padding:8px}
.add{display:flex;gap:8px;margin-bottom:8px}
.columns{display:flex;gap:8px;align-items:stretch}
.column{flex:1;min-width:0;display:flex;flex-direction:column;background:#eee;padding:6px}
.column h2{font-size:14px;margin:0 0 4px}
.column ul{list-style:none;margin:0;padding:0;flex:1;display:flex;flex-direction:column}
.slot{padding:3px 0;border-top:3px solid transparent}
.slot.land{border-top-color:#06c}
.tail{flex:1;min-height:40px}
.card{display:block;width:100%;height:36px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;text-align:left;background:#fff;border:1px solid #bbb;cursor:grab;user-select:none;-webkit-user-select:none;touch-action:none}
.card.dragged{opacity:.4;border-style:dashed}
`;

function card(item, drag) {
  const dragged = drag.id === item.id ? " dragged" : "";
  const value = json({ id: item.id });
  // One wb-value serves both gestures: the click's whole record, and the drag's source fields.
  return `<button type="button" class="card${dragged}" wb-drag="move" wb-phase="phase" wb-control="favorite" wb-value='${value}' aria-pressed="${item.favorite ? "true" : "false"}">${item.favorite ? "★ " : ""}${esc(item.title)}</button>`;
}

function column([key, label], cards, drag) {
  const mine = cards.filter((c) => c.column === key).sort((a, b) => a.order - b.order);
  const landing = (before) => (drag.id !== "" && drag.column === key && drag.before === before ? " land" : "");
  // The slot around a card carries wb-over, so the dragged card's own place is still a target.
  const slots = mine.map((c) => `<li class="slot${landing(c.id)}" wb-over='${json({ column: key, before: c.id })}'>${card(c, drag)}</li>`).join("");
  const end = json({ column: key, before: "" });
  return `<section class="column" wb-over='${end}'><h2>${label}</h2><ul>${slots}<li class="slot tail${landing("")}" wb-over='${end}'></li></ul></section>`;
}

export function render(snapshot) {
  const { cards, draft, drag } = snapshot.state;
  return `<div class="board"><style>${CSS}</style>
<div class="add"><input type="text" maxlength="80" wb-control="draft" value="${esc(draft)}" aria-label="Title"/><button type="button" wb-control="add" wb-value='{}'>Add card</button></div>
<div class="columns">${COLUMNS.map((c) => column(c, cards, drag)).join("")}</div>
</div>`;
}
