export function layout(snapshot, ui) {
  const s = snapshot.state;
  const frozen = s.frozen != null;
  const scale = (k) => ui.button(k, { key: k, send: { control: "scale", value: { value: k } }, tone: s.scale === k ? "accent" : undefined });
  return ui.col({ gap: 6, pad: 8, scroll: true, height: "fill" },
    ui.row({ gap: 6 }, scale("chromatic"), scale("major"), scale("minor"), scale("pentatonic")),
    ui.row({ gap: 6, alignItems: "center" },
      ui.text("seconds " + snapshot.params.seconds, { width: 100 }),
      ui.slider({ ...snapshot.ranges.seconds, value: snapshot.params.seconds, send: { param: "seconds" }, width: "fill" })),
    ui.row({ gap: 6 },
      ui.button(frozen ? "Resume" : "Freeze", { send: { control: "freeze", value: { value: !frozen } }, tone: frozen ? "warn" : undefined }),
      ui.button("Wipe", { send: { control: "wipe", value: { wipe: true } } })),
    ui.row({ gap: 6 }, ...s.tracks.map((t) => ui.button((t.muted ? "Unmute " : "Mute ") + t.label, { key: t.name, send: { control: "mute", value: { track: t.name } }, tone: t.muted ? "warn" : undefined }))));
}
