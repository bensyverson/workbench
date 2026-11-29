// The table view: plain DOM from two reads, a bounded list of structs (`rows`) and a struct (`total`). No frame, so it
// cannot be stacked; it sits in a tab.

customElements.define("dots-table", class extends HTMLElement {
  #snap = null;

  connectedCallback() { this.style.cssText = "display:block;padding:6px;font:12px system-ui"; this.#draw(); }
  set snapshot(snap) { this.#snap = snap; this.#draw(); }
  get snapshot() { return this.#snap; }

  #draw() {
    const snap = this.#snap;
    if (!snap || !this.isConnected) return;
    const { rows, total } = snap.reads;
    const cell = (tag, text) => Object.assign(document.createElement(tag), { textContent: String(text) });
    const table = document.createElement("table");
    const head = document.createElement("tr");
    head.append(cell("th", "x"), cell("th", "y"), cell("th", "r"));
    table.append(head, ...rows.map((d) => { const tr = document.createElement("tr"); tr.append(cell("td", d.x), cell("td", d.y), cell("td", d.r)); return tr; }));
    const sum = Object.assign(cell("p", `${total.dots} dots · poked ${total.poked}`), { className: "total" });
    this.replaceChildren(table, sum);
  }
});
