const shown = (n) => String(Number(n.toFixed(3)));

export function layout(snapshot, ui) {
  const { label, result, memory, fed } = snapshot.state;
  const line = (name, value) => ui.row({ gap: 8, height: "fit" }, ui.text(name, { color: "dim", width: "fill" }), ui.text(shown(value)));
  return ui.col(
    { gap: 6, pad: 8 },
    line(label, result),
    ...fed.map((x) => line(x.name, x.value)),
    ...Object.entries(memory).map(([name, value]) => line(name, value)),
  );
}

export const previews = {
  fed: { size: [260, 120], snapshot: { state: { label: "difference", result: -12.5, memory: {}, fed: [{ name: "first", value: 50.25 }, { name: "second", value: 62.75 }] } } },
  remembered: { size: [260, 80], snapshot: { state: { label: "level", result: 4, memory: { level: 4 }, fed: [] } } },
};
