import { esc, num } from "./plot.js";

const CELL = 'style="padding:2px 6px;border-bottom:1px solid #e4e4e4;text-align:right"';
const HEAD = 'style="padding:3px 6px;border-bottom:2px solid #888;text-align:right;font-weight:bold"';
// One click to the nearest glass on the glass map in a direction: a step in index or in Abbe number.
function glassSteps(s) {
  const step = (label, code, tip) => (code === "" ? "" : `<button wb-edit="${esc(s.tg)}" wb-value='"${code}"' title="${esc(tip)}" style="font:inherit;margin-left:3px">${esc(label)}</button>`);
  return step("n-", s.ndDown, "next lower index") + step("n+", s.ndUp, "next higher index") + step("V-", s.vdDown, "next lower Abbe number: more dispersion") + step("V+", s.vdUp, "next higher Abbe number: less dispersion");
}

const glassText = (s, catalog) => {
  if (s.glass === "air") return "air";
  const g = catalog.find((x) => x.code === s.glass);
  return g === undefined ? `${s.glass} (not in the catalog)` : `${g.code} ${g.name} (nd ${num(g.nd, 4)}, vd ${num(g.vd, 1)})`;
};

// A click on a row selects it, and the selected row shows the glass-step buttons. The table has no number inputs: the host
// judges every value a bound input can send by rebuilding the Program; three inputs added about 7 s to a 4 s `wb run` (measured 2026-12-02).
function rows(st) {
  let out = "";
  st.surfaces.forEach((s, i) => {
    const on = i + 1 === st.row;
    const gap = st.gaps[i];
    const radius = s.stop ? "flat" : num(s.r, 3);
    const t = gap === undefined ? `BFL ${num(st.bfl, 2)}` : num(gap.t, 3);
    const semi = num(s.semi, 2);
    const shade = on ? "background:#eaf2fb;" : "cursor:pointer;";
    out += `<tr wb-control="row" wb-value='{"value": ${i + 1}}' style="${shade}"><td ${CELL}>${i + 1}${s.stop ? " STOP" : ""}</td><td ${CELL}>${radius}</td><td ${CELL}>${t}</td>`;
    out += `<td style="padding:2px 6px;border-bottom:1px solid #e4e4e4;text-align:left">${esc(glassText(s, st.catalog))}${on && gap !== undefined && s.glass !== "air" ? glassSteps(s) : ""}</td>`;
    out += `<td ${CELL}>${semi}</td></tr>`;
  });
  return out;
}

function stat(label, value) {
  return `<div style="min-width:92px"><div style="font-size:11px;color:#666">${esc(label)}</div><div style="font-size:15px;font-weight:bold">${esc(value)}</div></div>`;
}

function readouts(st) {
  const edge = st.fields.length > 0 ? st.fields[st.fields.length - 1] : undefined;
  const items = [
    stat("focal length", `${num(st.efl, 2)} mm`),
    stat("back focus", `${num(st.bfl, 2)} mm`),
    stat("total track", `${num(st.ttl, 1)} mm`),
    stat("entrance pupil", `${num(st.epd, 2)} mm`),
    stat(st.mag === 0 ? "f-number" : "effective f-number", `f/${num(st.fnum, 2)}`),
    stat("field (diag, wide, high)", `${num(st.fovD, 1)}, ${num(st.fovH, 1)}, ${num(st.fovV, 1)} deg`),
    stat("magnification", st.mag === 0 ? "infinity focus" : `${num(st.mag, 3)}x`),
    stat("light lost at the corner", edge === undefined ? "n/a" : `${num((1 - edge.vign) * 100, 0)}%`),
    stat("axial color, F to C", `${num(st.chroma, 3)} mm`),
    stat("elements", String(st.surfaces.filter((s) => s.glass !== "air").length)),
  ];
  return `<div style="display:flex;flex-wrap:wrap;gap:10px 18px;margin:6px 0 10px">${items.join("")}</div>`;
}

export function render(snapshot) {
  const st = snapshot.state;
  const problems = [...(st.error !== "" ? [st.error] : []), ...st.warnings.filter((w) => w !== st.error)];
  const list = problems.length === 0 ? "" : `<ul style="color:#b03a2e;margin:8px 0;padding-left:18px">${problems.map((p) => `<li>${esc(p)}</li>`).join("")}</ul>`;
  const table = `<table style="border-collapse:collapse;font-size:13px"><thead><tr><th ${HEAD}>surface</th><th ${HEAD}>radius (mm, 0 flat)</th><th ${HEAD}>thickness to next (mm)</th><th style="padding:3px 6px;border-bottom:2px solid #888;text-align:left;font-weight:bold">glass after the surface</th><th ${HEAD}>semi-diameter (mm)</th></tr></thead><tbody>${rows(st)}</tbody></table>`;
  const help = "Click a row, then step its glass with the n and V buttons. Type exact numbers in the Program's text. Every edit writes into the Program's text. The Cross-section has handles too: a circle moves a radius, a diamond a semi-diameter, a square a thickness.";
  return `<div style="padding:10px 14px;font-family:sans-serif;color:#222"><div style="font-size:15px;font-weight:bold">${esc(st.name)}</div>${readouts(st)}${table}${list}<div style="margin-top:8px;font-size:12px;color:#666">${esc(help)}</div></div>`;
}
