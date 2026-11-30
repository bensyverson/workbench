// The piano roll element. It draws the snapshot's state and sends what the pointer does; the runtime decides.
const BEAT = 32; // pixels per beat: a long pattern scrolls instead of shrinking
const ROW = 18;
const KEYS = 44; // width of the pitch labels
const HEAD = 20; // height of the beat numbers
const HANDLE = 9;
const SVG = "http://www.w3.org/2000/svg";

const el = (tag, attrs, parent) => {
  const node = document.createElementNS(SVG, tag);
  for (const k of Object.keys(attrs)) node.setAttribute(k, attrs[k]);
  if (parent) parent.appendChild(node);
  return node;
};

const STYLE = `
  :host { display: block; width: 100%; height: 100%; }
  .scroll { width: 100%; height: 100%; overflow: auto; background: #fff; color: #222; font: 11px sans-serif; }
  .sheet { width: max-content; }
  .top { display: flex; position: sticky; top: 0; z-index: 2; height: ${HEAD}px; background: #fff; }
  .rest { display: flex; }
  .top > div, .rest > div { flex: none; }
  .corner { position: sticky; left: 0; z-index: 1; width: ${KEYS}px; background: #fff; }
  .keys { position: sticky; left: 0; z-index: 1; background: #fff; }
  svg { display: block; user-select: none; -webkit-user-select: none; }
  text { fill: #222; pointer-events: none; }
  .grid { cursor: pointer; }
  .note { fill: #3a76d8; stroke: #1d4a99; }
  .handle { fill: #12306b; cursor: ew-resize; touch-action: none; }
  .playhead { stroke: #e0402a; stroke-width: 2; pointer-events: none; }
`;

class PianoRollGrid extends HTMLElement {
  constructor() {
    super();
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `<style>${STYLE}</style><div class="scroll"><div class="sheet"><div class="top"><div class="corner"></div><div class="head"></div></div><div class="rest"><div class="keys"></div><div class="body"></div></div></div></div>`;
    this._head = root.querySelector(".head");
    this._keys = root.querySelector(".keys");
    this._body = root.querySelector(".body");
    this._state = null;
    this._shape = "";
    this._bars = new Map();
    this._press = null; // a pointer down on an empty cell or a note, until it is released
    this._drag = null; // a handle held
    this._onKey = (e) => { if (e.key === "Escape") this._cancel(); };
  }

  connectedCallback() { window.addEventListener("keydown", this._onKey); }
  disconnectedCallback() { window.removeEventListener("keydown", this._onKey); }

  set snapshot(snapshot) {
    const state = snapshot && snapshot.state;
    if (!state || !state.rows || !state.notes) return;
    this._state = state;
    const shape = JSON.stringify([state.beats, state.group, state.rows.map((r) => r.pitch)]);
    if (shape !== this._shape) this._build(state, shape);
    this._drawNotes(state);
    const x = state.playhead * BEAT;
    this._line.setAttribute("x1", x);
    this._line.setAttribute("x2", x);
  }

  // The parts that change only when the Program does. The scroll box is kept, so a scroll position survives.
  _build(state, shape) {
    this._shape = shape;
    this._bars.clear();
    this._drag = null;
    this._press = null;
    const width = state.beats * BEAT;
    const height = state.rows.length * ROW;

    this._head.textContent = "";
    const head = el("svg", { width, height: HEAD }, this._head);
    for (let b = 0; b < state.beats; b++) {
      const first = b % state.group === 0;
      el("text", { x: b * BEAT + 3, y: 14, "font-weight": first ? "bold" : "normal" }, head).textContent =
        first ? `${b / state.group + 1} · ${b}` : `${b}`;
    }

    this._keys.textContent = "";
    const keys = el("svg", { width: KEYS, height }, this._keys);
    state.rows.forEach((row, i) => {
      el("rect", { x: 0, y: i * ROW, width: KEYS, height: ROW, fill: row.sharp ? "#444" : "#fff", stroke: "#bbb" }, keys);
      const label = el("text", { x: 6, y: i * ROW + 13 }, keys);
      label.textContent = row.label;
      if (row.sharp) label.setAttribute("style", "fill: #fff");
    });

    this._body.textContent = "";
    const svg = el("svg", { width, height, class: "grid" }, this._body);
    state.rows.forEach((row, i) => {
      el("rect", { x: 0, y: i * ROW, width, height: ROW, fill: row.sharp ? "#e6e8ee" : "#fafbfc", stroke: "#d4d7de" }, svg);
    });
    for (let b = 0; b <= state.beats; b++) {
      const first = b % state.group === 0;
      el("line", { x1: b * BEAT, x2: b * BEAT, y1: 0, y2: height, stroke: first ? "#667" : "#cdd0d8", "stroke-width": first ? 2 : 1 }, svg);
    }
    this._notes = el("g", {}, svg);
    this._line = el("line", { class: "playhead", x1: 0, x2: 0, y1: 0, y2: height }, svg);
    this._svg = svg;
    svg.addEventListener("pointerdown", (e) => this._down(e));
    svg.addEventListener("pointermove", (e) => this._move(e));
    svg.addEventListener("pointerup", (e) => this._up(e));
    svg.addEventListener("pointercancel", () => this._cancel());
    svg.addEventListener("lostpointercapture", () => this._cancel());
  }

  // One bar per note, kept by pitch and start, so a held handle stays the same node while its length changes.
  _drawNotes(state) {
    const seen = new Set();
    for (const note of state.notes) {
      const row = state.rows.findIndex((r) => r.pitch === note.pitch);
      if (row < 0) continue;
      const key = `${note.pitch}:${note.start}`;
      seen.add(key);
      let bar = this._bars.get(key);
      if (!bar) {
        const g = el("g", {}, this._notes);
        bar = { g, rect: el("rect", { class: "note", rx: 3 }, g), handle: el("rect", { class: "handle", rx: 2 }, g) };
        bar.handle.setAttribute("data-start", note.start);
        bar.handle.setAttribute("data-pitch", note.pitch);
        this._bars.set(key, bar);
      }
      const x = note.start * BEAT + 1;
      const y = row * ROW + 2;
      const width = note.length * BEAT - 2;
      for (const [k, v] of [["x", x], ["y", y], ["width", width], ["height", ROW - 4]]) bar.rect.setAttribute(k, v);
      for (const [k, v] of [["x", x + width - HANDLE], ["y", y], ["width", HANDLE], ["height", ROW - 4]]) bar.handle.setAttribute(k, v);
    }
    for (const [key, bar] of this._bars) {
      if (seen.has(key)) continue;
      bar.g.remove();
      this._bars.delete(key);
    }
  }

  // The pointer in beats (across) and rows (down).
  _at(e) {
    const box = this._svg.getBoundingClientRect();
    return [(e.clientX - box.left) / BEAT, (e.clientY - box.top) / ROW];
  }

  _send(control, value, phase, e) {
    const detail = { control, value: { value }, phase };
    if (e) detail.time = e.timeStamp;
    this.dispatchEvent(new CustomEvent("wb-control", { bubbles: true, composed: true, detail }));
  }

  _down(e) {
    if (e.button !== 0 || this._drag) return;
    const handle = e.target.getAttribute("class") === "handle" ? e.target : null;
    if (!handle) {
      this._press = { id: e.pointerId, x: e.clientX, y: e.clientY };
      return;
    }
    e.preventDefault();
    const start = Number(handle.getAttribute("data-start"));
    const pitch = Number(handle.getAttribute("data-pitch"));
    const note = this._state.notes.find((n) => n.start === start && n.pitch === pitch);
    if (!note) return;
    const end = start + note.length;
    // grab: how far from the note's end the pointer took hold, so a press alone changes nothing
    this._drag = { id: e.pointerId, start, pitch, was: end, end, grab: this._at(e)[0] - end, x: e.clientX, y: e.clientY, changed: false };
    this._svg.setPointerCapture(e.pointerId);
  }

  _move(e) {
    const drag = this._drag;
    if (!drag || e.pointerId !== drag.id) return;
    const end = Math.max(0, Math.min(this._state.beats, Math.round(this._at(e)[0] - drag.grab)));
    if (end === drag.end) return;
    drag.end = end;
    drag.changed = true;
    this._send("stretch", [drag.start, drag.pitch, end], "preview", e);
  }

  _up(e) {
    const drag = this._drag;
    let press = this._press;
    this._press = null;
    if (drag && e.pointerId === drag.id) {
      this._drag = null;
      if (drag.changed) {
        if (drag.end !== drag.was) this._send("stretch", [drag.start, drag.pitch, drag.end], "commit", e);
        return;
      }
      press = drag; // the handle is part of the note: a press that dragged nothing is a click on it
    }
    if (!press || e.pointerId !== press.id || Math.hypot(e.clientX - press.x, e.clientY - press.y) > 5) return;
    const [x, rows] = this._at(e);
    const row = this._state.rows[Math.floor(rows)];
    if (row && x >= 0 && x < this._state.beats) this._send("cell", [x, row.pitch], "commit", e);
  }

  // A drag with no release puts the note's length back.
  _cancel() {
    const drag = this._drag;
    this._drag = null;
    this._press = null;
    if (drag && drag.end !== drag.was) this._send("stretch", [drag.start, drag.pitch, drag.was], "commit");
  }
}

if (!customElements.get("pianoroll-grid")) customElements.define("pianoroll-grid", PianoRollGrid);
