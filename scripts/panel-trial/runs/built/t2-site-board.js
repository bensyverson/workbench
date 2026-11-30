// The board: how many samples are taken and left, the probe's reach as a slider, and a line per sample. Pure: the counts,
// the picked sample and the reach are the state's and the params'. A press on a line sends the pick Control, which only
// this board shows, so the highlight stays off the ground.

// The reach's range as the workbench declares it (workbench.js, `.param("reach", …)`): a panel cannot read it.
const REACH_MIN = 2;
const REACH_MAX = 20;

const lineText = (x, i) => `${i} (${x.x}, ${x.y}) worth ${x.worth} ${x.taken ? "taken" : "not taken"}`;

export function layout(snapshot, ui) {
  const { state, params } = snapshot;
  const total = state.samples.length;
  const taken = total - state.left;
  const lines = state.samples.map((x, i) => {
    const picked = state.picked === i;
    return ui.button(lineText(x, i), {
      key: `s${i}`,
      width: "fill",
      ...(picked ? { tone: "accent" } : {}),
      send: { control: "pick", value: { value: picked ? -1 : i } },
    });
  });
  return ui.col({ gap: 6, pad: 8, height: "fill" },
    ui.piece.heading("Survey", { note: `${taken} taken, ${state.left} left` }),
    ui.row({ gap: 8 },
      ui.text(`Reach ${params.reach} m`),
      ui.slider({ min: REACH_MIN, max: REACH_MAX, value: params.reach, step: 1, send: { param: "reach" } })),
    total === 0
      ? ui.piece.empty("No samples on the ground")
      : ui.col({ gap: 2, height: "fill", scroll: true }, ...lines));
}

const SAMPLES = [
  { x: 40, y: 50, worth: 2, taken: false },
  { x: 70, y: 20, worth: 5, taken: false },
  { x: 120, y: 30, worth: 8, taken: false },
  { x: 100, y: 80, worth: 3, taken: false },
  { x: 145, y: 70, worth: 13, taken: false },
];
const ground = (samples, picked, left) => ({ width: 160, height: 100, left, samples, picked });
const snapshot = (state, reach = 6) => ({
  T: 0,
  state,
  params: { reach },
  outputs: {},
  reads: {},
  grips: [],
  frame: null,
  status: { paused: false, live: true },
});
const taken = (samples, count) => samples.map((x, i) => ({ ...x, taken: i < count }));
const many = Array.from({ length: 24 }, (_, i) => ({ x: 5 + ((i * 37) % 150), y: 5 + ((i * 23) % 90), worth: 1 + (i % 9), taken: i < 7 }));

const SIZE = [260, 200];
export const previews = {
  start: { size: SIZE, snapshot: snapshot(ground(SAMPLES, -1, 5)) },
  partway: { size: SIZE, snapshot: snapshot(ground(taken(SAMPLES, 2), 2, 3)) },
  picked: { size: SIZE, snapshot: snapshot(ground(taken(SAMPLES, 2), 4, 3), 12) },
  done: { size: SIZE, snapshot: snapshot(ground(taken(SAMPLES, 5), -1, 0)) },
  empty: { size: SIZE, snapshot: snapshot(ground([], -1, 0)) },
  many: { size: SIZE, snapshot: snapshot(ground(many, -1, 17)) },
};
