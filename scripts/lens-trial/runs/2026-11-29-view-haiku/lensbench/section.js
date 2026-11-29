// The cross-section view. It draws what the snapshot hands it and reports what a person does. It
// decides nothing: the outline, the rays, the EFL, the BFL and the Grip points all come from the state.
// It imports nothing and loads nothing from the network.

const NS = "http://www.w3.org/2000/svg";
const VIEW_MIN = [-20, -60];
const VIEW_MAX = [240, 60];
const HANDLE_R = 2.4;

function svgEl(name, attrs, parent) {
  const e = document.createElementNS(NS, name);
  for (const k of Object.keys(attrs)) e.setAttribute(k, String(attrs[k]));
  if (parent) parent.appendChild(e);
  return e;
}

class LensSection extends HTMLElement {
  constructor() {
    super();
    this._ready = false;
    this._drag = null;
    this._handles = new Map();
  }

  _ensure() {
    if (this._ready) return;
    this._ready = true;
    this.style.display = "block";
    this.style.width = "100%";

    const svg = svgEl("svg", {
      viewBox: `${VIEW_MIN[0]} ${VIEW_MIN[1]} ${VIEW_MAX[0] - VIEW_MIN[0]} ${VIEW_MAX[1] - VIEW_MIN[1]}`,
      preserveAspectRatio: "none",
    });
    svg.style.display = "block";
    svg.style.width = "100%";
    svg.style.height = "auto";
    svg.style.aspectRatio = `${VIEW_MAX[0] - VIEW_MIN[0]} / ${VIEW_MAX[1] - VIEW_MIN[1]}`;
    svg.style.background = "#fbfbf8";
    svg.style.touchAction = "none";
    this._svg = svg;
    this._gLens = svgEl("g", {}, svg);
    this._gHandles = svgEl("g", {}, svg);
    this.appendChild(svg);

    this._readout = document.createElement("div");
    this._readout.style.cssText = "font:13px system-ui,sans-serif;color:#222;padding:4px 2px;";
    this.appendChild(this._readout);

    svg.addEventListener("pointermove", (ev) => this._move(ev));
    svg.addEventListener("pointerup", (ev) => this._up(ev));
    svg.addEventListener("pointercancel", (ev) => this._up(ev));
  }

  // A pointer's place in the view's frame.
  _toFrame(ev) {
    const m = this._svg.getScreenCTM();
    if (!m) return null;
    const p = this._svg.createSVGPoint();
    p.x = ev.clientX;
    p.y = ev.clientY;
    const q = p.matrixTransform(m.inverse());
    return [q.x, q.y];
  }

  _send(phase, at) {
    const d = this._drag;
    if (!d || !at) return;
    this.dispatchEvent(
      new CustomEvent("wb-grip", {
        bubbles: true,
        composed: true,
        detail: { grip: d.id, index: d.index, at, phase },
      }),
    );
  }

  _down(h, ev) {
    ev.stopPropagation();
    ev.preventDefault();
    this._drag = { id: h.id, index: h.index, start: h.at.slice() };
    // Capture on the view, not the handle: each preview redraws the view, and a handle may be replaced.
    this._svg.setPointerCapture(ev.pointerId);
    // The first event starts the drag from the Grip's own point.
    this._send("preview", this._drag.start);
  }

  _move(ev) {
    if (!this._drag) return;
    this._send("preview", this._toFrame(ev));
  }

  _up(ev) {
    if (!this._drag) return;
    const at = this._toFrame(ev) ?? this._drag.start;
    this._send("commit", at);
    this._drag = null;
  }

  _handle(g) {
    let h = this._handles.get(g.index);
    if (!h) {
      const circle = svgEl(
        "circle",
        { r: HANDLE_R, fill: "#1f5fbf", stroke: "#fff", "stroke-width": 0.6, cursor: "ns-resize" },
        this._gHandles,
      );
      h = { circle, index: g.index, id: g.id, at: g.at };
      circle.addEventListener("pointerdown", (ev) => this._down(h, ev));
      this._handles.set(g.index, h);
    }
    h.id = g.id;
    h.at = g.at;
    h.circle.setAttribute("cx", String(g.at[0]));
    h.circle.setAttribute("cy", String(g.at[1]));
    h.circle.style.display = "";
    return h;
  }

  _draw(s) {
    const st = s.state;
    if (!st) return;

    this._gLens.replaceChildren();
    const g = this._gLens;
    svgEl("line", { x1: VIEW_MIN[0], y1: 0, x2: VIEW_MAX[0], y2: 0, stroke: "#999", "stroke-dasharray": "3 3", "vector-effect": "non-scaling-stroke" }, g);

    // Group the outline by surface, in order from the object side.
    const bySurface = new Map();
    for (const p of st.outline) {
      if (!bySurface.has(p.s)) bySurface.set(p.s, []);
      bySurface.get(p.s).push(p);
    }
    const keys = [...bySurface.keys()].sort((a, b) => a - b);

    // Each glass element: the surface in front of it, and the one behind it, closed at the rim.
    for (let k = 0; k + 1 < keys.length; k++) {
      const front = bySurface.get(keys[k]);
      const back = bySurface.get(keys[k + 1]);
      if (front[0].solid !== 1) continue;
      const pts = [...front, ...back.slice().reverse()].map((p) => `${p.x},${p.y}`).join(" ");
      svgEl("polygon", { points: pts, fill: "#cfe6ff", stroke: "none" }, g);
    }
    for (const key of keys) {
      const pts = bySurface.get(key).map((p) => `${p.x},${p.y}`).join(" ");
      svgEl("polyline", { points: pts, fill: "none", stroke: "#1b1b1b", "stroke-width": 1.2, "vector-effect": "non-scaling-stroke" }, g);
    }

    for (const seg of st.segs) {
      svgEl(
        "line",
        {
          x1: seg.x0,
          y1: seg.y0,
          x2: seg.x1,
          y2: seg.y1,
          stroke: seg.lost ? "#d9a441" : "#c2185b",
          "stroke-width": 0.8,
          "stroke-dasharray": seg.lost ? "2 2" : "",
          "vector-effect": "non-scaling-stroke",
        },
        g,
      );
    }

    svgEl(
      "line",
      { x1: st.imageX, y1: -st.imageHalf, x2: st.imageX, y2: st.imageHalf, stroke: "#0a7a4b", "stroke-width": 2.4, "vector-effect": "non-scaling-stroke" },
      g,
    );

    const seen = new Set();
    for (const gr of s.grips ?? []) {
      this._handle(gr);
      seen.add(gr.index);
    }
    for (const [index, h] of this._handles) {
      if (!seen.has(index)) h.circle.style.display = "none";
    }

    this._readout.textContent = st.problem
      ? `Cannot trace: ${st.problem}`
      : `EFL ${st.efl.toFixed(2)} mm   BFL ${st.bfl.toFixed(2)} mm`;
  }

  set snapshot(s) {
    try {
      this._ensure();
      this._draw(s);
    } catch (err) {
      this._readout.textContent = `view error: ${err && err.message ? err.message : err}`;
    }
  }
}

if (!customElements.get("lensbench-section")) {
  customElements.define("lensbench-section", LensSection);
}
