export function layout(snapshot, ui) {
  const s = snapshot.state;
  const kind = (k) => ui.button(k, { send: { control: "shape", value: { value: k } }, tone: s.nextKind === k ? "accent" : undefined, key: k });
  const slider = (label, param) => ui.row({ gap: 6, alignItems: "center" },
    ui.text(label + " " + snapshot.params[param], { width: 110 }),
    ui.slider({ ...snapshot.ranges[param], value: snapshot.params[param], send: { param }, width: "fill" }));
  return ui.col({ gap: 6, pad: 8, scroll: true, height: "fill" },
    ui.row({ gap: 6 }, kind("circle"), kind("square"), kind("triangle")),
    ui.row({ gap: 6, alignItems: "center" },
      ui.text("new note " + s.nextPitch, { width: 110 }),
      ui.slider({ min: 36, max: 96, step: 1, value: s.nextPitch, send: { control: "pitch", field: "value", value: {} }, width: "fill" })),
    slider("gravity", "gravity"),
    slider("bounce", "bounce"),
    ui.row({ gap: 6 },
      ui.button("Kick", { send: { control: "kick", value: { kick: true } } }),
      ui.button("Reset shapes", { send: { control: "clear", value: { clear: true } } })));
}
