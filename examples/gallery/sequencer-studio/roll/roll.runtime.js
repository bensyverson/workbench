import { defineRuntime } from "kit/define";
import { roll } from "./roll.grammar.js";

const MAX_NOTES = 600;
const KEEP = 20;     // seconds, the widest the view can be
const STEPS = { chromatic: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], major: [0, 2, 4, 5, 7, 9, 11], minor: [0, 2, 3, 5, 7, 8, 10], pentatonic: [0, 2, 4, 7, 9] };

function snap(pitch, scale) {
  let p = Math.round(pitch);
  while (!STEPS[scale].includes(((p % 12) + 12) % 12)) p -= 1;
  return p;
}

// A pitch outside the roll moves by octaves, so it keeps its note name.
function fold(pitch, low, high) {
  let p = pitch;
  while (p < low) p += 12;
  while (p > high) p -= 12;
  return p;
}

const tracksOf = (record, old) => Object.entries(record.track ?? {}).map(([name, d]) => {
  const was = old.find((t) => t.name === name);
  return { name, label: d.label, hue: d.hue, heard: was?.heard ?? 0, muted: was?.muted ?? false, last: was?.last ?? 0, lastAt: was?.lastAt ?? -10 };
});

export const rollRuntime = defineRuntime(roll, {
  clock: () => ({ frame: true }),
  init: (record) => ({ now: 0, frozen: null, scale: "pentatonic", low: record.range.low, high: record.range.high, notes: [], tracks: tracksOf(record, []), total: 0 }),
  step(state, { T, record, inputs }) {
    const { low, high } = record.range;
    let { scale, frozen, total } = state;
    for (const r of inputs.scale) scale = r.value;
    for (const r of inputs.freeze) frozen = r.value ? (frozen ?? T) : null;
    const tracks = tracksOf(record, state.tracks);
    for (const r of inputs.mute) {
      const t = tracks.find((x) => x.name === r.track);
      if (t) t.muted = !t.muted;
    }
    let notes = state.notes.filter((n) => n.T >= (frozen ?? T) - KEEP);
    if (inputs.wipe.some((r) => r.wipe)) {
      notes = [];
      total = 0;
      for (const t of tracks) t.heard = 0;
    }
    // While frozen, nothing new is taken: what is looked at stays put.
    if (frozen == null) {
      tracks.forEach((t, index) => {
        for (const r of inputs.hit[t.name] ?? []) {
          if (t.muted) continue;
          const pitch = fold(snap(r.pitch, scale), low, high);
          notes.push({ T: r.$T, pitch, level: r.level, kind: r.kind, track: index });
          t.heard += 1;
          t.last = pitch;
          t.lastAt = r.$T;
          total += 1;
        }
      });
    }
    return { now: T, frozen, scale, low, high, notes: notes.slice(-MAX_NOTES), tracks, total };
  },
  events: { in: { hit: 600, scale: 16, freeze: 16, wipe: 16, mute: 16 }, out: {} },
});
