const STOPS = [1.4, 2, 2.8, 4, 5.6, 8, 11, 16, 22];
const SENSORS = [["Full frame", 36], ["APS-C", 23.5], ["1 inch", 13.2], ["Phone", 6.4]];

export function layout(snapshot, ui) {
  const s = snapshot.state;
  const d = s.data;
  const adjust = (what, value) => ({ control: "adjust", value: { what, value } });
  const slider = (title, text, pos, what) =>
    ui.col({ gap: 2 },
      ui.row({ gap: 8 }, ui.text(title, { bold: true }), ui.space(), ui.text(text)),
      ui.slider({ min: 0, max: 1, value: pos, send: { control: "adjust", field: "value", value: { what } }, width: "fill" }));
  const chip = (label, on, send) => ui.button(label, { send, key: label, ...(on ? { tone: "accent" } : {}) });
  const rows = (group, items, n) => {
    const out = [];
    for (let i = 0; i < items.length; i += n) out.push(ui.row({ gap: 4, key: group + i }, ...items.slice(i, i + n)));
    return out;
  };
  return ui.col({ gap: 8, pad: 8, scroll: true, height: "fill" },
    ...rows("preset", s.presets.map((p) => chip(p.id, s.preset === p.id, { control: "choose", value: { preset: p.id } })), 3),
    slider("Focus", d.focus.toFixed(2) + " m", s.focusPos, "focusPos"),
    slider("Focal length", d.focal.toFixed(0) + " mm", s.focalPos, "focalPos"),
    ui.text("Aperture  f/" + d.aperture.toFixed(1), { bold: true }),
    ...rows("stop", STOPS.map((n) => chip("f/" + n, Math.abs(d.aperture - n) < 0.05, adjust("aperture", n))), 4),
    ui.text("Sensor  " + d.sensor.toFixed(1) + " mm wide", { bold: true }),
    ...rows("sensor", SENSORS.map(([label, w]) => chip(label, Math.abs(d.sensor - w) < 0.05, adjust("sensor", w))), 2),
    ui.text("Angle of view " + s.angle.toFixed(1) + " deg (across)", { wrap: true }),
    ui.text("Opening " + s.pupil.toFixed(1) + " mm wide", { wrap: true }),
    ui.text("Hyperfocal (print standard) " + s.hyperfocal.toFixed(1) + " m", { wrap: true }),
    ui.text("Keys: A/D focus, Q/E aperture, W/S zoom", { color: "dim", wrap: true }));
}

const data = { focal: 50, aperture: 2, focus: 2.5, sensor: 36 };
export const previews = {
  standard: {
    size: [300, 560],
    snapshot: {
      state: { data, focalPos: 0.42, focusPos: 0.42, preset: "portrait", presets: [{ id: "portrait", ...data }, { id: "wide", ...data }], held: {}, angle: 39.6, pupil: 25, hyperfocal: 41.7 },
    },
  },
};
