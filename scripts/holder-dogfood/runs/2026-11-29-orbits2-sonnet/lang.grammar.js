import { defineGrammar, name, ref, data, oneOf, recordOf, opt, program, handle, didYouMean } from "kit/define";
import { orbitsDialect } from "./lang.dialect.js";

// The most markers that may play one input: the runtime's per-step max.
export const MARKERS_PER_INPUT = 16;

// Whether a field of this type (spelled as a seam type) takes this written value.
function takes(type, value) {
  if (type.startsWith("'")) return type.split("|").map((t) => t.trim().slice(1, -1)).includes(value);
  if (type === "str") return typeof value === "string";
  if (type === "bool") return typeof value === "boolean";
  if (type.startsWith("f64") || type.startsWith("point1@")) return typeof value === "number";
  if (type.startsWith("vec2") || type.startsWith("point2@")) return Array.isArray(value) && value.length === 2;
  return false;
}

// Something to write for a field, for a message.
function sample(spec) {
  if ("default" in spec) return JSON.stringify(spec.default);
  if (spec.type.startsWith("'")) return JSON.stringify(spec.type.split("|")[0].trim().slice(1, -1));
  if (spec.type === "str") return '"…"';
  if (spec.type === "bool") return "true";
  if (spec.type.startsWith("vec2") || spec.type.startsWith("point2@")) return "[0, 0]";
  return "60";
}

const written = (fields) => `{ ${Object.keys(fields).map((f) => `${f}: ${sample(fields[f])}`).join(", ")} }`;

export const orbits = defineGrammar(orbitsDialect, {
  root: "orbits",
  constructs: {
    orbits: {
      opens: [name()],
      slots: {
        tempo: { kind: "decl", args: [data("number", { min: 20, max: 300 })], once: true, required: true },
        instrument: { kind: "decl", args: [program("instrument")], required: true },
        orbit: {
          kind: "decl",
          args: [name("orbit"), data({
            radius: data("number", { above: 0 }),
            beats: data("number", { min: 0.25 }),
          })],
          required: true,
        },
        // .marker(orbit, degrees, instrument.in.<input>, values)
        marker: {
          kind: "decl",
          args: [
            ref("orbit"),
            data("number", { min: 0, below: 360 }),
            handle("in", { of: "instrument", kind: "event" }),
            opt(data(recordOf(oneOf("number", "string", "boolean", "number[]")))),
          ],
          required: true,
        },
      },
      check(record, ctx) {
        const markers = record.marker ?? [];

        for (const orbit of Object.keys(record.orbit ?? {})) {
          if (!markers.some((m) => m[0] === orbit)) {
            ctx.error("O001", `orbit '${orbit}' has no marker, so it plays nothing.`, {
              at: { slot: "orbit", name: orbit },
              tip: `add .marker("${orbit}", 0, <instrument>.in.<input>, { … }), or delete the orbit`,
            });
          }
        }

        const perInput = {};
        markers.forEach((marker, index) => {
          const [, , target, values = {}] = marker;
          // A handle the kit has already refused is not judged again.
          if (!target || !Object.keys(ctx.programs).includes(target.part)) return;
          const inputs = ctx.programs[target.part].in;
          if (!Object.keys(inputs).includes(target.name) || inputs[target.name].kind !== "event") return;
          const fields = inputs[target.name].fields;
          const where = `${target.part}.in.${target.name}`;
          const at = { slot: "marker", index, arg: 3 };

          const key = `${target.part}.${target.name}`;
          perInput[key] = (perInput[key] ?? 0) + 1;
          if (perInput[key] === MARKERS_PER_INPUT + 1) {
            ctx.error("O002", `more than ${MARKERS_PER_INPUT} markers play ${where}.`, {
              at: { slot: "marker", index },
              tip: "remove a marker, or play some on a second instrument",
            });
          }

          for (const field of Object.keys(values)) {
            if (!Object.keys(fields).includes(field)) {
              ctx.error("O003", `${where} takes no value '${field}'.${didYouMean(field, Object.keys(fields))}`, {
                at, fix: written(fields),
              });
            } else if (!takes(fields[field].type, values[field])) {
              ctx.error("O004", `${where} does not take ${JSON.stringify(values[field])} for '${field}': it takes ${fields[field].type}.`, {
                at, fix: `${field}: ${sample(fields[field])}`,
              });
            }
          }

          for (const field of Object.keys(fields)) {
            if (Object.keys(values).includes(field)) continue;
            // A runtime cannot read another Program's defaults, so every field is written.
            const why = "default" in fields[field]
              ? `${where} would default '${field}' to ${sample(fields[field])}, but orbits sends whole records.`
              : `${where} needs '${field}'.`;
            ctx.error("O005", why, { at: { slot: "marker", index }, tip: `write ${field}: ${sample(fields[field])} in the marker's values` });
          }
        });
      },
    },
  },
});
