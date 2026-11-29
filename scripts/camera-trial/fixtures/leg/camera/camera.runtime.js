import { defineRuntime } from "kit/define";
import { camera } from "./camera.grammar.js";
import { expose } from "./expose.js";

const blank = (record) => {
  const { cols, rows } = record.film[2];
  return { cols, rows, sent: 0, reached: 0, surfaces: 0, seen: 0, film: new Array(cols * rows).fill(0) };
};

// A tick clock, not a demand one: beside a lens that steps on demand, a demand camera would not step until a person's
// first input (kit/run: a run of demand parts has no instant of its own), and the film would start blank. The film is
// exposed again only when the lens on the wire is a new one (its snapshot's revision; init's state has seen none).
export const cameraRuntime = defineRuntime(camera, {
  clock: () => ({ tick: 1 / 10 }),
  init: (record) => blank(record),
  step: (state, { record, inputs }) => (inputs.$rev.lens === state.seen ? state
    : { ...blank(record), ...expose(record, inputs.lens), seen: inputs.$rev.lens }),
  events: {},
});
