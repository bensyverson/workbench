// The badge's view: plain DOM across its frame's extent. It decides nothing: the number and whether it is loud are
// reads; the beat is the part's state.

customElements.define("badge-label", class extends HTMLElement {
  #snap = null;

  connectedCallback() {
    this.style.cssText = "display:grid;place-items:center;width:100%;height:100%;box-sizing:border-box;border:1px dashed #ffd27f;font:12px system-ui;color:#fff;pointer-events:none";
    this.#draw();
  }
  set snapshot(snap) { this.#snap = snap; this.#draw(); }
  get snapshot() { return this.#snap; }

  #draw() {
    const snap = this.#snap;
    if (!snap || !this.isConnected) return;
    this.style.background = snap.reads.loud ? "rgba(170, 40, 40, 0.85)" : "rgba(40, 90, 140, 0.85)";
    this.textContent = `${snap.reads.shown} poked · beat ${snap.state.beats}`;
  }
});
