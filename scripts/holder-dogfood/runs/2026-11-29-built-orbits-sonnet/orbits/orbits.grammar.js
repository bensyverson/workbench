import { defineGrammar, name, ref, data, program, handle, recordOf, oneOf, seamProblem } from "kit/define";
import { orbitsDialect } from "./orbits.dialect.js";

// The shortest period: one runtime step (1/8 s) at 0.5 s a beat.
const MIN_BEATS = 0.25;

const inputOf = (programs, h) => {
  const port = programs[h.part].in[h.name];
  return h.member === undefined ? port : port.members[h.member];
};
const written = (port) =>
  Object.entries(port.fields)
    .map(([field, f]) => `${field}: ${"options" in f ? f.options.map((o) => `"${o}"`).join(" | ") : `<${f.type}>`}${"default" in f ? " (may be left out)" : ""}`)
    .join(", ");

export const orbits = defineGrammar(orbitsDialect, {
  root: "orbits",
  constructs: {
    orbits: {
      opens: [name()],
      slots: {
        instrument: { kind: "decl", args: [program("instrument")], required: true },
        orbit: {
          kind: "decl",
          args: [name("orbit"), data({ radius: "number", beats: "number" })],
          required: true,
          check(call, ctx) {
            const [orbit, { radius, beats }] = call.args;
            if (!(beats >= MIN_BEATS))
              ctx.error("O001", `orbit '${orbit}' has a period of ${beats} beats.`, { tip: `write beats: ${MIN_BEATS} or more, such as beats: 4`, arg: [1, "beats"] });
            if (!(radius > 0))
              ctx.error("O002", `orbit '${orbit}' has a radius of ${radius}.`, { tip: "write a radius above 0, such as radius: 1", arg: [1, "radius"] });
          },
        },
        marker: {
          kind: "decl",
          args: [
            ref("orbit"),
            data({
              at: "number",
              play: handle("in", { of: "instrument", kind: "event" }),
              "values?": recordOf(oneOf("number", "string", "boolean", "number[]")),
            }),
          ],
          check(call, ctx) {
            const [, { at, play, values = {} }] = call.args;
            if (!(at >= 0 && at < 360))
              ctx.error("O003", `a marker's angle is ${at}.`, { tip: "write at: from 0 up to, not including, 360 (degrees)", arg: [1, "at"] });
            const port = inputOf(ctx.programs, play);
            const why = seamProblem(port, values);
            if (why)
              ctx.error("O004", `${play.part}.in.${play.name} does not take these values: ${why}.`, { tip: `write values: { … } with ${written(port)}`, arg: [1, "values"] });
          },
        },
      },
      check(record, ctx) {
        const marked = new Set((record.marker ?? []).map(([orbit]) => orbit));
        for (const orbit of Object.keys(record.orbit ?? {}))
          if (!marked.has(orbit))
            ctx.error("O005", `orbit '${orbit}' has no marker.`, {
              tip: `write .marker("${orbit}", { at: 0, play: <instrument>.in.<input>, values: { … } }), or remove the orbit`,
              at: { slot: "orbit", name: orbit },
            });
      },
    },
  },
});
