import { defineRuntime } from "kit/define";
import { yard } from "./yard.grammar.js";

// The kit restores nothing after a cancel: the first preview of a drag keeps where the truck was.
const move = (s, r) => {
  const truck = s.trucks.find((t) => t.id === r.id);
  if (!truck) return s;
  const put = (x, y) => s.trucks.map((t) => (t.id === r.id ? { ...t, x, y } : t));
  const from = s.carried === r.id ? [s.fromX, s.fromY] : [truck.x, truck.y];
  if (r.phase === "preview") return { trucks: put(r.to[0], r.to[1]), carried: r.id, fromX: from[0], fromY: from[1] };
  if (r.phase === "outside") return { ...s, trucks: put(from[0], from[1]) };
  const at = r.phase === "cancel" ? from : r.to;
  return { trucks: put(at[0], at[1]), carried: -1, fromX: 0, fromY: 0 };
};

export const yardRuntime = defineRuntime(yard, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { move: 32 } },
  init: (record) => ({ trucks: (record.truck ?? []).map((t, i) => ({ id: i + 1, x: t.at[0], y: t.at[1] })), carried: -1, fromX: 0, fromY: 0 }),
  step: (s, { inputs }) => inputs.move.reduce(move, s),
});
