import { defineGrammar, name, ref, data, oneOf, recordOf, program, handle, didYouMean } from "kit/define";
import { orbitsDialect } from "./lang.dialect.js";

// What a Program means:
//   An orbit turns clockwise, once every `beats` beats. All orbits start together at beat 0.
//   A marker's `at` is how many degrees it starts short of the top, so it first passes
//   the top at beat (at / 360) * beats, and then every `beats` beats. `at: 0` is beat 0.
//   Each time it passes, it sends `send` to the event input it names.

// The fields of an event input, read from its seam text, "Event<{ <field>: <type> = <value>, … }>".
// Returns [{ field, type, optional }] (optional: it has a default), or null if the text is not that.
function fieldsOf(seam) {
  const open = seam.indexOf("{");
  const close = seam.lastIndexOf("}");
  if (!seam.startsWith("Event<") || open < 0 || close < open) return null;
  const body = seam.slice(open + 1, close);
  const parts = [];
  let depth = 0, quoted = false, start = 0;
  for (let i = 0; i < body.length; i++) {
    const c = body[i];
    if (c === "'") quoted = !quoted;
    else if (quoted) continue;
    else if ("{<[".includes(c)) depth++;
    else if ("}>]".includes(c)) depth--;
    else if (c === "," && depth === 0) { parts.push(body.slice(start, i)); start = i + 1; }
  }
  parts.push(body.slice(start));
  const fields = [];
  for (const part of parts) {
    if (part.trim() === "") continue;
    const m = /^\s*([A-Za-z_$][\w$]*)\s*:\s*([^=]+?)\s*(=[\s\S]*)?$/.exec(part);
    if (m === null) return null;
    fields.push({ field: m[1], type: m[2], optional: m[3] !== undefined });
  }
  return fields;
}

// What to write for a field of a seam type, and whether a value is one.
// A type this does not know is not judged.
function kindOf(type) {
  const vec = /^(?:point|vec)([2-9])(?:@|$)/.exec(type);
  if (vec) {
    const n = Number(vec[1]);
    return { say: `[${Array(n).fill("<number>").join(", ")}]`, fits: (v) => Array.isArray(v) && v.length === n };
  }
  if (/^(f64|point1)(@|$)/.test(type)) return { say: "<number>", fits: (v) => typeof v === "number" };
  if (type === "bool") return { say: "true or false", fits: (v) => typeof v === "boolean" };
  if (type === "str") return { say: "\"<text>\"", fits: (v) => typeof v === "string" };
  if (type.startsWith("'")) {
    const values = [...type.matchAll(/'([^']*)'/g)].map((m) => m[1]);
    return { say: values.map((v) => `"${v}"`).join(" or "), fits: (v) => values.includes(v) };
  }
  return { say: "<value>", fits: () => true };
}

const eventInputs = (part) => Object.keys(part.in).filter((n) => part.in[n].seam.startsWith("Event<"));

export const orbits = defineGrammar(orbitsDialect, {
  root: "orbits",
  constructs: {
    orbits: {
      opens: [name()],
      slots: {
        // .instrument(<a Program of another language>)
        instrument: { kind: "decl", args: [program("instrument")], required: true },

        // .orbit("<name>", { radius: <above 0>, beats: <above 0> })
        orbit: {
          kind: "decl",
          args: [name("orbit"), data({ radius: "number", beats: "number" })],
          required: true,
          check(call, ctx) {
            const [orbit, { radius, beats }] = call.args;
            if (!(beats > 0)) {
              ctx.error("O001", `orbit '${orbit}' has a period of ${beats} beats; a period is how long one turn takes, so it is above 0.`,
                { arg: 1, tip: "write the beats of one turn, such as beats: 4" });
            }
            if (!(radius > 0)) {
              ctx.error("O002", `orbit '${orbit}' has a radius of ${radius}; a radius is above 0.`,
                { arg: 1, tip: "write a size above 0, such as radius: 1" });
            }
          },
        },

        // .marker("<orbit>", <instrument>.in.<event input>, { at: <degrees>, send: { <field>: <value> } })
        marker: {
          kind: "decl",
          args: [
            ref("orbit"),
            handle("in", { of: "instrument", kind: "event" }),
            data({
              at: data("number", { min: 0, below: 360 }),
              send: recordOf(oneOf("number", "boolean", "string", "number[]")),
            }),
          ],
        },
      },

      // The checks that read a held Program are here, not on the slot, so that a marker
      // written above its .instrument(…) call is still judged.
      check(record, ctx) {
        const markers = record.marker ?? [];

        for (const part of Object.keys(record.instrument ?? {})) {
          const held = ctx.programs[part];
          if (held && eventInputs(held).length === 0) {
            ctx.error("O003", `'${part}' (a ${held.dialect} Program) has no event input, so no marker can play it.`,
              { at: { slot: "instrument", name: part }, tip: "hold a Program with an event input, such as tone(\"<name>\")" });
          }
        }

        for (const orbit of Object.keys(record.orbit ?? {})) {
          if (!markers.some(([on]) => on === orbit)) {
            ctx.error("O004", `orbit '${orbit}' has no marker, so it never plays.`,
              { at: { slot: "orbit", name: orbit },
                tip: `add .marker("${orbit}", <instrument>.in.<input>, { at: 0, send: { … } }), or remove the orbit` });
          }
        }

        markers.forEach(([, to, options], index) => {
          const port = ctx.programs[to.part]?.in[to.name];
          if (!port) return;                                  // the kit has refused the handle
          const here = { slot: "marker", index };
          const input = `${to.part}.in.${to.name}`;
          const fields = fieldsOf(port.seam);
          if (fields === null) {
            ctx.error("O005", `${input} takes ${port.seam}, which is not a record a marker can write.`,
              { at: here, tip: "play an event input that takes a record of fields" });
            return;
          }
          const names = fields.map((f) => f.field);
          const shape = `send: { ${fields.filter((f) => !f.optional).map((f) => `${f.field}: ${kindOf(f.type).say}`).join(", ")} }`;
          const send = options.send;

          for (const key of Object.keys(send)) {
            if (!names.includes(key)) {
              ctx.error("O006", `${input} takes no field '${key}'; it takes ${names.join(", ")}.${didYouMean(key, names)}`,
                { at: here, fix: shape });
            }
          }
          for (const { field, type, optional } of fields) {
            if (!Object.hasOwn(send, field)) {
              if (!optional) ctx.error("O007", `${input} needs the field '${field}', and this marker does not send it.`, { at: here, fix: shape });
            } else if (!kindOf(type).fits(send[field])) {
              ctx.error("O008", `${input} takes ${type} as '${field}'.`, { at: here, fix: `${field}: ${kindOf(type).say}` });
            }
          }
        });
      },
    },
  },
});
