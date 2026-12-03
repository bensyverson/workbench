import { defineDialect, vector, list, struct, opt, enumOf } from "kit/define";

const KINDS = ["circle", "square", "triangle"];

export const bounceDialect = defineDialect({
  name: "bounce",
  numberType: "f64",
  types: { vec: vector(2, "f64") },
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  params: { object: "Params", name: "$" },
  environment(program) {
    const members = {};
    for (const n of Object.keys(program.params ?? {})) members[n] = "f64";
    return { objects: { Params: { members } } };
  },
  frames: {
    box: { dims: 2, note: "the room, 100 by 100, origin at the top left, y downward", extent: () => ({ min: [0, 0], max: [100, 100] }) },
  },
  state: {
    balls: list(struct({ id: "f64", key: "str", kind: enumOf(KINDS), pos: "vec", vel: "vec", r: "f64", pitch: "f64", flash: "f64", cool: "f64" })),
    pegs: list(struct({ name: "str", x: "f64", y: "f64", r: "f64", pitch: "f64", flash: "f64", address: "str" })),
    gone: list("str"),
    aim: opt(struct({ a: "vec", b: "vec" })),
    nextKind: enumOf(KINDS),
    nextPitch: "f64",
    nextId: "f64",
    hits: "f64",
  },
  text(s) {
    const balls = s.balls.map((b) => `${b.kind} #${b.id} note ${b.pitch} at ${b.pos[0].toFixed(0)},${b.pos[1].toFixed(0)}`);
    const pegs = s.pegs.map((p) => `peg ${p.name} note ${p.pitch} at ${p.x},${p.y}`);
    return [`collisions: ${s.hits}`, `next shape: ${s.nextKind} note ${s.nextPitch}`, ...balls, ...pegs].join("\n");
  },
  ports: {
    out: {
      note: { seam: "Event<{ pitch: f64, level: f64, kind: 'circle' | 'square' | 'triangle' }>", note: "one collision: the MIDI note of what was struck, how hard (0 to 1) and the shape that struck" },
      count: { seam: "f64", from: (s) => s.balls.length, note: "how many shapes are in the room" },
    },
    in: {
      fling: { seam: "Event<{ to: point2@box, phase: 'preview' | 'commit' | 'cancel' | 'outside' = 'commit' }>", note: "a drag across the room: it launches a new shape from where the drag began" },
      pop: { seam: "Event<{ id: f64 }>", note: "removes the shape with this id" },
      kick: { seam: "Event<{ kick: bool }>", note: "a true record shoves every shape" },
      clear: { seam: "Event<{ clear: bool }>", note: "a true record removes the shapes a person launched and brings back the declared ones" },
      shape: { seam: "Event<{ value: 'circle' | 'square' | 'triangle' }>", note: "the kind of the next launched shape" },
      pitch: { seam: "Event<{ value: f64 }>", note: "the MIDI note of the next launched shape" },
    },
  },
});
