// The view element of the passing fixture: draws the snapshot's particles as dots.
class ParticlesField extends HTMLElement {
  #snapshot = null;
  set snapshot(v) { this.#snapshot = v; this.#draw(); }
  get snapshot() { return this.#snapshot; }
  connectedCallback() {
    // A property set before the definition loaded sits on the instance; take it over (the lazy-property pitfall).
    if (Object.prototype.hasOwnProperty.call(this, "snapshot")) { const v = this.snapshot; delete this.snapshot; this.snapshot = v; }
    if (this.shadowRoot) return;
    this.attachShadow({ mode: "open" }).innerHTML = "<canvas width=400 height=300></canvas>";
    this.#draw();
  }
  #draw() {
    const c = this.shadowRoot?.querySelector("canvas");
    const s = this.#snapshot?.state;
    if (!c || !s) return;
    const g = c.getContext("2d");
    g.clearRect(0, 0, c.width, c.height);
    for (const p of s.particles) g.fillRect((p.x / s.bounds.width) * c.width, (p.y / s.bounds.height) * c.height, 2, 2);
  }
}
customElements.define("particles-field", ParticlesField);
