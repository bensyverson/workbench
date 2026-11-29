// The render reference leg's second view (fixtures only, never a leg's input): HTML with no frame, whose native inputs
// are bound to the field and aperture Controls. Each input's min and max are the Control's own. It decides nothing.

/** @param {any} snapshot */
export function render(snapshot) {
  const { state } = snapshot;
  return `<form style="display: flex; gap: 16px; align-items: center; padding: 8px 12px; font: 13px system-ui, sans-serif">
    <label>field <input type="range" min="0" max="20" step="0.5" wb-control="field" value="${Number(state.field)}"/> ${Number(state.field).toFixed(1)} deg</label>
    <label>f-number <input type="number" min="1" max="16" step="0.1" wb-control="aperture" value="${Number(state.fnum)}"/></label>
    <span>EFL ${Number(state.efl).toFixed(2)} mm</span>
  </form>`;
}
