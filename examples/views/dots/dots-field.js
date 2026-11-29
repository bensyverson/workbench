// The field view: an SVG whose viewBox is the view's frame, so a point of the snapshot is a point of the picture.
// It decides nothing: dots come from the state, the count and the widest radius from its reads, a handle from each
// Grip of the snapshot; a gesture leaves as an event the host checks (wb-control, wb-edit, wb-grip).

const NS = "http://www.w3.org/2000/svg";
const svg = (tag, attrs = {}) => { const el = document.createElementNS(NS, tag); for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v)); return el; };

customElements.define("dots-field", class extends HTMLElement {
  #snap = null;
  #svg = null;
  #caption = null;
  #dragging = null;

  connectedCallback() {
    if (this.#svg) return;
    this.style.cssText = "display:block;position:relative;width:100%;height:100%;background:#101820;color:#cfe8ff;font:12px system-ui";
    this.#svg = svg("svg", { preserveAspectRatio: "none", style: "position:absolute;inset:0;width:100%;height:100%;touch-action:none" });
    this.#caption = Object.assign(document.createElement("div"), { className: "caption" });
    this.#caption.style.cssText = "position:absolute;left:6px;top:4px;pointer-events:none";
    const bar = document.createElement("div");
    bar.style.cssText = "position:absolute;left:6px;bottom:4px;display:flex;gap:4px";
    const button = (label, cls, act) => { const b = Object.assign(document.createElement("button"), { textContent: label, className: cls }); b.style.cssText = "color:#101820;background:#cfe8ff;border:0;padding:1px 6px"; b.addEventListener("click", act); bar.append(b); };
    // a Control's record, stamped by the host from the click's own time
    button("Poke", "poke", (e) => this.#send("wb-control", { control: "poke", value: { value: 1 }, time: e.timeStamp }));
    // an argument of the Program's text: the first dot's radius, one larger
    button("Bigger", "bigger", () => { const d = this.#snap?.state.dots[0]; if (d) this.#send("wb-edit", { to: d.radius, value: d.r + 1 }); });
    // the first Grip, five units to the right: what a drag does, for a keyboard
    button("Nudge", "nudge", () => { const g = this.#snap?.grips[0]; if (!g || g.disabled) return; this.#grip(g, g.at, "preview"); this.#grip(g, [g.at[0] + 5, g.at[1]], "commit"); });
    this.append(this.#svg, this.#caption, bar);
    this.#svg.addEventListener("pointermove", (e) => { if (this.#dragging) this.#grip(this.#dragging, this.#point(e), "preview"); });
    const end = (e) => { if (this.#dragging) { this.#grip(this.#dragging, this.#point(e), "commit"); this.#dragging = null; } };
    this.#svg.addEventListener("pointerup", end);
    this.#svg.addEventListener("pointercancel", end);
    this.#draw();
  }

  set snapshot(snap) { this.#snap = snap; this.#draw(); }
  get snapshot() { return this.#snap; }

  #send(type, detail) { this.dispatchEvent(new CustomEvent(type, { detail, bubbles: true })); }
  #grip(g, at, phase) { this.#send("wb-grip", { grip: g.id, index: g.index, at, phase }); }
  /** A pointer event's place in the frame: the SVG's own matrix, inverted. */
  #point(e) { const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(this.#svg.getScreenCTM().inverse()); return [p.x, p.y]; }

  #draw() {
    const snap = this.#snap;
    if (!snap || !this.#svg) return;
    const { min, max } = snap.frame.extent;
    this.#svg.setAttribute("viewBox", `${min[0]} ${min[1]} ${max[0] - min[0]} ${max[1] - min[1]}`);
    const marks = [
      ...snap.state.dots.map((d) => ({ cls: "dot", cx: d.x, cy: d.y, r: d.r, fill: "#1d3a4a", stroke: "#7fd3ff" })),
      ...snap.grips.map((g) => ({ cls: g.disabled ? "grip off" : "grip", cx: g.at[0], cy: g.at[1], r: 3, fill: g.disabled ? "#666" : "#ffd27f", stroke: "#000", grip: g })),
    ];
    // one circle per mark, kept across snapshots so a drag keeps its handle
    while (this.#svg.children.length > marks.length) this.#svg.lastChild.remove();
    marks.forEach((m, i) => {
      let c = this.#svg.children[i];
      if (!c) {
        c = svg("circle");
        c.addEventListener("pointerdown", (e) => { const g = c.grip; if (!g || g.disabled) return; e.preventDefault(); this.#svg.setPointerCapture(e.pointerId); this.#dragging = g; this.#grip(g, this.#point(e), "preview"); });
        this.#svg.append(c);
      }
      c.grip = m.grip ?? null;
      for (const k of ["cx", "cy", "r", "fill", "stroke"]) c.setAttribute(k, String(m[k]));
      c.setAttribute("class", m.cls);
    });
    this.#caption.textContent = `${snap.reads.count} dots, widest ${snap.reads.widest} · poked ${snap.state.poked} · T ${snap.T.toFixed(1)}${snap.status.paused ? " (paused)" : ""}`;
  }
});
