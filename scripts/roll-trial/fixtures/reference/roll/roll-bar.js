/** @param {any} snapshot */
export function render(snapshot) {
  return `<label style="padding: 8px">first beat <input type="range" min="0" max="48" step="1" wb-control="scroll" value="${Number(snapshot.state.scroll)}"/></label>`;
}
