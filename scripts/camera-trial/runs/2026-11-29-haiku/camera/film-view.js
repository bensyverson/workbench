// The photograph: the film's grid of cells, each painted with the colour the run's state gives it. It decides
// nothing: the colours, the cells and the frame all come from the snapshot. The frame rule puts the film's
// minimum y at the top, so row 0 (the film's lowest row) is drawn at the top; the image is turned over on the film,
// so it reads the right way up that way. The element then mirrors x, so a light on the scene's right is drawn on the right.
const channel = (v) => Math.round(255 * Math.max(0, Math.min(1, v)));

class CameraPhoto extends HTMLElement {
  set snapshot(s) {
    const st = s && s.state;
    if (!st || !st.red || !st.cols || !st.rows) return;
    const { cols, rows } = st;
    const ext = s.frame && s.frame.extent;
    if (ext) {
      this.style.display = "block";
      this.style.aspectRatio = `${Math.abs(ext.max[0] - ext.min[0])} / ${Math.abs(ext.max[1] - ext.min[1])}`;
    }
    const cells = [];
    for (let r = 0; r < rows; r++) {
      for (let c = 0; c < cols; c++) {
        const i = r * cols + c;
        cells.push(`<rect x="${cols - 1 - c}" y="${r}" width="1" height="1" ` +
          `fill="rgb(${channel(st.red[i])},${channel(st.green[i])},${channel(st.blue[i])})"/>`);
      }
    }
    this.innerHTML = `<svg viewBox="0 0 ${cols} ${rows}" preserveAspectRatio="none" width="100%" height="100%" ` +
      `shape-rendering="crispEdges">${cells.join("")}</svg>`;
  }
}

customElements.define("camera-photo", CameraPhoto);
