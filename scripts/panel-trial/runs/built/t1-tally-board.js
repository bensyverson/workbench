// The board: the title, the counts, progress toward the points goal (dragged on the slider) and every find still
// listed, newest first. It decides nothing: whether the goal is reached or all is found are reads.

export function layout(snapshot, ui) {
  const { state, params, reads } = snapshot;
  const goal = params.goal;
  const reached = reads.reached === true;
  const done = reads.done === true;
  const stat = (label, value) => ui.col({ width: "fill" }, ui.text(label, { color: "dim" }), ui.text(String(value), { bold: true }));
  return ui.col(
    { height: "fill", pad: 6, gap: 6 },
    ui.piece.heading(state.title, done ? { note: "all found" } : {}),
    ui.row({ gap: 6 }, stat("found", state.found), stat("points", state.points), stat("left", state.left)),
    ui.text(reached ? `goal ${goal} reached` : `goal ${goal} points`, { color: reached ? "good" : "ink" }),
    ui.meter({ min: 0, max: goal, value: Math.max(0, Math.min(state.points, goal)), tone: reached ? "good" : "accent" }),
    ui.slider({ min: state.goalMin, max: state.goalMax, value: goal, step: 1, send: { param: "goal" } }),
    ui.button("Clear list", { disabled: state.finds.length === 0, send: { control: "clear", value: { clear: true } } }),
    ui.piece.table(
      [{ label: "find", width: "fill" }, { label: "points", width: 64, align: "end" }],
      [...state.finds].reverse(),
      (find) => ({ key: String(find.number), cells: [ui.text(`#${find.number}`), ui.text(String(find.points), { width: "fill", align: "end" })] }),
      { empty: state.found === 0 ? "no finds yet" : "list cleared" },
    ),
  );
}

const finds = (count) => Array.from({ length: count }, (_, i) => ({ number: i + 1, points: [2, 5, 8, 3, 13][i % 5] }));
const preview = ({ found, left, listed = found, goal = 20 }) => {
  const all = finds(found);
  const points = all.reduce((sum, f) => sum + f.points, 0);
  return {
    size: [240, 480],
    snapshot: {
      state: { title: "Survey", found, points, left, goalMin: 1, goalMax: 100, finds: all.slice(found - listed) },
      params: { goal },
      reads: { reached: points >= goal, done: found > 0 && left === 0 },
    },
  };
};

export const previews = {
  empty: preview({ found: 0, left: 5 }),
  some: preview({ found: 2, left: 3 }),
  reached: preview({ found: 4, left: 1, goal: 15 }),
  done: preview({ found: 5, left: 0 }),
  cleared: preview({ found: 3, left: 2, listed: 0 }),
  many: preview({ found: 400, left: 100, goal: 100 }),
};
