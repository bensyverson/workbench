import { defineDialect, exact, list, struct } from "kit/define";

// Pins on a board (a render-view fixture, not a founding example): each pin has a position in board units; the part
// keeps a title, a gain, a switch and a mode, each sent by a Control. Its views are render functions (pins.ui.js).

export const pinsDialect = defineDialect({
  name: "pins",
  numberType: "f64",
  text: (s) => [`${s.title || "untitled"}: gain ${s.gain}, ${s.on ? "on" : "off"}, ${s.mode}`, ...s.pins.map((p, i) => `pin ${i} at (${p.x}, ${p.y})`)].join("\n"),
  spaces: {},
  objects: { Params: { label: "the params ($)", members: {} } },
  globals: { $: "Params" },
  targets: { js: { accepts: "*", compare: exact() } },
  slots: {},
  params: { object: "Params", name: "$" },
  environment(program) {
    const params = {};
    for (const n of Object.keys(program.params ?? {})) params[n] = "f64";
    return { objects: { Params: { members: params } } };
  },
  state: {
    title: "str", gain: "f64", on: "bool", mode: "str",
    pins: list(struct({ x: "f64", y: "f64", at: "str" }), 8),
  },
  frames: { u: { dims: 2, note: "board units", extent: () => ({ min: [0, 0], max: [200, 100] }) } },
  ports: {
    in: {
      title: { seam: "Event<{ value: str }>", note: "the board's title" },
      gain: { seam: "Event<{ value: f64 }>", note: "the gain, 0 to 1" },
      on: { seam: "Event<{ value: bool }>", note: "the switch" },
      mode: { seam: "Event<{ value: 'soft' | 'hard' }>", note: "the mode" },
    },
    out: { gain: { seam: "f64", from: "gain", note: "the gain in force" } },
  },
});
