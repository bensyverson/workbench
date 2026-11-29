import { defineRuntime } from "kit/define";
import { camera } from "./camera.grammar.js";
import { expose } from "./optics.js";

// The scene is the Program's; the lens is the wire's. The camera steps on the display's frames, so a lens that
// arrives on the wire is traced at the next frame even when nothing else is running; a step whose lens is the
// one already in the state returns that state unchanged, so an idle frame costs one comparison.
function render(record, lens) {
  const film = record.film;
  const sources = [
    ...(record.light ?? []).map((s) => ({ kind: "light", ...s })),
    ...(record.disc ?? []).map((s) => ({ kind: "disc", ...s })),
  ];
  const out = expose(lens, film, sources);
  return {
    cols: film.cols,
    rows: film.rows,
    width: film.width,
    height: film.height,
    light: out.light,
    red: out.red,
    green: out.green,
    blue: out.blue,
    total: out.total,
    landed: out.landed,
    lens: JSON.stringify(lens),
    sources: sources.length,
    status: lens.length < 2
      ? "no lens on the wire: the film is dark"
      : `${out.landed} rays reach the film; light ${out.total.toExponential(3)}`,
  };
}

export const cameraRuntime = defineRuntime(camera, {
  clock: () => ({ frame: true }),
  init: (record) => render(record, []),
  step: (state, { record, inputs }) => {
    const lens = inputs.lens ?? [];
    if (JSON.stringify(lens) === state.lens) return state;
    return render(record, lens);
  },
  events: {},
});
