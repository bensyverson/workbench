// The board: the title, the finds so far, the points, what is left, a bar toward all finds (found and left), one line
// per find with a button that drops it, and the points in total. Pure: every number is the state's.
export function layout(snapshot, ui) {
  const s = snapshot.state;
  const total = s.found + s.left;
  const finds = Array.from({ length: total }, (_, i) => i + 1);
  return ui.col({ pad: 6, gap: 4, height: "fill", background: "paper" },
    ui.text(s.title, { bold: true }),
    ui.text(s.found + " found, " + s.left + " left"),
    ui.meter({ min: 0, max: Math.max(total, 1), value: s.found, tone: "good" }),
    ui.col({ scroll: true, height: "fill", gap: 2 },
      ...finds.map((n) => ui.row({ key: n, gap: 6 }, ui.text("find " + n), ui.button("drop", { send: { control: "drop", value: { value: n } } })))),
    ui.text(s.points + " points in total so far"),
  );
}
export const previews = {
  busy: { size: [200, 120], snapshot: { state: { title: "North ridge survey", found: 12, points: 31, left: 2 } } },
};
