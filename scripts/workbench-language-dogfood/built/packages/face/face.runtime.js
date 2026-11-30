import { defineRuntime } from "kit/define";
import { face } from "./face.grammar.js";

// Each family has its own proportions: here they follow the length of its name and the cuts it has.
const measure = (record) => {
  const wide = record.family.length % 5;
  const cuts = (record.cut ?? []).length;
  return { unitsPerEm: 1000, ascent: 740 + wide * 12, descent: 210 + cuts * 5, xHeight: 460 + wide * 18 };
};
const stateOf = (record) => ({ family: record.family, measures: measure(record) });

export const faceRuntime = defineRuntime(face, {
  clock: () => ({ demand: true }),
  init: stateOf,
  step: (s, { record }) => stateOf(record),
});
