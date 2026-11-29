import { defineGrammar, name, ref, data, program, handle, recordOf } from "kit/define";
import { orbitsDialect } from "./lang.dialect.js";

// The fields an Event input takes, read from its seam text, e.g. "Event<{ pitch: f64, velocity: f64 }>".
const fieldsOf = (seam) => {
  const body = seam.slice(seam.indexOf("{") + 1, seam.lastIndexOf("}"));
  return body.split(",").map((f) => f.split(":")[0].trim()).filter((f) => f !== "");
};

export const orbits = defineGrammar(orbitsDialect, {
  root: "orbits",
  constructs: {
    orbits: {
      opens: [name()],
      slots: {
        instrument: { kind: "decl", args: [program("instrument")] },

        orbit: {
          kind: "decl",
          args: [name("orbit"), data({ radius: "number", period: "number" })],
          check(call, ctx) {
            const o = call.args[1];
            if (!(o.period > 0)) {
              ctx.error("O001", `the period is ${o.period}, and a period must be above 0 beats`, {
                arg: 1,
                tip: "write a period above 0 in beats, e.g. period: 4",
              });
            }
          },
        },

        marker: {
          kind: "decl",
          args: [data({
            orbit: ref("orbit"),
            angle: data("number", { min: 0, below: 360 }),
            plays: handle("in", { of: "instrument", kind: "event" }),
            sends: recordOf("number"),
          })],
          check(call, ctx) {
            const m = call.args[0];
            const input = ctx.programs[m.plays.part][m.plays.side][m.plays.name];
            const takes = fieldsOf(input.seam);
            const extra = Object.keys(m.sends).filter((k) => !takes.includes(k));
            if (extra.length > 0) {
              ctx.error("O002", `"${m.plays.name}" does not take ${extra.map((k) => `"${k}"`).join(", ")}`, {
                arg: 0,
                tip: `write in sends only the fields it takes: ${takes.join(", ")}`,
              });
            }
          },
        },
      },

      // Runs at .check()/.build(): every orbit must have a marker on it.
      check(record, ctx) {
        const played = new Set((record.marker ?? []).map((m) => m.orbit));
        for (const o of Object.keys(record.orbit ?? {})) {
          if (!played.has(o)) {
            ctx.error("O003", `orbit "${o}" has no marker`, {
              at: { slot: "orbit", name: o },
              tip: `add a marker on it: .marker({ orbit: "${o}", angle: 0, plays: <instrument>.in.note, sends: { pitch: 60, velocity: 0.8 } })`,
            });
          }
        }
      },
    },
  },
});
