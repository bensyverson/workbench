// The photograph: draws the state's own cell colours on a canvas, row 0 at the bottom. It decides nothing.

class FilmcamPhoto extends HTMLElement {
  constructor() {
    super();
    this.canvas = document.createElement("canvas");
    this.canvas.style.display = "block";
    this.canvas.style.width = "100%";
    this.canvas.style.imageRendering = "pixelated";
    this.caption = document.createElement("div");
    this.caption.style.font = "13px ui-monospace, Menlo, monospace";
    this.caption.style.padding = "4px 0";
    this.last = null;
  }

  connectedCallback() {
    this.style.display = "block";
    this.style.width = "100%";
    if (!this.canvas.isConnected) this.append(this.canvas, this.caption);
  }

  set snapshot(snap) {
    this.last = snap;
    try {
      const s = snap?.state;
      if (!s) return;
      // 8 canvas pixels to a cell; the box keeps the film's shape in millimetres.
      const w = s.cols * 8, h = s.rows * 8;
      this.canvas.width = w;
      this.canvas.height = h;
      this.canvas.style.aspectRatio = `${s.width} / ${s.height}`;
      const g = this.canvas.getContext("2d");
      for (let row = 0; row < s.rows; row++) {
        for (let col = 0; col < s.cols; col++) {
          g.fillStyle = s.pixels[row * s.cols + col] ?? "#000000";
          g.fillRect(col * 8, h - (row + 1) * 8, 8, 8);
        }
      }
      this.caption.textContent = `${s.status} | ${s.width} x ${s.height} mm, as it lands on the film (upside down)`;
    } catch (e) {
      this.caption.textContent = `the view could not draw: ${e.message}`;
    }
  }

  get snapshot() { return this.last; }
}

if (!customElements.get("filmcam-photo")) customElements.define("filmcam-photo", FilmcamPhoto);
