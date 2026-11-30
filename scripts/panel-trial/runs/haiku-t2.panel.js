function clamp(n) {
  return n < 0 ? 0 : n > 100 ? 100 : n;
}

function channelRow(c, ui) {
  const lower = clamp(c.level - 5);
  const raise = clamp(c.level + 5);
  return ui.row(
    { key: c.id, gap: 4, alignItems: "center", pad: [2, 0], fill: c.muted ? "warn" : undefined },
    ui.text(c.label, { width: "fill", wrap: true, bold: c.muted }),
    ui.text(String(c.level), {}),
    ui.button("-5", { send: { control: "channel", value: { id: c.id, level: lower, muted: c.muted } } }),
    ui.button("+5", { send: { control: "channel", value: { id: c.id, level: raise, muted: c.muted } } }),
    ui.button(c.muted ? "Unmute" : "Mute", { send: { control: "channel", value: { id: c.id, level: c.level, muted: !c.muted } } })
  );
}

function masterRow(master, ui) {
  return ui.row(
    { gap: 4, alignItems: "center", pad: [2, 0] },
    ui.text("Master", { width: "fill" }),
    ui.text(String(master), {}),
    ui.button("-5", { send: { param: "master", value: clamp(master - 5) } }),
    ui.button("+5", { send: { param: "master", value: clamp(master + 5) } })
  );
}

export function layout(snapshot, ui) {
  const rows = snapshot.channels.map((c) => channelRow(c, ui));
  return ui.col(
    { pad: 8, height: "fill" },
    ui.tabs(
      { labels: ["Channels", "Master"], height: "fill" },
      ui.col({ gap: 4, height: "fill", scroll: true }, ...rows),
      masterRow(snapshot.master, ui)
    )
  );
}

function channels(n, muted) {
  const out = [];
  for (let i = 0; i < n; i++) {
    out.push({ id: "ch" + i, label: "Channel " + (i + 1), level: (i * 17) % 101, muted: muted });
  }
  return out;
}

export const previews = {
  one: {
    size: [360, 240],
    snapshot: { channels: [{ id: "kick", label: "Kick", level: 70, muted: false }], master: 80 },
  },
  twelve: {
    size: [360, 240],
    snapshot: { channels: channels(12, false), master: 50 },
  },
  allMuted: {
    size: [360, 240],
    snapshot: { channels: channels(4, true), master: 0 },
  },
  longLabels: {
    size: [360, 240],
    snapshot: {
      channels: [
        { id: "a", label: "Lead vocal, room mic, left-hand double-tracked take 3", level: 100, muted: false },
        { id: "b", label: "Synth pad with a very long descriptive name for the bus", level: 0, muted: true },
      ],
      master: 100,
    },
  },
};
