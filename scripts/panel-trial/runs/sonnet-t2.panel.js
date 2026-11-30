const STEP = 5;
const lower = (level) => Math.max(0, level - STEP);
const raise = (level) => Math.min(100, level + STEP);

function channelRow(ui, { id, label, level, muted }) {
  const send = (change) => ({ control: "channel", value: { id, level, muted, ...change } });
  return ui.row(
    { key: id, gap: 4, pad: [2, 4], alignItems: "center", line: "bottom", fill: muted ? "fill" : undefined },
    ui.text(label, { width: "fill", wrap: true, color: muted ? "dim" : "ink" }),
    muted ? ui.text("MUTED", { color: "warn", bold: true }) : null,
    ui.text(String(level), { width: 24, align: "end", color: muted ? "dim" : "ink" }),
    ui.button("-5", { send: send({ level: lower(level) }) }),
    ui.button("+5", { send: send({ level: raise(level) }) }),
    ui.button(muted ? "Unmute" : "Mute", {
      width: 60,
      send: send({ muted: !muted }),
      tone: muted ? "warn" : undefined,
    }),
  );
}

function masterPane(ui, master) {
  const set = (value) => ({ param: "master", value });
  return ui.row(
    { gap: 8, pad: 8, justifyContent: "center", alignItems: "center" },
    ui.text("Master"),
    ui.text(String(master), { width: 24, align: "end", bold: true }),
    ui.button("-5", { send: set(lower(master)) }),
    ui.button("+5", { send: set(raise(master)) }),
  );
}

export function layout(snapshot, ui) {
  return ui.tabs(
    { labels: ["Channels", "Master"], height: "fill" },
    ui.col({ height: "fill", scroll: true }, ...snapshot.channels.map((c) => channelRow(ui, c))),
    masterPane(ui, snapshot.master),
  );
}

const channel = (id, label, level, muted = false) => ({ id, label, level, muted });
const twelve = Array.from({ length: 12 }, (_, i) =>
  channel(i + 1, `Channel ${i + 1}`, [0, 100, 55, 70][i % 4], i % 5 === 2),
);
const size = [360, 240];

export const previews = {
  one: { size, snapshot: { channels: [channel(1, "Vocals", 70)], master: 80 } },
  twelve: { size, snapshot: { channels: twelve, master: 100 } },
  allMuted: {
    size,
    snapshot: { channels: twelve.slice(0, 4).map((c) => ({ ...c, muted: true })), master: 0 },
  },
  longLabels: {
    size,
    snapshot: {
      channels: [
        channel(1, "Lead vocal microphone, stage left, with the long cable and spare windscreen", 100),
        channel(2, "Overheadcondenserpairforthedrumkitwithoutanyspacesinthenameatall", 0, true),
      ],
      master: 50,
    },
  },
};
