export function layout(snapshot, ui) {
  const s = snapshot.state;
  const picked = s.shapes.find((o) => o.id === s.selected);
  const slider = (title, prop, min, max) =>
    ui.col({ gap: 2, key: prop },
      ui.row({ gap: 8 }, ui.text(title), ui.space(), ui.text(picked[prop].toFixed(2) + " m")),
      ui.slider({ min, max, value: picked[prop], width: "fill", send: { control: "edit", field: "value", value: { id: picked.id, prop } } }));
  return ui.col({ gap: 6, pad: 8, scroll: true, height: "fill" },
    ui.text("Sharp from " + s.near.toFixed(2) + " m to " + (s.far < 0 ? "infinity" : s.far.toFixed(2) + " m"), { bold: true, wrap: true }),
    ui.text("The frame is " + s.across.toFixed(2) + " m wide at the focus distance", { wrap: true }),
    ...s.shapes.map((o) => {
      const info = s.info.find((i) => i.id === o.id);
      const blur = info ? info.blur : 0;
      return ui.row({ gap: 6, key: o.id, alignItems: "center" },
        ui.button(o.id, { send: { control: "select", value: { id: o.id } }, width: 78, ...(o.id === s.selected ? { tone: "accent" } : {}) }),
        ui.text(o.z.toFixed(1) + " m, " + (blur <= 1 ? "sharp" : "blur " + blur.toFixed(1)), { width: "fill", maxLines: 1 }),
        ui.button("focus", { send: { control: "ask", value: { id: o.id } } }));
    }),
    picked ? ui.text("Edit " + picked.id, { bold: true }) : null,
    picked ? slider("Distance", "z", 0.4, 7.8) : null,
    picked ? slider("Left / right", "x", -3, 3) : null,
    picked ? slider("Height", "y", 0, 2) : null,
    picked ? slider("Size", "size", 0.02, 1) : null,
    ui.button("Reset scene", { send: { control: "reset", value: { go: true } } }),
    ui.text("Drag shapes on the top view. Tap the picture to focus there.", { color: "dim", wrap: true }));
}

const shape = { id: "ball", kind: "ball", x: 0, y: 1, z: 3, size: 0.5, color: "#ff5533" };
export const previews = {
  one: {
    size: [300, 520],
    snapshot: { state: { shapes: [shape, { ...shape, id: "lamp", z: 9 }], selected: "ball", near: 2.7, far: -1, across: 2.16, lens: { focus: 3 }, info: [{ id: "ball", blur: 0 }, { id: "lamp", blur: 3.2 }] } },
  },
};
