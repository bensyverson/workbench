// The reference leg's one view (fixtures only, never a leg's input): the surfaces and rays of the state as SVG in the
// `mm` frame, the frame's extent across the element's box, and a handle per Grip that sends wb-grip. It decides nothing.

const NS = "http://www.w3.org/2000/svg";
/** @param {string} tag @param {Record<string, unknown>} attrs */
const svg = (tag, attrs) => { const el = document.createElementNS(NS, tag); for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v)); return el; };

customElements.define("optic-section", class extends HTMLElement {
  constructor() {
    super();
    /** @type {any} */
    this.held = null;
    this.root = svg("svg", { preserveAspectRatio: "none", width: "100%", height: "100%" });
    this.root.addEventListener("pointerdown", (e) => {
      const handle = /** @type {Element} */ (e.target).closest("[data-grip]");
      if (!handle) return;
      this.held = { grip: handle.getAttribute("data-grip"), index: Number(handle.getAttribute("data-index")) };
      this.root.setPointerCapture(/** @type {PointerEvent} */ (e).pointerId);
      this.send(e, "preview");
    });
    this.root.addEventListener("pointermove", (e) => { if (this.held) this.send(e, "preview"); });
    this.root.addEventListener("pointerup", (e) => { if (this.held) { this.send(e, "commit"); this.held = null; } });
  }
  connectedCallback() { this.style.display = "block"; this.append(this.root); }
  /** @param {any} e @param {string} phase */
  send(e, phase) {
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(/** @type {any} */ (this.root).getScreenCTM().inverse());
    this.dispatchEvent(new CustomEvent("wb-grip", { bubbles: true, detail: { ...this.held, at: [p.x, p.y], phase } }));
  }
  /** @param {any} snap */
  set snapshot(snap) {
    const extent = snap?.frame?.extent;
    if (!extent) return;
    const [x, y] = extent.min, w = extent.max[0] - x, h = extent.max[1] - y;
    this.root.setAttribute("viewBox", `${x} ${y} ${w} ${h}`);
    this.style.aspectRatio = `${w} / ${h}`;
    const line = (/** @type {number[][]} */ pts, /** @type {string} */ stroke) => svg("polyline", { points: pts.map((p) => p.join(",")).join(" "), fill: "none", stroke, "stroke-width": 0.5 });
    this.root.replaceChildren(
      svg("rect", { x, y, width: w, height: h, fill: "#101820" }),
      ...(snap.state.surfaces ?? []).map((/** @type {any} */ sf) => line([[sf.z, -sf.semi], [sf.z, sf.semi]], "#7fd3ff")),
      ...(snap.state.rays ?? []).map((/** @type {any} */ r) => line(r.points, "#ffcc66")),
      ...(snap.grips ?? []).map((/** @type {any} */ g) => svg("circle", { cx: g.at[0], cy: g.at[1], r: 2, fill: g.disabled ? "#666" : "#ffb454", ...(g.disabled ? {} : { "data-grip": g.id, "data-index": g.index }) })),
    );
  }
});
