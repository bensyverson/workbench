// Settings, results and the prescription as a table. Every number comes from the state.
import { GLASSES } from "./glasses.js";

const esc = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");

const slider = (name, label, min, max, step, value, shown) =>
  `<label style="display: block">${label} <input type="range" min="${min}" max="${max}" step="${step}" value="${value}" wb-control="${name}"/> <output>${shown}</output></label>`;

const number = (address, min, max, value) =>
  `<input type="number" min="${min}" max="${max}" step="any" value="${value}" wb-edit="${esc(address)}" style="width: 6em"/>`;

const glassSelect = (address, value) =>
  `<select wb-edit="${esc(address)}" value="${value}">` +
  Object.entries(GLASSES).map(([code, g]) => `<option value="${code}">${code} (nd ${g.nd}, vd ${g.vd})</option>`).join("") +
  "</select>";

export function render(snapshot) {
  const s = snapshot.state;
  const rows = s.surfaces.map((f) =>
    `<tr><td>${f.number}${f.stop ? " (stop)" : ""}</td>` +
    `<td>${f.curved ? number(`${f.address}.radius`, -2000, 2000, f.radius) : "flat"}</td>` +
    `<td>${f.hasThickness ? number(`${f.address}.thickness`, 0, 500, f.thickness) : "to image"}</td>` +
    `<td>${f.glass === "" ? "air" : glassSelect(`${f.address}.glass`, f.glass)}</td>` +
    `<td>${number(`${f.address}.semiDiameter`, 0.5, 200, f.size)}</td></tr>`);
  return `<div style="font: 13px sans-serif; padding: 8px">` +
    `<p><strong>${esc(s.title)}</strong>: ` +
    (s.afocal ? "afocal" : `focal length (EFL) <strong>${s.efl.toFixed(2)} mm</strong>, back focal length (BFL) <strong>${s.bfl.toFixed(2)} mm</strong>`) +
    `</p>` +
    slider("field", "Field angle", 0, 30, 0.5, s.field, `${s.field.toFixed(1)}°`) +
    slider("fnumber", "Aperture", 1, 22, 0.1, s.fnumber, `f/${s.fnumber.toFixed(1)}`) +
    `<p>A lens edit restarts these two at the Program's values. ` +
    `<button wb-edit="${esc(s.address)}.field:0" wb-value="${s.field}">Keep this field angle</button> ` +
    `<button wb-edit="${esc(s.address)}.aperture:0" wb-value="${s.fnumber}">Keep this aperture</button></p>` +
    (s.stopLimited ? `<p>The stop is wide open at f/${s.effective.toFixed(2)}; enlarge its semi-diameter to go faster.</p>` : "") +
    `<p>Image area ${number(`${s.film.address}.width`, 1, 300, s.film.width)} × ${number(`${s.film.address}.height`, 1, 300, s.film.height)} mm` +
    ` (diagonal ${s.film.diagonal.toFixed(1)} mm, angle of view ${s.film.coverage.toFixed(1)}° across it)</p>` +
    `<table style="border-spacing: 6px 1px"><tr><th>surface</th><th>radius</th><th>thickness</th><th>glass after</th><th>semi-diameter</th></tr>` +
    rows.join("") + `</table></div>`;
}
