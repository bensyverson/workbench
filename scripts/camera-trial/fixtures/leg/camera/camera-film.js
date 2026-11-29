// The reference camera's film view (a fixture, never a leg's input): the state's film, one square per cell, on a
// canvas of exactly cols by rows pixels scaled up by CSS. Row 0 is the film's bottom, so it is drawn last row first.
// A cell's color is the state's own red, green and blue for it (the runtime splits each source's light by its
// wavelength), each as a share of the peak the state holds; the element decides nothing.

customElements.define("camera-film", class extends HTMLElement {
  constructor() {
    super();
    this.canvas = document.createElement("canvas");
    this.canvas.style.cssText = "display:block;width:100%;image-rendering:pixelated;background:#000";
    this.caption = document.createElement("div");
    this.caption.style.cssText = "font:12px ui-monospace,Menlo,monospace;color:#dfe6f2;background:#10141c;padding:4px 8px";
  }
  connectedCallback() { this.style.display = "block"; this.append(this.canvas, this.caption); }
  /** @param {any} snap */
  set snapshot(snap) {
    const s = snap?.state;
    if (!s || !Array.isArray(s.film) || !(s.cols > 0) || !(s.rows > 0)) return;
    const { cols, rows } = s;
    const channels = [s.red, s.green, s.blue].map((c) => (Array.isArray(c) ? c : s.film));
    if (this.canvas.width !== cols || this.canvas.height !== rows) { this.canvas.width = cols; this.canvas.height = rows; }
    const ctx = this.canvas.getContext("2d");
    if (!ctx) return;
    const image = ctx.createImageData(cols, rows);
    const peak = s.peak > 0 ? s.peak : 1;
    for (let row = 0; row < rows; row++) {
      for (let col = 0; col < cols; col++) {
        // a square root so the dim skirt of a blurred point shows beside its core
        const at = 4 * ((rows - 1 - row) * cols + col);
        channels.forEach((c, i) => { image.data[at + i] = Math.round(255 * Math.sqrt(Math.min(1, (c[row * cols + col] ?? 0) / peak))); });
        image.data[at + 3] = 255;
      }
    }
    ctx.putImageData(image, 0, 0);
    this.caption.textContent = snap.reads?.lit === true ? `film ${cols} x ${rows}: ${s.reached} of ${s.sent} rays reached it through ${s.surfaces} surfaces` : `film ${cols} x ${rows}: dark`;
  }
});
