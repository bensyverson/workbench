// The lens in cross-section, as a web view. The frame rule: the `view` frame's min lands on the element's top left and
// its max on the bottom right, and only where a point lands is the frame's; text, strokes and handles are sized in CSS
// pixels, so they read the same in a box of any size. The outer SVG has no viewBox (its units are CSS pixels); the
// picture is a nested SVG whose viewBox is the frame's extent, with strokes that do not scale; the labels and the
// handles sit in the outer SVG, placed by percent. Nothing is measured, and the host sizes the box. Every point drawn
// is the state's own (the runtime lays the glass, the rays, the stop and the image plane out in the frame); this
// element only maps them to SVG and a drag of a handle to wb-grip events. It decides nothing.

const SVG = "http://www.w3.org/2000/svg";
const PAPER = "#10141c", GLASS = "#7fb8ff40", EDGE = "#a8ceff", INK = "#dfe6f2", HANDLE = "#ffb454";

/** An SVG element with attributes. @param {string} tag @param {Record<string, string | number>} attrs */
function el(tag, attrs) {
  const node = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  return node;
}

/** A list of [x, y] points as an SVG points attribute; a point that is not two finite numbers is left out. @param {unknown} points */
function pointsOf(points) {
  if (!Array.isArray(points)) return "";
  return points.filter((p) => Array.isArray(p) && Number.isFinite(p[0]) && Number.isFinite(p[1])).map((p) => `${p[0]},${p[1]}`).join(" ");
}

class LensbenchSection extends HTMLElement {
  constructor() {
    super();
    /** The handle being dragged: its Grip's id and index. @type {{ grip: string, index: number } | null} */
    this.held = null;
    /** @type {any} */
    this.last = null;
    this.svg = el("svg", { width: "100%", height: "100%" });
    /** The picture, in the frame's units: its viewBox is the frame's extent. */
    this.picture = el("svg", { preserveAspectRatio: "none", x: 0, y: 0, width: "100%", height: "100%" });
    /** The labels and handles, in CSS pixels, placed by percent of the box. */
    this.marks = el("g", {});
    this.svg.append(this.picture, this.marks);
    this.svg.style.display = "block";
    this.svg.style.touchAction = "none";
    // The pointer is captured by the SVG, not by a handle: every snapshot redraws the handles, and a handle that
    // was replaced mid-drag would drop its capture.
    this.svg.addEventListener("pointerdown", (e) => this.down(e));
    this.svg.addEventListener("pointermove", (e) => { if (this.held) this.send(e, "preview"); });
    this.svg.addEventListener("pointerup", (e) => this.up(e, "commit"));
    this.svg.addEventListener("pointercancel", (e) => this.up(e, "commit"));
  }

  connectedCallback() {
    // the host sizes the element's place from the frame's extent; the element fills it
    this.style.display = "block";
    this.style.width = "100%";
    this.style.height = "100%";
    if (!this.svg.isConnected) this.appendChild(this.svg);
  }

  /** The host's one property: the shown instant. Never throws. */
  set snapshot(snap) {
    this.last = snap;
    try { this.draw(snap); } catch (e) { this.clear(); this.title = `the view could not draw: ${/** @type {Error} */ (e).message}`; }
  }
  get snapshot() { return this.last; }

  clear() {
    this.picture.replaceChildren();
    this.marks.replaceChildren();
  }

  /** @param {any} snap */
  draw(snap) {
    const extent = snap?.frame?.extent;
    if (!extent) { this.clear(); return; }
    const [x0, y0] = extent.min, [x1, y1] = extent.max;
    const w = x1 - x0, h = y1 - y0;
    this.picture.setAttribute("viewBox", `${x0} ${y0} ${w} ${h}`);
    /** Where a frame point lands, as a percent of the box. @param {number} v @param {number} from @param {number} size */
    const pct = (v, from, size) => `${((v - from) / size) * 100}%`;
    const s = snap.state ?? {};
    // the picture: points in frame units, widths in CSS pixels
    const FIXED = "non-scaling-stroke";
    /** @type {Element[]} */
    const nodes = [el("rect", { x: x0, y: y0, width: w, height: h, fill: PAPER })];
    for (const g of s.glass ?? []) nodes.push(el("polygon", { points: pointsOf(g.points), fill: GLASS, stroke: EDGE, "stroke-width": 1.5, "stroke-linejoin": "round", "vector-effect": FIXED }));
    for (const l of s.lines ?? []) nodes.push(el("polyline", { points: pointsOf(l.points), fill: "none", stroke: l.color, "stroke-width": l.width, "stroke-linecap": "round", "stroke-linejoin": "round", "vector-effect": FIXED }));
    this.picture.replaceChildren(...nodes);
    // the labels: real text at 13 CSS pixels, a fixed inset from the box's top and bottom left
    /** @type {Element[]} */
    const marks = [];
    for (const [text, y, dy] of /** @type {[unknown, string, number][]} */ ([[s.label, "0%", 24], [s.status, "100%", -14]])) {
      const t = el("text", { x: 12, y, dy, fill: INK, "font-family": "ui-monospace, Menlo, monospace", "font-size": 13 });
      t.textContent = typeof text === "string" ? text : "";
      marks.push(t);
    }
    for (const g of snap.grips ?? []) {
      if (!Array.isArray(g.at)) continue;
      const held = this.held && this.held.grip === g.id && this.held.index === g.index;
      const handle = el("circle", { cx: pct(g.at[0], x0, w), cy: pct(g.at[1], y0, h), r: held ? 8 : 6, fill: g.disabled ? "none" : HANDLE, stroke: g.disabled ? "#7a8496" : "#10141c", "stroke-width": 1.5 });
      if (!g.disabled) {
        handle.setAttribute("data-grip", g.id);
        handle.setAttribute("data-index", String(g.index));
        /** @type {SVGElement} */ (handle).style.cursor = "ew-resize";
      }
      const tip = el("title", {});
      tip.textContent = `${g.label ?? g.id} ${g.index + 1}${g.disabled ? " (not editable)" : ""}`;
      handle.appendChild(tip);
      marks.push(handle);
    }
    this.marks.replaceChildren(...marks);
  }

  /** The pointer's place in the frame: the picture's own user space, since its viewBox is the frame's extent. @param {PointerEvent} e */
  place(e) {
    const paper = /** @type {SVGGraphicsElement | null} */ (this.picture.firstElementChild);
    const m = paper?.getScreenCTM();
    if (!m) return null;
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    return [p.x, p.y];
  }

  /** @param {PointerEvent} e */
  down(e) {
    const target = /** @type {Element | null} */ (e.target);
    const handle = target?.closest?.("[data-grip]");
    if (!handle) return;
    this.held = { grip: /** @type {string} */ (handle.getAttribute("data-grip")), index: Number(handle.getAttribute("data-index")) };
    this.svg.setPointerCapture(e.pointerId);
    e.preventDefault();
    this.send(e, "preview");
  }

  /** @param {PointerEvent} e @param {"preview" | "commit"} phase */
  up(e, phase) {
    if (!this.held) return;
    this.send(e, phase);
    this.held = null;
    if (this.svg.hasPointerCapture(e.pointerId)) this.svg.releasePointerCapture(e.pointerId);
  }

  /** @param {PointerEvent} e @param {"preview" | "commit"} phase */
  send(e, phase) {
    const at = this.place(e);
    if (!this.held || !at) return;
    this.dispatchEvent(new CustomEvent("wb-grip", { bubbles: true, detail: { grip: this.held.grip, index: this.held.index, at, phase } }));
  }
}

if (!customElements.get("lensbench-section")) customElements.define("lensbench-section", LensbenchSection);
