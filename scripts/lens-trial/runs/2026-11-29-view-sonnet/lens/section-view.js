// The cross-section: maps the snapshot to SVG and a handle drag to wb-grip. It decides nothing.
const NS = "http://www.w3.org/2000/svg";

const make = (tag, attrs, parent) => {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  if (parent) parent.appendChild(el);
  return el;
};
const points = (list) => list.map((p) => p[0] + "," + p[1]).join(" ");

class LensSection extends HTMLElement {
  constructor() {
    super();
    const root = this.attachShadow({ mode: "open" });
    const style = document.createElement("style");
    style.textContent = `
      :host { display: block; width: 100%; font: 13px system-ui, sans-serif; }
      .readout { padding: 6px 8px; display: flex; flex-wrap: wrap; gap: 4px 18px; }
      svg { display: block; width: 100%; height: auto; background: #fbfaf7; touch-action: none; user-select: none; }
      polygon, polyline, line, circle { vector-effect: non-scaling-stroke; }
      .glass { fill: #9fd0ee; fill-opacity: 0.45; stroke: #1d4f73; stroke-width: 1.2; }
      .ray { fill: none; stroke-width: 1; }
      .axis { stroke: #d1461f; } .field { stroke: #2c7a3f; } .blocked { opacity: 0.35; stroke-dasharray: 4 3; }
      .center { stroke: #999; stroke-dasharray: 8 4 2 4; }
      .stop { stroke: #222; stroke-width: 3; }
      .film { stroke: #7a3fa0; stroke-width: 3; }
      .handle { fill: #fff; stroke: #1d4f73; stroke-width: 1.5; cursor: ew-resize; }
      .handle.off { stroke: #aaa; cursor: not-allowed; }
      text { fill: #222; }`;
    this._readout = document.createElement("div");
    this._readout.className = "readout";
    this._svg = make("svg", { preserveAspectRatio: "none" });
    this._picture = make("g", {}, this._svg);
    this._handles = make("g", {}, this._svg);
    root.append(style, this._readout, this._svg);
    this._drag = null;
    this._svg.addEventListener("pointermove", (e) => this._move(e));
    this._svg.addEventListener("pointerup", (e) => this._end(e));
    this._svg.addEventListener("pointercancel", (e) => this._end(e));
  }

  set snapshot(snap) {
    try { this._draw(snap); } catch (error) { this._readout.textContent = "cannot draw: " + error.message; }
  }

  _at(e) {
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(this._svg.getScreenCTM().inverse());
    return [p.x, p.y];
  }

  _send(at, phase, e) {
    this.dispatchEvent(new CustomEvent("wb-grip", {
      bubbles: true, composed: true,
      detail: { grip: this._drag.grip, index: this._drag.index, at, phase },
    }));
  }

  _down(e, g) {
    if (g.disabled) return;
    e.preventDefault();
    this._drag = { grip: g.id, index: g.index, pointer: e.pointerId, last: this._at(e) };
    this._svg.setPointerCapture(e.pointerId);
    this._send(this._drag.last, "preview", e);
  }

  _move(e) {
    if (!this._drag || e.pointerId !== this._drag.pointer) return;
    this._drag.last = this._at(e);
    this._send(this._drag.last, "preview", e);
  }

  _end(e) {
    if (!this._drag || e.pointerId !== this._drag.pointer) return;
    this._send(e.type === "pointercancel" ? this._drag.last : this._at(e), "commit", e);
    this._drag = null;
  }

  _draw(snap) {
    const s = snap.state;
    const { min, max } = snap.frame.extent;
    const width = max[0] - min[0];
    const height = max[1] - min[1];
    this._svg.setAttribute("viewBox", min[0] + " " + min[1] + " " + width + " " + height);
    this._svg.style.aspectRatio = width + " / " + height;
    const unit = width / 800; // about one screen pixel at an 800 px wide view

    const f = (v) => v.toFixed(2);
    const items = [
      "EFL " + (s.afocal ? "afocal" : f(s.efl) + " mm"),
      "BFL " + (s.afocal ? "afocal" : f(s.bfl) + " mm"),
      "f/" + f(s.fNumber) + (s.fNumber > s.fNumberAsked + 0.005 ? " (stop is wide open)" : ""),
      "field " + f(s.field) + "°",
      "image height " + (s.chiefBlocked ? "blocked" : f(s.chiefHeight) + " mm"),
      s.formatWidth + "×" + s.formatHeight + " mm needs " + f(s.coverageAngle) + "°",
      s.blockedRays + " rays blocked",
    ];
    this._readout.replaceChildren(...items.map((t) => { const span = document.createElement("span"); span.textContent = t; return span; }));

    const g = this._picture;
    g.replaceChildren();
    const line = (x1, y1, x2, y2, cls) => make("line", { x1, y1, x2, y2, class: cls }, g);
    const label = (x, y, content, size = 11) => {
      const t = make("text", { x, y, "font-size": size * unit, "text-anchor": "middle" }, g);
      t.textContent = content;
    };
    line(min[0], 0, max[0], 0, "center");
    for (const e of s.elements) {
      const poly = make("polygon", { points: points(e.outline), class: "glass" }, g);
      make("title", {}, poly).textContent = e.glass + "  nd " + e.nd + "  vd " + e.vd;
      const mid = (e.outline[12][0] + e.outline[37][0]) / 2;
      label(mid, 3 * unit, e.glass, 9);
    }
    for (const r of s.rays) make("polyline", { points: points(r.points), class: "ray " + r.kind + (r.blocked ? " blocked" : "") }, g);
    const blade = Math.max(s.stopSemi * 1.3, s.stopRadius + 4 * unit);
    line(s.stopZ, -blade, s.stopZ, -s.stopRadius, "stop");
    line(s.stopZ, s.stopRadius, s.stopZ, blade, "stop");
    label(s.stopZ, -blade - 4 * unit, "stop");
    line(s.imageZ, -s.halfDiagonal, s.imageZ, s.halfDiagonal, "film");
    label(s.imageZ, -s.halfDiagonal - 4 * unit, "image plane");

    // Handles are reused, never replaced, so a drag keeps its target.
    while (this._handles.children.length < snap.grips.length) {
      const circle = make("circle", { class: "handle" }, this._handles);
      make("title", {}, circle);
      circle.addEventListener("pointerdown", (e) => this._down(e, circle._grip));
    }
    while (this._handles.children.length > snap.grips.length) this._handles.lastChild.remove();
    snap.grips.forEach((grip, i) => {
      const circle = this._handles.children[i];
      const handle = s.handles[grip.index];
      circle._grip = grip;
      circle.setAttribute("cx", grip.at[0]);
      circle.setAttribute("cy", grip.at[1]);
      circle.setAttribute("r", 5 * unit);
      circle.setAttribute("class", "handle" + (grip.disabled ? " off" : ""));
      const words = handle ? "surface " + handle.surface + ", radius " + handle.radius + " mm" : "radius";
      circle.firstChild.textContent = words;
      if (this._drag && this._drag.index === grip.index) label(grip.at[0], grip.at[1] - 9 * unit, words, 12);
    });
  }
}

customElements.define("lens-section", LensSection);
