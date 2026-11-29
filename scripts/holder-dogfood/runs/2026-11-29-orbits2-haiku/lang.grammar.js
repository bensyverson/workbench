import { defineGrammar, name, ref, data, handle, program, oneOf, recordOf } from "kit/define";
import { orbitsDialect } from "./lang.dialect.js";

// A value a marker may give an instrument field: a number, string or boolean.
const fitsType = (v, type) => {
  if (type.includes("'")) {
    // an enum, written as 'a' | 'b' | 'c'
    return typeof v === "string" && type.split("|").map((s) => s.trim().slice(1, -1)).includes(v);
  }
  if (type === "f64") return typeof v === "number";
  if (type === "str") return typeof v === "string";
  if (type === "bool") return typeof v === "boolean";
  return true; // a type this check does not read: the kit's own checks stand
};

export const orbits = defineGrammar(orbitsDialect, {
  root: "orbits",
  shapes: {
    plainValue: oneOf("number", "string", "boolean"),
  },
  constructs: {
    orbits: {
      opens: [name()],
      slots: {
        // .instrument(<program>): a Program of another language that the orbits Program plays
        instrument: { kind: "decl", args: [program("instrument")], required: true },

        // .orbit("<name>", { radius, period }): period in beats, above zero
        orbit: {
          kind: "decl",
          args: [name("orbit"), data({
            radius: data("number", { above: 0 }),
            period: data("number", { above: 0 }),
          })],
        },

        // .marker("<name>", "<orbit>", <angle>, <instrument>.in.<input>, { <values> })
        // angle in degrees, 0 at the top, below 360
        marker: {
          kind: "decl",
          args: [
            name("marker"),
            ref("orbit"),
            data("number", { min: 0, below: 360 }),
            handle("in", { of: "instrument" }),
            data(recordOf("plainValue")),
          ],
        },
      },

      check(record, ctx) {
        const markers = Object.entries(record.marker ?? {});

        // every orbit needs at least one marker
        for (const orbitName of Object.keys(record.orbit ?? {})) {
          if (!markers.some(([, args]) => args[0] === orbitName)) {
            ctx.error("O004", `orbit '${orbitName}' has no marker, so nothing ever plays on it`, {
              at: { slot: "orbit", name: orbitName },
              tip: `write a marker on it: .marker("<name>", "${orbitName}", <angle>, <instrument>.in.<input>, { <values> })`,
            });
          }
        }

        // each marker's values must fit the input it plays
        for (const [mName, args] of markers) {
          const h = args[2];
          const values = args[3];
          const at = { slot: "marker", name: mName };
          const port = ctx.programs[h.part].in[h.name];
          const where = `marker '${mName}' plays '${h.name}' on '${h.part}'`;

          if (port.kind === "value") {
            const keys = Object.keys(values);
            if (keys.length !== 1 || keys[0] !== "value" || typeof values.value !== "number") {
              ctx.error("O005", `${where}, a value input, which takes one number under 'value'`, {
                at,
                tip: "write { value: <number> }",
              });
            }
            continue;
          }

          const fields = port.fields;
          for (const key of Object.keys(values)) {
            if (!Object.hasOwn(fields, key)) {
              ctx.error("O001", `${where}: it takes no field '${key}'`, {
                at,
                tip: `write only the fields it takes: ${Object.keys(fields).join(", ")}`,
              });
            } else if (!fitsType(values[key], fields[key].type)) {
              ctx.error("O003", `${where}: field '${key}' is ${fields[key].type}, and ${JSON.stringify(values[key])} is not`, {
                at,
                tip: `write a value of type ${fields[key].type} for '${key}'`,
              });
            }
          }
          for (const [field, spec] of Object.entries(fields)) {
            if (spec.default === undefined && !Object.hasOwn(values, field)) {
              ctx.error("O002", `${where}: it needs '${field}' and none was given`, {
                at,
                tip: `write { ${field}: <${spec.type}> }`,
              });
            }
          }
        }
      },
    },
  },
});
