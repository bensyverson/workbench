import { defineDialect, list, struct, opt, enumOf } from "kit/define";

const KINDS = ["circle", "square", "triangle"];
const NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

export const rollDialect = defineDialect({
  name: "roll",
  numberType: "f64",
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  params: { object: "Params", name: "$" },
  environment(program) {
    const members = {};
    for (const n of Object.keys(program.params ?? {})) members[n] = "f64";
    return { objects: { Params: { members } } };
  },
  state: {
    now: "f64",
    frozen: opt("f64"),
    scale: enumOf(["chromatic", "major", "minor", "pentatonic"]),
    low: "f64",
    high: "f64",
    notes: list(struct({ T: "f64", pitch: "f64", level: "f64", kind: enumOf(KINDS), track: "f64" })),
    tracks: list(struct({ name: "str", label: "str", hue: "f64", heard: "f64", muted: "bool", last: "f64", lastAt: "f64" })),
    total: "f64",
  },
  text(s) {
    const rows = s.tracks.map((t) => `${t.label}${t.muted ? " (muted)" : ""}: ${t.heard} notes, last ${t.heard ? NAMES[t.last % 12] + (Math.floor(t.last / 12) - 1) : "none"}`);
    return [`scale ${s.scale}${s.frozen != null ? ", frozen" : ""}; ${s.notes.length} notes in view`, ...rows].join("\n");
  },
  ports: {
    out: {
      total: { seam: "f64", from: "total", note: "how many notes have been accepted" },
    },
    in: {
      hit: { each: "track", seam: "Event<{ pitch: f64, level: f64, kind: 'circle' | 'square' | 'triangle' = 'circle' }>", note: "one note on this track: MIDI pitch, loudness 0 to 1, and a mark shape" },
      scale: { seam: "Event<{ value: 'chromatic' | 'major' | 'minor' | 'pentatonic' }>", note: "the scale (root C) that arriving notes snap to" },
      freeze: { seam: "Event<{ value: bool }>", note: "holds the roll still" },
      wipe: { seam: "Event<{ wipe: bool }>", note: "a true record empties the roll" },
      mute: { seam: "Event<{ track: str }>", note: "mutes or unmutes the named track" },
    },
  },
});
