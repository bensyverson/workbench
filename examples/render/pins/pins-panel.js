// The panel: HTML with native inputs, no frame. Each input is bound by an attribute (to a field of a Control's record,
// or to a param) and shows the snapshot's value; the shell previews while it moves, commits when it changes, and
// never writes over the input a person is in. Pure: the markup is a function of the snapshot alone.

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

export function render(snapshot) {
  const { state, params } = snapshot;
  const row = "display: grid; grid-template-columns: 4em 1fr 3em; gap: 8px; align-items: center";
  return `<form class="pins-panel" style="display: grid; gap: 10px; padding: 12px; max-width: 340px; font: 13px system-ui, sans-serif">
    <label style="${row}">Title <input id="pins-title" type="text" maxlength="24" wb-control="title" value="${esc(state.title)}"/><span/></label>
    <label style="${row}">Gain <input id="pins-gain" type="range" min="0" max="1" step="0.01" wb-control="gain" value="${state.gain}"/><output>${state.gain.toFixed(2)}</output></label>
    <label style="${row}">Tilt <input id="pins-tilt" type="number" min="-40" max="40" step="1" wb-param="tilt" value="${params.tilt ?? 0}"/><span/></label>
    <label style="${row}">Mode <select id="pins-mode" wb-control="mode" value="${esc(state.mode)}"><option value="soft">soft</option><option value="hard">hard</option></select><span/></label>
    <label><input id="pins-on" type="checkbox" wb-control="on"${state.on ? ' checked="checked"' : ""}/> On</label>
    <div><button id="pins-mute" type="button" wb-control="gain" wb-value='{"value": 0}'>Mute</button> <button id="pins-level" type="button" wb-param="tilt" wb-value="0">Level</button></div>
    <p id="pins-clock" style="margin: 0; color: #667">T ${snapshot.T.toFixed(2)} s${snapshot.status.paused ? ", paused" : ""}</p>
    <p id="pins-echo" style="margin: 0; color: #556">${esc(state.title || "untitled")}: gain ${state.gain.toFixed(2)}, ${state.on ? "on" : "off"}, ${esc(state.mode)}, tilt ${params.tilt ?? 0}</p>
  </form>`;
}
